use std::collections::BTreeMap;

use gop_common::ComponentStatus;
use serde::{Deserialize, Serialize};

/// Privilege context of the running process (PRD §16 least privilege).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PermissionInfo {
    pub is_root: bool,
    pub status: ComponentStatus,
    pub summary: String,
}

/// Local, non-sensitive OS description (PRD Phase 2).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SystemInfo {
    pub os_name: String,
    pub os_version: String,
    pub os_pretty_name: String,
    pub os_id: Option<String>,
    pub os_like: Vec<String>,
    pub kernel_version: String,
    pub architecture: String,
    pub hostname: String,
    pub uptime_seconds: Option<u64>,
    pub permission: PermissionInfo,
    pub status: ComponentStatus,
    pub notes: Vec<String>,
}

/// Parses `KEY=VALUE` lines from an os-release file.
///
/// Values wrapped in single or double quotes are unquoted. Unknown or malformed
/// lines are ignored rather than guessed.
pub fn parse_os_release(content: &str) -> BTreeMap<String, String> {
    let mut fields = BTreeMap::new();

    for line in content.lines() {
        let line = line.trim();
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        let Some((key, value)) = line.split_once('=') else {
            continue;
        };
        let key = key.trim();
        if key.is_empty() {
            continue;
        }
        let value = value.trim();
        let unquoted = if value.len() >= 2
            && ((value.starts_with('"') && value.ends_with('"'))
                || (value.starts_with('\'') && value.ends_with('\'')))
        {
            &value[1..value.len() - 1]
        } else {
            value
        };
        fields.insert(key.to_string(), unquoted.to_string());
    }

    fields
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_quoted_and_unquoted_values() {
        let sample = r#"
# comment
NAME="CachyOS Linux"
ID=cachyos
ID_LIKE="arch"
PRETTY_NAME='CachyOS'
EMPTY=
"#;
        let parsed = parse_os_release(sample);
        assert_eq!(
            parsed.get("NAME").map(String::as_str),
            Some("CachyOS Linux")
        );
        assert_eq!(parsed.get("ID").map(String::as_str), Some("cachyos"));
        assert_eq!(parsed.get("ID_LIKE").map(String::as_str), Some("arch"));
        assert_eq!(
            parsed.get("PRETTY_NAME").map(String::as_str),
            Some("CachyOS")
        );
        assert_eq!(parsed.get("EMPTY").map(String::as_str), Some(""));
        assert!(!parsed.contains_key("# comment"));
    }

    #[test]
    fn ignores_malformed_lines() {
        let parsed = parse_os_release("not a pair\n=value\nKEY=ok\n");
        assert_eq!(parsed.get("KEY").map(String::as_str), Some("ok"));
        assert_eq!(parsed.len(), 1);
    }
}
