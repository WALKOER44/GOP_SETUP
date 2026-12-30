//! Small helpers for running fixed, read-only OS utilities safely.

use std::path::Path;
use std::process::Command;

/// Returns true when an executable with this name exists in PATH.
pub(crate) fn command_exists(name: &str) -> bool {
    let Some(paths) = std::env::var_os("PATH") else {
        return false;
    };
    for directory in std::env::split_paths(&paths) {
        let candidate = directory.join(name);
        if is_executable(&candidate) {
            return true;
        }
    }
    false
}

fn is_executable(path: &Path) -> bool {
    let Ok(metadata) = std::fs::metadata(path) else {
        return false;
    };
    if !metadata.is_file() {
        return false;
    }
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        metadata.permissions().mode() & 0o111 != 0
    }
    #[cfg(not(unix))]
    {
        true
    }
}

/// Runs a fixed command with a hard timeout. Arguments are passed directly,
/// never through a shell. Returns `(success, combined_output)`.
pub(crate) fn run_limited(
    program: &str,
    args: &[&str],
    timeout_seconds: u64,
) -> Option<(bool, String)> {
    if !command_exists(program) {
        return None;
    }
    let timeout = timeout_seconds.to_string();
    let mut command = if command_exists("timeout") {
        let mut command = Command::new("timeout");
        command.arg(&timeout).arg(program).args(args);
        command
    } else {
        let mut command = Command::new(program);
        command.args(args);
        command
    };
    let output = command.output().ok()?;
    let mut text = String::from_utf8_lossy(&output.stdout).to_string();
    let stderr = String::from_utf8_lossy(&output.stderr);
    if !stderr.trim().is_empty() {
        if !text.is_empty() && !text.ends_with('\n') {
            text.push('\n');
        }
        text.push_str(&stderr);
    }
    Some((output.status.success(), text.trim().to_string()))
}

/// Truncates text to at most `max_chars` characters for IPC payloads.
pub(crate) fn truncate_chars(text: &str, max_chars: usize) -> String {
    if text.chars().count() <= max_chars {
        text.to_string()
    } else {
        let mut truncated: String = text.chars().take(max_chars).collect();
        truncated.push_str("\n… (output truncated)");
        truncated
    }
}

/// Splits a colon-free command line into fields on the first whitespace.
pub(crate) fn split_first_field(line: &str) -> Option<(&str, &str)> {
    let trimmed = line.trim();
    if trimmed.is_empty() {
        return None;
    }
    match trimmed.split_once(char::is_whitespace) {
        Some((first, rest)) => Some((first, rest.trim())),
        None => Some((trimmed, "")),
    }
}
