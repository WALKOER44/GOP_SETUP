use std::fmt;

use serde::{Deserialize, Serialize};

use crate::ComponentStatus;

/// Errors that cross the core boundary and can be shown to the user.
///
/// Variants map onto the PRD status vocabulary so the UI never has to guess
/// whether a failure means “unsupported”, “needs permission”, or a real error.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", content = "message", rename_all = "snake_case")]
pub enum GopError {
    /// Caller supplied invalid or unexpected input.
    InvalidInput(String),
    /// The OS API exists but returned no usable data.
    Unavailable(String),
    /// The current OS or hardware cannot provide this capability.
    Unsupported(String),
    /// The operation requires elevated permission.
    PermissionRequired(String),
    /// A requested resource does not exist.
    NotFound(String),
    /// Filesystem or OS I/O failure.
    Io(String),
    /// Unexpected internal failure.
    Internal(String),
}

pub type GopResult<T> = Result<T, GopError>;

impl GopError {
    /// Stable machine-readable error code.
    pub fn code(&self) -> &'static str {
        match self {
            Self::InvalidInput(_) => "invalid_input",
            Self::Unavailable(_) => "unavailable",
            Self::Unsupported(_) => "unsupported",
            Self::PermissionRequired(_) => "permission_required",
            Self::NotFound(_) => "not_found",
            Self::Io(_) => "io",
            Self::Internal(_) => "internal",
        }
    }

    /// Component status that best describes this error.
    pub fn status(&self) -> ComponentStatus {
        match self {
            Self::InvalidInput(_) | Self::NotFound(_) | Self::Io(_) | Self::Internal(_) => {
                ComponentStatus::Error
            }
            Self::Unavailable(_) => ComponentStatus::Unavailable,
            Self::Unsupported(_) => ComponentStatus::Unsupported,
            Self::PermissionRequired(_) => ComponentStatus::PermissionRequired,
        }
    }

    /// Human-readable message without the variant prefix.
    pub fn message(&self) -> &str {
        match self {
            Self::InvalidInput(m)
            | Self::Unavailable(m)
            | Self::Unsupported(m)
            | Self::PermissionRequired(m)
            | Self::NotFound(m)
            | Self::Io(m)
            | Self::Internal(m) => m,
        }
    }
}

impl fmt::Display for GopError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}: {}", self.code(), self.message())
    }
}

impl std::error::Error for GopError {}

impl From<std::io::Error> for GopError {
    fn from(error: std::io::Error) -> Self {
        Self::Io(error.to_string())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn maps_errors_to_component_statuses() {
        assert_eq!(
            GopError::Unsupported("no api".into()).status(),
            ComponentStatus::Unsupported
        );
        assert_eq!(
            GopError::PermissionRequired("need root".into()).status(),
            ComponentStatus::PermissionRequired
        );
        assert_eq!(
            GopError::Unavailable("empty".into()).status(),
            ComponentStatus::Unavailable
        );
        assert_eq!(
            GopError::InvalidInput("bad path".into()).status(),
            ComponentStatus::Error
        );
        assert_eq!(
            GopError::NotFound("gone".into()).status(),
            ComponentStatus::Error
        );
        assert_eq!(GopError::Io("disk".into()).status(), ComponentStatus::Error);
        assert_eq!(
            GopError::Internal("bug".into()).status(),
            ComponentStatus::Error
        );
    }

    #[test]
    fn serializes_with_kind_and_message() {
        let error = GopError::PermissionRequired("elevated access is required".into());
        let json = serde_json::to_string(&error).expect("error serializes");
        assert_eq!(
            json,
            r#"{"kind":"permission_required","message":"elevated access is required"}"#
        );

        let parsed: GopError = serde_json::from_str(&json).expect("error deserializes");
        assert_eq!(parsed, error);
    }

    #[test]
    fn display_includes_code_and_message() {
        assert_eq!(
            GopError::Unsupported("sensor missing".into()).to_string(),
            "unsupported: sensor missing"
        );
    }

    #[test]
    fn converts_io_errors() {
        let io_error = std::io::Error::new(std::io::ErrorKind::NotFound, "missing file");
        let error = GopError::from(io_error);
        assert_eq!(error.code(), "io");
        assert!(error.message().contains("missing file"));
    }
}
