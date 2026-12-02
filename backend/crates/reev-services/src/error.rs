use serde_json::Value;
#[derive(Debug, thiserror::Error)]
pub enum ServiceError {
    #[error("{0}")]
    Invalid(String),
    #[error("credential decrypt error: {0}")]
    Decrypt(String),
    #[error("{0}")]
    Corrupt(String),
    #[error("{0}")]
    Conflict(String),
    #[error("{0}")]
    NotFound(String),
    #[error("unknown method {0}")]
    UnknownMethod(String),
    /// Original `project.*` error code (the message is the code).
    #[error("{0}")]
    Project(String),
    #[error("{0}")]
    Network(String),
    /// User-facing error with a stable l10n code (`reev.error.<CODE>`). `message` stays as the
    /// TS-verbatim fallback text for UIs that have no key for the code.
    #[error("{message}")]
    Ui { code: &'static str, message: String },
    #[error("db: {0}")]
    Db(String),
    #[error("io: {0}")]
    Io(#[from] std::io::Error),
    #[error("json: {0}")]
    Json(#[from] serde_json::Error),
}
pub type ServiceResult<T> = Result<T, ServiceError>;
impl ServiceError {
    /// User-facing error carrying a stable `reev.error.*` l10n code plus fallback text.
    pub fn ui(code: &'static str, message: impl Into<String>) -> Self {
        Self::Ui { code, message: message.into() }
    }
}
impl ServiceError {
    pub fn code(&self) -> &'static str {
        match self {
            Self::Invalid(_) => "invalid_params",
            Self::Decrypt(_) => "credential_decrypt",
            Self::Corrupt(_) => "corrupt_store",
            Self::Conflict(_) => "conflict",
            Self::NotFound(_) => "not_found",
            Self::UnknownMethod(_) => "unknown_method",
            Self::Project(_) => "project",
            Self::Db(_) => "db",
            Self::Network(_) => "network",
            Self::Ui { code, .. } => code,
            Self::Io(_) => "io",
            Self::Json(_) => "invalid_params",
        }
    }
    pub fn data(&self) -> Option<Value> {
        None
    }
}
impl From<rusqlite::Error> for ServiceError {
    fn from(e: rusqlite::Error) -> Self {
        ServiceError::Db(e.to_string())
    }
}
