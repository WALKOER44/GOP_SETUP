//! Read-only disk analysis plus an explicitly confirmed cleanup step.
//!
//! Nothing in this module deletes a file unless `delete_cleanup_candidates`
//! is called with `confirm = true`, and every deletion is confined to
//! `~/.cache` or the user's Trash directory.

use std::collections::HashMap;
use std::fs;
use std::io::Read;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Instant, SystemTime, UNIX_EPOCH};

use gop_common::{ComponentStatus, GopError, GopResult};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use walkdir::WalkDir;

static CANCEL_SCAN: AtomicBool = AtomicBool::new(false);

const MAX_ENTRIES: u64 = 400_000;
const MAX_LARGEST_FILES: usize = 100;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct FolderNode {
    pub name: String,
    pub path: String,
    pub size_bytes: u64,
    pub file_count: u64,
    pub children: Vec<FolderNode>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct FileEntry {
    pub path: String,
    pub name: String,
    pub size_bytes: u64,
    pub modified_ms: Option<u64>,
    pub extension: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct StorageScan {
    pub root: String,
    pub total_bytes: u64,
    pub file_count: u64,
    pub dir_count: u64,
    pub entries: Vec<FolderNode>,
    pub largest_files: Vec<FileEntry>,
    pub errors: Vec<String>,
    pub truncated: bool,
    pub cancelled: bool,
    pub duration_ms: u64,
    pub status: ComponentStatus,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DuplicateGroup {
    pub size_bytes: u64,
    pub hash: String,
    pub files: Vec<FileEntry>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DuplicateReport {
    pub root: String,
    pub scanned_files: u64,
    pub candidate_bytes: u64,
    pub groups: Vec<DuplicateGroup>,
    pub reclaimable_bytes: u64,
    pub duration_ms: u64,
    pub status: ComponentStatus,
    pub note: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CleanupCandidate {
    pub label: String,
    pub path: String,
    pub category: String,
    pub size_bytes: u64,
    pub file_count: u64,
    pub note: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CleanupScan {
    pub candidates: Vec<CleanupCandidate>,
    pub total_bytes: u64,
    pub status: ComponentStatus,
    pub notes: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CleanupResult {
    pub deleted_files: u64,
    pub freed_bytes: u64,
    pub errors: Vec<String>,
    pub dry_run: bool,
}

fn now_ms() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis() as u64)
        .unwrap_or(0)
}

fn home_dir() -> Option<PathBuf> {
    std::env::var_os("HOME")
        .map(PathBuf::from)
        .filter(|path| !path.as_os_str().is_empty())
}

fn resolve_root(root: &str) -> GopResult<PathBuf> {
    let raw = root.trim();
    let path = if raw.is_empty() {
        home_dir().ok_or_else(|| GopError::Unavailable("HOME is not set.".into()))?
    } else {
        PathBuf::from(raw)
    };
    if !path.exists() {
        return Err(GopError::NotFound(format!(
            "Path does not exist: {}",
            path.display()
        )));
    }
    if !path.is_dir() {
        return Err(GopError::InvalidInput(format!(
            "Path is not a directory: {}",
            path.display()
        )));
    }
    fs::canonicalize(&path).map_err(|error| GopError::Io(error.to_string()))
}

fn modified_ms(metadata: &fs::Metadata) -> Option<u64> {
    metadata
        .modified()
        .ok()
        .and_then(|time| time.duration_since(UNIX_EPOCH).ok())
        .map(|duration| duration.as_millis() as u64)
}

fn file_entry(path: &Path, metadata: &fs::Metadata) -> FileEntry {
    let name = path
        .file_name()
        .map(|name| name.to_string_lossy().to_string())
        .unwrap_or_default();
    let extension = path
        .extension()
        .map(|ext| ext.to_string_lossy().to_lowercase());
    FileEntry {
        path: path.to_string_lossy().to_string(),
        name,
        size_bytes: metadata.len(),
        modified_ms: modified_ms(metadata),
        extension,
    }
}

/// Cancels the currently running storage scan or duplicate search.
pub fn cancel_scan() {
    CANCEL_SCAN.store(true, Ordering::SeqCst);
}

fn cancelled() -> bool {
    CANCEL_SCAN.load(Ordering::SeqCst)
}

/// Walks a directory tree and returns folder sizes, file counts, and the
/// largest files. Read-only; symlinks are not followed.
pub fn scan_storage(root: &str, min_large_file_bytes: u64) -> GopResult<StorageScan> {
    let root_path = resolve_root(root)?;
    CANCEL_SCAN.store(false, Ordering::SeqCst);
    let started = Instant::now();

    let mut dirs: HashMap<PathBuf, (u64, u64)> = HashMap::new();
    dirs.insert(root_path.clone(), (0, 0));
    let mut errors: Vec<String> = Vec::new();
    let mut largest: Vec<FileEntry> = Vec::new();
    let mut file_count = 0u64;
    let mut dir_count = 0u64;
    let mut truncated = false;
    let mut cancelled_flag = false;

    for entry in WalkDir::new(&root_path).follow_links(false) {
        if cancelled() {
            cancelled_flag = true;
            break;
        }
        let entry = match entry {
            Ok(entry) => entry,
            Err(error) => {
                if errors.len() < 20 {
                    errors.push(error.to_string());
                }
                continue;
            }
        };
        let file_type = entry.file_type();
        let path = entry.path();
        if file_type.is_dir() {
            dir_count = dir_count.saturating_add(1);
            dirs.entry(path.to_path_buf()).or_insert((0, 0));
            continue;
        }
        if !file_type.is_file() {
            continue;
        }
        let metadata = match entry.metadata() {
            Ok(metadata) => metadata,
            Err(error) => {
                if errors.len() < 20 {
                    errors.push(format!("{}: {error}", path.display()));
                }
                continue;
            }
        };
        file_count = file_count.saturating_add(1);
        if file_count > MAX_ENTRIES {
            truncated = true;
            break;
        }
        let size = metadata.len();
        let mut cursor = path.parent();
        while let Some(directory) = cursor {
            if !directory.starts_with(&root_path) {
                break;
            }
            let stats = dirs.entry(directory.to_path_buf()).or_insert((0, 0));
            stats.0 = stats.0.saturating_add(size);
            stats.1 = stats.1.saturating_add(1);
            if directory == root_path {
                break;
            }
            cursor = directory.parent();
        }
        if size >= min_large_file_bytes {
            largest.push(file_entry(path, &metadata));
            if largest.len() > 1000 {
                largest.sort_by_key(|entry| std::cmp::Reverse(entry.size_bytes));
                largest.truncate(MAX_LARGEST_FILES);
            }
        }
    }

    largest.sort_by_key(|entry| std::cmp::Reverse(entry.size_bytes));
    largest.truncate(MAX_LARGEST_FILES);

    let entries = build_children(&root_path, &dirs, 3, 12);
    let (total_bytes, _) = dirs.get(&root_path).copied().unwrap_or((0, 0));
    let duration_ms = started.elapsed().as_millis() as u64;

    let status = if cancelled_flag {
        ComponentStatus::Attention
    } else if file_count == 0 && !errors.is_empty() {
        ComponentStatus::Unavailable
    } else {
        ComponentStatus::Ok
    };

    Ok(StorageScan {
        root: root_path.to_string_lossy().to_string(),
        total_bytes,
        file_count,
        dir_count,
        entries,
        largest_files: largest,
        errors,
        truncated,
        cancelled: cancelled_flag,
        duration_ms,
        status,
    })
}

fn build_children(
    parent: &Path,
    dirs: &HashMap<PathBuf, (u64, u64)>,
    depth: u32,
    max_children: usize,
) -> Vec<FolderNode> {
    if depth == 0 {
        return Vec::new();
    }
    let Ok(read_dir) = fs::read_dir(parent) else {
        return Vec::new();
    };
    let mut children = Vec::new();
    for entry in read_dir.flatten() {
        let path = entry.path();
        let Ok(file_type) = entry.file_type() else {
            continue;
        };
        if !file_type.is_dir() {
            continue;
        }
        let (size_bytes, file_count) = dirs.get(&path).copied().unwrap_or((0, 0));
        children.push(FolderNode {
            name: entry.file_name().to_string_lossy().to_string(),
            path: path.to_string_lossy().to_string(),
            size_bytes,
            file_count,
            children: build_children(&path, dirs, depth - 1, max_children),
        });
    }
    children.sort_by_key(|entry| std::cmp::Reverse(entry.size_bytes));
    children.truncate(max_children);
    children
}

fn hash_file(path: &Path) -> std::io::Result<String> {
    let mut file = fs::File::open(path)?;
    let mut hasher = Sha256::new();
    let mut buffer = [0u8; 64 * 1024];
    loop {
        if cancelled() {
            return Err(std::io::Error::new(
                std::io::ErrorKind::Interrupted,
                "cancelled",
            ));
        }
        let read = file.read(&mut buffer)?;
        if read == 0 {
            break;
        }
        hasher.update(&buffer[..read]);
    }
    Ok(format!("{:x}", hasher.finalize()))
}

/// Finds duplicate files by grouping on size first, then confirming with
/// SHA-256. Files smaller than `min_size_bytes` are ignored.
pub fn find_duplicates(root: &str, min_size_bytes: u64) -> GopResult<DuplicateReport> {
    let root_path = resolve_root(root)?;
    CANCEL_SCAN.store(false, Ordering::SeqCst);
    let started = Instant::now();
    let threshold = min_size_bytes.max(1);

    let mut by_size: HashMap<u64, Vec<PathBuf>> = HashMap::new();
    let mut scanned_files = 0u64;
    let mut cancelled_flag = false;

    for entry in WalkDir::new(&root_path).follow_links(false) {
        if cancelled() {
            cancelled_flag = true;
            break;
        }
        let Ok(entry) = entry else {
            continue;
        };
        if !entry.file_type().is_file() {
            continue;
        }
        let Ok(metadata) = entry.metadata() else {
            continue;
        };
        scanned_files = scanned_files.saturating_add(1);
        if scanned_files > MAX_ENTRIES {
            break;
        }
        if metadata.len() >= threshold {
            by_size
                .entry(metadata.len())
                .or_default()
                .push(entry.path().to_path_buf());
        }
    }

    let mut candidate_sizes: Vec<(u64, Vec<PathBuf>)> = by_size
        .into_iter()
        .filter(|(_, files)| files.len() > 1)
        .collect();
    candidate_sizes.sort_by_key(|entry| std::cmp::Reverse(entry.0));

    let mut candidate_bytes = 0u64;
    let mut groups: Vec<DuplicateGroup> = Vec::new();
    let mut hash_errors = 0u32;

    'outer: for (size, files) in candidate_sizes {
        let mut by_hash: HashMap<String, Vec<PathBuf>> = HashMap::new();
        for path in files {
            if cancelled() {
                cancelled_flag = true;
                break 'outer;
            }
            candidate_bytes = candidate_bytes.saturating_add(size);
            match hash_file(&path) {
                Ok(hash) => by_hash.entry(hash).or_default().push(path),
                Err(_) => hash_errors = hash_errors.saturating_add(1),
            }
        }
        for (hash, paths) in by_hash {
            if paths.len() < 2 {
                continue;
            }
            let mut entries = Vec::new();
            for path in paths {
                let Ok(metadata) = fs::metadata(&path) else {
                    continue;
                };
                entries.push(file_entry(&path, &metadata));
            }
            if entries.len() >= 2 {
                entries.sort_by(|a, b| a.path.cmp(&b.path));
                groups.push(DuplicateGroup {
                    size_bytes: size,
                    hash,
                    files: entries,
                });
            }
        }
    }

    groups.sort_by(|a, b| {
        (b.size_bytes * (b.files.len() as u64 - 1))
            .cmp(&(a.size_bytes * (a.files.len() as u64 - 1)))
    });
    let reclaimable_bytes = groups
        .iter()
        .map(|group| {
            group
                .size_bytes
                .saturating_mul(group.files.len() as u64 - 1)
        })
        .sum();

    let note = if cancelled_flag {
        Some("Search cancelled; results are partial.".to_string())
    } else if hash_errors > 0 {
        Some(format!(
            "{hash_errors} file(s) could not be read for hashing and were skipped."
        ))
    } else if groups.is_empty() {
        Some("No duplicate files confirmed by SHA-256.".to_string())
    } else {
        None
    };

    Ok(DuplicateReport {
        root: root_path.to_string_lossy().to_string(),
        scanned_files,
        candidate_bytes,
        groups,
        reclaimable_bytes,
        duration_ms: started.elapsed().as_millis() as u64,
        status: if cancelled_flag {
            ComponentStatus::Attention
        } else {
            ComponentStatus::Ok
        },
        note,
    })
}

fn path_size(path: &Path) -> (u64, u64) {
    let Ok(metadata) = fs::symlink_metadata(path) else {
        return (0, 0);
    };
    if metadata.is_file() {
        return (metadata.len(), 1);
    }
    if !metadata.is_dir() {
        return (0, 0);
    }
    let mut size = 0u64;
    let mut files = 0u64;
    for entry in WalkDir::new(path).follow_links(false).into_iter().flatten() {
        if entry.file_type().is_file() {
            if let Ok(meta) = entry.metadata() {
                size = size.saturating_add(meta.len());
                files = files.saturating_add(1);
            }
        }
    }
    (size, files)
}

/// Lists only cache directories and Trash items. System locations are never
/// included, so the cleanup wizard cannot touch OS files.
pub fn scan_cleanup() -> CleanupScan {
    let Some(home) = home_dir() else {
        return CleanupScan {
            candidates: Vec::new(),
            total_bytes: 0,
            status: ComponentStatus::Unavailable,
            notes: vec!["HOME is not set; cleanup candidates cannot be located.".into()],
        };
    };

    let mut candidates = Vec::new();
    let cache = home.join(".cache");
    if let Ok(entries) = fs::read_dir(&cache) {
        for entry in entries.flatten() {
            let path = entry.path();
            let (size_bytes, file_count) = path_size(&path);
            if file_count == 0 {
                continue;
            }
            candidates.push(CleanupCandidate {
                label: entry.file_name().to_string_lossy().to_string(),
                path: path.to_string_lossy().to_string(),
                category: "Application cache".to_string(),
                size_bytes,
                file_count,
                note: Some("Removing forces this application to rebuild its cache.".into()),
            });
        }
    }

    let trash = home.join(".local/share/Trash/files");
    if let Ok(entries) = fs::read_dir(&trash) {
        for entry in entries.flatten() {
            let path = entry.path();
            let (size_bytes, file_count) = path_size(&path);
            if file_count == 0 {
                continue;
            }
            candidates.push(CleanupCandidate {
                label: entry.file_name().to_string_lossy().to_string(),
                path: path.to_string_lossy().to_string(),
                category: "Trash".to_string(),
                size_bytes,
                file_count,
                note: Some("Permanently removes this item from the trash.".into()),
            });
        }
    }

    candidates.sort_by_key(|candidate| std::cmp::Reverse(candidate.size_bytes));
    let total_bytes = candidates
        .iter()
        .map(|candidate| candidate.size_bytes)
        .sum();

    CleanupScan {
        candidates,
        total_bytes,
        status: ComponentStatus::Ok,
        notes: vec![
            "Only entries inside ~/.cache and ~/.local/share/Trash/files are eligible.".into(),
            "System directories, personal files, and unlisted paths are never offered.".into(),
            "Nothing is deleted until you select items and confirm.".into(),
        ],
    }
}

fn allowed_cleanup_roots() -> Vec<PathBuf> {
    let Some(home) = home_dir() else {
        return Vec::new();
    };
    let mut roots = Vec::new();
    for candidate in [home.join(".cache"), home.join(".local/share/Trash/files")] {
        if let Ok(canonical) = fs::canonicalize(&candidate) {
            roots.push(canonical);
        }
    }
    roots
}

/// Deletes selected cleanup candidates after validating every path. The call
/// is rejected unless `confirm` is true, and any invalid path aborts the
/// entire batch before anything is removed.
pub fn delete_cleanup_candidates(paths: &[String], confirm: bool) -> GopResult<CleanupResult> {
    if !confirm {
        return Err(GopError::InvalidInput(
            "Cleanup deletion requires explicit confirmation.".into(),
        ));
    }
    if paths.is_empty() {
        return Err(GopError::InvalidInput(
            "No cleanup candidates were selected.".into(),
        ));
    }
    if paths.len() > 200 {
        return Err(GopError::InvalidInput(
            "Too many cleanup candidates in one request.".into(),
        ));
    }
    let roots = allowed_cleanup_roots();
    if roots.is_empty() {
        return Err(GopError::Unavailable(
            "Allowed cleanup roots were not found.".into(),
        ));
    }

    let mut validated: Vec<PathBuf> = Vec::new();
    for raw in paths {
        let candidate = PathBuf::from(raw);
        let canonical = fs::canonicalize(&candidate).map_err(|_| {
            GopError::InvalidInput(format!(
                "Cleanup path does not exist: {}",
                candidate.display()
            ))
        })?;
        let allowed = roots
            .iter()
            .any(|root| canonical.starts_with(root) && canonical != *root);
        if !allowed {
            return Err(GopError::InvalidInput(format!(
                "Refusing to delete a path outside the allowed cache/trash roots: {}",
                canonical.display()
            )));
        }
        if canonical == Path::new("/") {
            return Err(GopError::InvalidInput("Refusing to delete /.".into()));
        }
        validated.push(canonical);
    }

    let mut result = CleanupResult {
        deleted_files: 0,
        freed_bytes: 0,
        errors: Vec::new(),
        dry_run: false,
    };

    for path in validated {
        let (size, files) = path_size(&path);
        let metadata = match fs::symlink_metadata(&path) {
            Ok(metadata) => metadata,
            Err(error) => {
                result.errors.push(format!("{}: {error}", path.display()));
                continue;
            }
        };
        let outcome = if metadata.is_dir() {
            fs::remove_dir_all(&path)
        } else {
            fs::remove_file(&path)
        };
        match outcome {
            Ok(()) => {
                result.deleted_files = result.deleted_files.saturating_add(files.max(1));
                result.freed_bytes = result.freed_bytes.saturating_add(size);
            }
            Err(error) => result.errors.push(format!("{}: {error}", path.display())),
        }
    }

    Ok(result)
}

/// Milliseconds since the Unix epoch, for callers that need a timestamp.
pub fn current_time_ms() -> u64 {
    now_ms()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp_dir(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!(
            "gop-storage-test-{name}-{}-{}",
            std::process::id(),
            now_ms()
        ));
        fs::create_dir_all(&dir).expect("temp dir");
        dir
    }

    #[test]
    fn scans_directories_and_finds_largest_files() {
        let dir = temp_dir("scan");
        fs::create_dir_all(dir.join("sub")).unwrap();
        fs::write(dir.join("big.bin"), vec![7u8; 4096]).unwrap();
        fs::write(dir.join("sub/small.txt"), b"hello").unwrap();

        let scan = scan_storage(dir.to_str().unwrap(), 1000).expect("scan");
        assert_eq!(scan.status, ComponentStatus::Ok);
        assert_eq!(scan.file_count, 2);
        assert_eq!(scan.total_bytes, 4101);
        assert_eq!(scan.entries.len(), 1);
        assert_eq!(scan.entries[0].name, "sub");
        assert_eq!(scan.largest_files.len(), 1);
        assert_eq!(scan.largest_files[0].name, "big.bin");
        assert!(!scan.truncated);
        fs::remove_dir_all(&dir).ok();
    }

    #[test]
    fn finds_duplicates_by_hash() {
        let dir = temp_dir("dup");
        fs::write(dir.join("a.txt"), b"same content").unwrap();
        fs::write(dir.join("b.txt"), b"same content").unwrap();
        fs::write(dir.join("c.txt"), b"different").unwrap();

        let report = find_duplicates(dir.to_str().unwrap(), 1).expect("duplicates");
        assert_eq!(report.status, ComponentStatus::Ok);
        assert_eq!(report.groups.len(), 1);
        assert_eq!(report.groups[0].files.len(), 2);
        assert_eq!(report.reclaimable_bytes, 12);
        fs::remove_dir_all(&dir).ok();
    }

    #[test]
    fn rejects_cleanup_without_confirmation_and_outside_roots() {
        let err = delete_cleanup_candidates(&["/tmp/whatever".into()], false).unwrap_err();
        assert!(matches!(err, GopError::InvalidInput(_)));

        let err = delete_cleanup_candidates(&["/etc/passwd".into()], true).unwrap_err();
        assert!(matches!(err, GopError::InvalidInput(_)));
    }

    #[test]
    fn rejects_nonexistent_root() {
        let err = scan_storage("/definitely/not/here", 0).unwrap_err();
        assert!(matches!(err, GopError::NotFound(_)));
    }
}
