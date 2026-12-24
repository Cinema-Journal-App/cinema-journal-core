use yingjian_core::api;

uniffi::setup_scaffolding!();

#[derive(Debug, thiserror::Error, uniffi::Error)]
pub enum CoreError {
    #[error("{reason}")]
    Failure { reason: String },
}

impl From<yingjian_core::Error> for CoreError {
    fn from(error: yingjian_core::Error) -> Self {
        Self::Failure {
            reason: error.to_string(),
        }
    }
}

impl From<uniffi::UnexpectedUniFFICallbackError> for CoreError {
    fn from(error: uniffi::UnexpectedUniFFICallbackError) -> Self {
        Self::Failure {
            reason: error.to_string(),
        }
    }
}

macro_rules! export_functions {
    ($(fn $name:ident($($arg:ident: $ty:ty),*) -> $ret:ty;)*) => {
        $(#[uniffi::export]
        pub fn $name($($arg:$ty),*)-> Result<$ret,CoreError> {
            api::$name($($arg),*).map_err(Into::into)
        })*
    }
}
include!("../../exports.rs");

#[uniffi::export(callback_interface)]
pub trait HttpTransport: Send + Sync {
    fn send(&self, request: String) -> Result<String, CoreError>;
}

#[uniffi::export(callback_interface)]
pub trait CancelCheck: Send + Sync {
    fn should_cancel(&self) -> bool;
}

#[uniffi::export]
pub fn webdav_sync(
    config: String,
    local_payload: String,
    transport: Box<dyn HttpTransport>,
    cancel_check: Box<dyn CancelCheck>,
) -> Result<String, CoreError> {
    let http = api::JsonTransport {
        send: |r| transport.send(r).map_err(|e| e.to_string()),
        cancel: || cancel_check.should_cancel(),
    };
    Ok(api::webdav_sync(&config, &local_payload, &http)?)
}

#[uniffi::export]
pub fn service_request(
    input: String,
    transport: Box<dyn HttpTransport>,
) -> Result<String, CoreError> {
    let http = api::JsonTransport {
        send: |r| transport.send(r).map_err(|e| e.to_string()),
        cancel: || false,
    };
    Ok(api::service_request(&input, &http)?)
}
