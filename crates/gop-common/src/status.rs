use std::fmt;

use serde::{Deserialize, Serialize};

/// Standard status for every hardware or maintenance component (PRD §5).
///
/// A subsystem must report one of these values instead of inventing data when
/// an OS API is missing, denied, or unsupported.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ComponentStatus {
    /// Data is complete and healthy.
    Ok,
    /// Data is available but something needs the user's attention.
    Attention,
    /// A component is expected but not detected.
    Missing,
    /// The subsystem has not been probed yet.
    Unknown,
    /// The current OS or hardware cannot expose this data.
    Unsupported,
    /// The data exists but requires elevated permission.
    PermissionRequired,
    /// The OS API exists but returned no usable data.
    Unavailable,
    /// A probe failed with an error.
    Error,
}

impl ComponentStatus {
    /// Every status, in the order used by the PRD.
    pub const ALL: [Self; 8] = [
        Self::Ok,
        Self::Attention,
        Self::Missing,
        Self::Unknown,
        Self::Unsupported,
        Self::PermissionRequired,
        Self::Unavailable,
        Self::Error,
    ];

    /// Stable snake_case identifier used in JSON and IPC payloads.
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Ok => "ok",
            Self::Attention => "attention",
            Self::Missing => "missing",
            Self::Unknown => "unknown",
            Self::Unsupported => "unsupported",
            Self::PermissionRequired => "permission_required",
            Self::Unavailable => "unavailable",
            Self::Error => "error",
        }
    }

    /// Whether the status carries usable component data.
    pub const fn has_usable_data(self) -> bool {
        matches!(self, Self::Ok | Self::Attention)
    }
}

impl fmt::Display for ComponentStatus {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn exposes_all_prd_statuses() {
        assert_eq!(ComponentStatus::ALL.len(), 8);
        let labels: Vec<&str> = ComponentStatus::ALL.iter().map(|s| s.as_str()).collect();
        assert_eq!(
            labels,
            vec![
                "ok",
                "attention",
                "missing",
                "unknown",
                "unsupported",
                "permission_required",
                "unavailable",
                "error",
            ]
        );
    }

    #[test]
    fn serializes_as_snake_case_and_round_trips() {
        for status in ComponentStatus::ALL {
            let json = serde_json::to_string(&status).expect("status serializes");
            assert_eq!(json, format!("\"{}\"", status.as_str()));

            let parsed: ComponentStatus = serde_json::from_str(&json).expect("status deserializes");
            assert_eq!(parsed, status);
        }
    }

    #[test]
    fn only_ok_and_attention_count_as_usable_data() {
        for status in ComponentStatus::ALL {
            let expected = matches!(status, ComponentStatus::Ok | ComponentStatus::Attention);
            assert_eq!(status.has_usable_data(), expected, "status: {status}");
        }
    }
}
