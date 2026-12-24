//! 影见跨端业务逻辑。网络传输和凭据保管由宿主负责。
macro_rules! re {
    ($pattern:literal) => {{
        static PATTERN: std::sync::LazyLock<regex::Regex> =
            std::sync::LazyLock::new(|| regex::Regex::new($pattern).unwrap());
        &*PATTERN
    }};
}
pub mod api;
pub mod models;
pub mod storage;
pub mod sync;
pub mod tmdb;
pub mod vision;

pub use models::{MovieRecord, SyncConfig, SyncPayload};
pub use sync::http_port::{HttpError, HttpRequest, HttpResponse, HttpTransport};

#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error("InvalidFormat")]
    InvalidFormat,
    #[error("SchemaTooNew({0})")]
    SchemaTooNew(u32),
    #[error("DecryptFailed")]
    DecryptFailed,
    #[error("EncryptFailed")]
    EncryptFailed,
    #[error("InvalidAPIKey({0})")]
    InvalidApiKey(&'static str),
    #[error("LimitReached")]
    LimitReached,
    #[error("MissingKey")]
    MissingKey,
    #[error("MissingBaseURL")]
    MissingBaseUrl,
    #[error("MissingModel")]
    MissingModel,
    #[error("ModelNotFound({0},{1})")]
    ModelNotFound(String, &'static str),
    #[error("HTTP {0} {1}")]
    VisionHttp(u16, String),
    #[error("NoResult")]
    NoResult,
    #[error("Unparsable")]
    Unparsable,
    #[error("BadURL")]
    BadUrl,
    #[error("HTTP {0}")]
    HttpStatus(u16),
    #[error("MissingVersion")]
    MissingVersion,
    #[error("Conflict")]
    Conflict,
    #[error("Cancelled")]
    Cancelled,
    #[error(transparent)]
    Transport(#[from] HttpError),
    #[error(transparent)]
    Io(#[from] std::io::Error),
}

impl From<serde_json::Error> for Error {
    fn from(_: serde_json::Error) -> Self {
        Self::InvalidFormat
    }
}

pub type Result<T> = std::result::Result<T, Error>;
