//! Error classes mirror `packages/shared/src/database-startup.ts`. Classification uses the
//! SQLite primary result code and errno, never message text.
use thiserror::Error;

/// Coarse failure class, for deciding on retries and user messages. Derived from SQLite result codes and OS errno, never from message text.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ErrorKind {
    /// Disk or database full (SQLITE_FULL, ENOSPC).
    StorageFull,
    /// Missing permission or read-only target (SQLITE_PERM, SQLITE_READONLY, EPERM, EACCES, EROFS).
    PermissionDenied,
    /// Other I/O failure.
    IoError,
    /// SQLite out of memory (SQLITE_NOMEM).
    OutOfMemory,
    /// Database file is corrupt or not a database (SQLITE_CORRUPT, SQLITE_NOTADB). Not retryable.
    Corrupt,
    /// The database could not be opened (SQLITE_CANTOPEN).
    OpenFailed,
    /// Another process held the lock past the wait limit (SQLITE_BUSY).
    LockTimeout,
    /// A recorded migration checksum no longer matches. Not retryable.
    ChecksumMismatch,
    /// Any other SQL failure, including rule violations and JSON errors.
    SqlFailed,
    /// The runtime cannot run this operation. Not retryable.
    Unsupported,
}

impl ErrorKind {
    /// As str.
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

/// Error type of this crate. Use [`DataError::kind`] for the coarse class.
#[derive(Debug, Error)]
pub enum DataError {
    /// A migration recorded in the ledger differs from the one shipped in this build.
    #[error("checksum mismatch for migration {id}: ledger has {ledger}, expected {expected}")]
    ChecksumMismatch {
        /// Migration id whose recorded checksum no longer matches.
        id: String,
        /// Checksum stored in the ledger when the migration was applied.
        ledger: String,
        /// Checksum of the migration as shipped in this build.
        expected: String,
    },
    /// A migration lists a `touchedTables` entry that is not a valid table name (entry, migration id).
    #[error("invalid touchedTables entry {0:?} for migration {1}")]
    InvalidTouchedTable(String, String),
    /// A migration declares no `touchedTables`.
    #[error("migration {0} declares no touchedTables")]
    EmptyTouchedTables(String),
    /// Operation not supported in this runtime or on this database.
    #[error("unsupported: {0}")]
    Unsupported(String),
    /// A pre-migration backup could not be written.
    #[error("backup failed: {0}")]
    Backup(String),
    /// The lock wait deadline passed.
    #[error("lock wait deadline exceeded")]
    LockTimeout,
    /// Domain rule violation carrying the TS error message verbatim (e.g. `task-group.stale-source`).
    #[error("{0}")]
    Rule(String),
    /// Error from SQLite.
    #[error("sqlite: {0}")]
    Sqlite(#[from] rusqlite::Error),
    /// Error from the filesystem.
    #[error("io: {0}")]
    Io(#[from] std::io::Error),
    /// Error encoding or decoding JSON.
    #[error("json: {0}")]
    Json(#[from] serde_json::Error),
}

impl DataError {
    /// Kind.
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

/// Result alias using [`DataError`].
pub type Result<T> = std::result::Result<T, DataError>;

pub(crate) fn is_busy(e: &rusqlite::Error) -> bool {
    matches!(e, rusqlite::Error::SqliteFailure(f, _) if f.extended_code & 0xff == 5)
}
