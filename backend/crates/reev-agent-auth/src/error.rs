use std::fmt;

/// Errors never carry tokens. HTTP bodies are truncated and are only ever server error payloads.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum AuthError {
    Network(String),
    Http { status: u16, body: String },
    Protocol(String),
    /// User declined consent in the browser (`error=access_denied`).
    Denied(String),
    /// OAuth `state` mismatch or missing code: reject the callback.
    State(String),
    IdToken(String),
    /// Refresh token unusable (invalid_grant, revoked, expired). The user must sign in again.
    SignInExpired(String),
    /// Signed in, but the plan-usage scope was not granted.
    PlanUsageNotGranted,
    /// Device flow still waiting for the user.
    Pending,
    SlowDown,
    DeviceExpired,
    Storage(String),
    NotSignedIn(String),
}

pub type Result<T> = std::result::Result<T, AuthError>;

impl fmt::Display for AuthError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            AuthError::Network(m) => write!(f, "network error: {m}"),
            AuthError::Http { status, body } => write!(f, "http {status}: {body}"),
            AuthError::Protocol(m) => write!(f, "protocol error: {m}"),
            AuthError::Denied(m) => write!(f, "sign-in denied: {m}"),
            AuthError::State(m) => write!(f, "invalid callback: {m}"),
            AuthError::IdToken(m) => write!(f, "invalid id token: {m}"),
            AuthError::SignInExpired(m) => write!(f, "sign-in expired, connect again: {m}"),
            AuthError::PlanUsageNotGranted => write!(f, "ChatGPT plan usage was not granted"),
            AuthError::Pending => write!(f, "authorization pending"),
            AuthError::SlowDown => write!(f, "slow down"),
            AuthError::DeviceExpired => write!(f, "device code expired"),
            AuthError::Storage(m) => write!(f, "storage error: {m}"),
            AuthError::NotSignedIn(m) => write!(f, "not signed in: {m}"),
        }
    }
}
impl std::error::Error for AuthError {}
