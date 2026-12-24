use futures_executor::block_on;
use napi_derive_ohos::napi;
use napi_ohos::{
    Env, Error, Result, Status, Task,
    bindgen_prelude::{AsyncTask, Promise},
    threadsafe_function::ThreadsafeFunction,
};
use yingjian_core::api;

fn to_napi(error: yingjian_core::Error) -> Error {
    Error::from_reason(error.to_string())
}

macro_rules! export_functions {
    ($(fn $name:ident($($arg:ident: $ty:ty),*) -> $ret:ty;)*) => {
        $(#[napi]
        pub fn $name($($arg:$ty),*)-> Result<$ret> {
            api::$name($($arg),*).map_err(to_napi)
        })*
    }
}
include!("../../exports.rs");

type SendRequest = ThreadsafeFunction<String, Promise<String>, String, Status, false>;
type CancelCheck = ThreadsafeFunction<(), bool, (), Status, false>;

enum Operation {
    WebDav {
        config: String,
        local_payload: String,
        cancel: CancelCheck,
    },
    Service(String),
}

pub struct NetworkTask {
    transport: SendRequest,
    operation: Operation,
}

// Rust 在后台工作线程等待 Promise，ArkTS 事件循环负责网络和取消回调。
impl Task for NetworkTask {
    type Output = String;
    type JsValue = String;
    fn compute(&mut self) -> Result<String> {
        let http = api::JsonTransport {
            send: |request| {
                block_on(async { self.transport.call_async(request).await?.await })
                    .map_err(|e| e.to_string())
            },
            cancel: || match &self.operation {
                Operation::WebDav { cancel, .. } => block_on(cancel.call_async(())).unwrap_or(true),
                Operation::Service(_) => false,
            },
        };
        match &self.operation {
            Operation::WebDav {
                config,
                local_payload,
                ..
            } => api::webdav_sync(config, local_payload, &http),
            Operation::Service(input) => api::service_request(input, &http),
        }
        .map_err(to_napi)
    }
    fn resolve(&mut self, _env: Env, output: String) -> Result<String> {
        Ok(output)
    }
}

#[napi(
    ts_args_type = "config: string, localPayload: string, transport: (request: string) => Promise<string>, cancelCheck: () => boolean",
    ts_return_type = "Promise<string>"
)]
pub fn webdav_sync(
    config: String,
    local_payload: String,
    transport: SendRequest,
    cancel_check: CancelCheck,
) -> AsyncTask<NetworkTask> {
    AsyncTask::new(NetworkTask {
        transport,
        operation: Operation::WebDav {
            config,
            local_payload,
            cancel: cancel_check,
        },
    })
}

#[napi(
    ts_args_type = "input: string, transport: (request: string) => Promise<string>",
    ts_return_type = "Promise<string>"
)]
pub fn service_request(input: String, transport: SendRequest) -> AsyncTask<NetworkTask> {
    AsyncTask::new(NetworkTask {
        transport,
        operation: Operation::Service(input),
    })
}
