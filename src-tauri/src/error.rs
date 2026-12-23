use serde::Serialize;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Code {
    Network,
    NotFound,
    Parse,
    Db,
    Stream,
    InvalidInput,
    /// The message lists the global hotkeys that could not be registered.
    HotkeyTaken,
    /// The service ended the session: only signing in again helps.
    SignedOut,
    Internal,
}

/// The error shape every IPC command returns to the frontend.
#[derive(Debug, Clone, Serialize, thiserror::Error)]
#[error("{message}")]
pub struct AppError {
    pub code: Code,
    pub message: String,
}

impl AppError {
    pub fn new(code: Code, message: impl Into<String>) -> Self {
        Self {
            code,
            message: message.into(),
        }
    }
}

impl From<rusqlite::Error> for AppError {
    fn from(e: rusqlite::Error) -> Self {
        Self::new(Code::Db, e.to_string())
    }
}

impl From<std::io::Error> for AppError {
    fn from(e: std::io::Error) -> Self {
        Self::new(Code::Internal, e.to_string())
    }
}

pub type Result<T> = std::result::Result<T, AppError>;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn serializes_as_code_and_message() {
        let json = serde_json::to_value(AppError::new(Code::NotFound, "gone")).unwrap();
        assert_eq!(
            json,
            serde_json::json!({ "code": "not_found", "message": "gone" })
        );
    }
}
