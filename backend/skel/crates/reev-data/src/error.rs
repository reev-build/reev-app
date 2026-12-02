//! Error classes mirror `packages/shared/src/database-startup.ts`. Classification uses the
//! SQLite primary result code and errno, never message text.
use thiserror::Error;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ErrorKind {
    StorageFull,
    PermissionDenied,
    IoError,
    OutOfMemory,
    Corrupt,
    OpenFailed,
    LockTimeout,
    ChecksumMismatch,
    SqlFailed,
    Unsupported,
}

impl ErrorKind {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::StorageFull => "storage_full",
            Self::PermissionDenied => "permission_denied",
            Self::IoError => "io_error",
            Self::OutOfMemory => "out_of_memory",
            Self::Corrupt => "corrupt",
            Self::OpenFailed => "open_failed",
            Self::LockTimeout => "lock_timeout",
            Self::ChecksumMismatch => "checksum_mismatch",
            Self::SqlFailed => "sql_failed",
            Self::Unsupported => "unsupported_runtime",
        }
    }
    /// Retry is allowed except for corrupt and checksum_mismatch (and unsupported).
    pub fn retryable(self) -> bool {
        !matches!(self, Self::Corrupt | Self::ChecksumMismatch | Self::Unsupported)
    }
}

#[derive(Debug, Error)]
pub enum DataError {
    #[error("checksum mismatch for migration {id}: ledger has {ledger}, expected {expected}")]
    ChecksumMismatch { id: String, ledger: String, expected: String },
    #[error("invalid touchedTables entry {0:?} for migration {1}")]
    InvalidTouchedTable(String, String),
    #[error("migration {0} declares no touchedTables")]
    EmptyTouchedTables(String),
    #[error("unsupported: {0}")]
    Unsupported(String),
    #[error("backup failed: {0}")]
    Backup(String),
    #[error("lock wait deadline exceeded")]
    LockTimeout,
    /// Domain rule violation carrying the TS error message verbatim (e.g. `task-group.stale-source`).
    #[error("{0}")]
    Rule(String),
    #[error("sqlite: {0}")]
    Sqlite(#[from] rusqlite::Error),
    #[error("io: {0}")]
    Io(#[from] std::io::Error),
    #[error("json: {0}")]
    Json(#[from] serde_json::Error),
}

impl DataError {
    pub fn kind(&self) -> ErrorKind {
        match self {
            Self::ChecksumMismatch { .. } => ErrorKind::ChecksumMismatch,
            Self::InvalidTouchedTable(..) | Self::EmptyTouchedTables(_) => ErrorKind::SqlFailed,
            Self::Unsupported(_) => ErrorKind::Unsupported,
            Self::Backup(_) => ErrorKind::IoError,
            Self::LockTimeout => ErrorKind::LockTimeout,
            Self::Json(_) | Self::Rule(_) => ErrorKind::SqlFailed,
            Self::Io(e) => match e.kind() {
                std::io::ErrorKind::PermissionDenied => ErrorKind::PermissionDenied,
                _ => match e.raw_os_error() {
                    Some(28) => ErrorKind::StorageFull,
                    Some(1) | Some(13) | Some(30) => ErrorKind::PermissionDenied,
                    _ => ErrorKind::IoError,
                },
            },
            Self::Sqlite(rusqlite::Error::SqliteFailure(e, _)) => match e.extended_code & 0xff {
                13 => ErrorKind::StorageFull,
                3 | 8 => ErrorKind::PermissionDenied,
                10 => ErrorKind::IoError,
                7 => ErrorKind::OutOfMemory,
                11 | 26 => ErrorKind::Corrupt,
                14 => ErrorKind::OpenFailed,
                5 => ErrorKind::LockTimeout,
                _ => ErrorKind::SqlFailed,
            },
            Self::Sqlite(_) => ErrorKind::SqlFailed,
        }
    }
}

pub type Result<T> = std::result::Result<T, DataError>;

pub(crate) fn is_busy(e: &rusqlite::Error) -> bool {
    matches!(e, rusqlite::Error::SqliteFailure(f, _) if f.extended_code & 0xff == 5)
}
