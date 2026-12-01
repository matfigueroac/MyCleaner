use rayon::prelude::*;
use serde::{Deserialize, Serialize};
use std::cmp::Reverse;
use std::collections::{BinaryHeap, HashMap};
use std::fs::{self, File};
use std::io::{BufReader, Read, Seek, SeekFrom};
use std::os::windows::{
    fs::{MetadataExt, OpenOptionsExt},
    io::AsRawHandle,
};
use std::path::{Path, PathBuf};
use std::time::Instant;
use sysinfo::Disks;
use walkdir::WalkDir;
use windows_sys::Win32::Storage::FileSystem::{
    GetFileInformationByHandle, BY_HANDLE_FILE_INFORMATION, FILE_ATTRIBUTE_HIDDEN,
    FILE_ATTRIBUTE_OFFLINE, FILE_ATTRIBUTE_REPARSE_POINT, FILE_FLAG_OPEN_REPARSE_POINT,
};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DriveInfo {
    pub name: String,
    pub mount_point: String,
    pub file_system: String,
    pub total_bytes: u64,
    pub available_bytes: u64,
    pub used_bytes: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CategoryStat {
    pub category: String,
    pub file_count: u64,
    pub total_bytes: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LargeFileEntry {
    pub path: String,
    pub name: String,
    pub size: u64,
    pub category: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct FolderSizeEntry {
    pub path: String,
    pub name: String,
    pub total_bytes: u64,
    pub file_count: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DiskAnalyzeReport {
    pub root: String,
    pub total_files: u64,
    pub total_bytes: u64,
    pub categories: Vec<CategoryStat>,
    pub largest_files: Vec<LargeFileEntry>,
    pub top_folders: Vec<FolderSizeEntry>,
    pub elapsed_ms: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DuplicateGroup {
    pub hash: String,
    pub size: u64,
    pub wasted_bytes: u64,
    pub files: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DuplicateReport {
    pub root: String,
    pub groups: Vec<DuplicateGroup>,
    pub total_wasted_bytes: u64,
    pub total_duplicate_files: usize,
    pub elapsed_ms: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DeleteFilesReport {
    pub deleted_count: usize,
    pub failed_count: usize,
    pub bytes_freed: u64,
    pub bytes_recycled: u64,
}

pub fn list_drives() -> Vec<DriveInfo> {
    let disks = Disks::new_with_refreshed_list();
    disks
        .list()
        .iter()
        .map(|d| {
            let total = d.total_space();
            let avail = d.available_space();
            DriveInfo {
                name: d.name().to_string_lossy().to_string(),
                mount_point: d.mount_point().to_string_lossy().to_string(),
                file_system: d.file_system().to_string_lossy().to_string(),
                total_bytes: total,
                available_bytes: avail,
                used_bytes: total.saturating_sub(avail),
            }
        })
        .collect()
}

fn matches_any_ext(ext: &str, candidates: &[&str]) -> bool {
    candidates.iter().any(|c| ext.eq_ignore_ascii_case(c))
}

fn classify_extension(path: &Path) -> &'static str {
    let Some(ext) = path.extension().and_then(|e| e.to_str()) else {
        return "Other";
    };

    if matches_any_ext(
        ext,
        &["mp4", "mkv", "avi", "mov", "wmv", "flv", "webm", "m4v"],
    ) {
        "Video"
    } else if matches_any_ext(
        ext,
        &[
            "jpg", "jpeg", "png", "gif", "webp", "bmp", "svg", "heic", "raw", "ico",
        ],
    ) {
        "Image"
    } else if matches_any_ext(ext, &["mp3", "wav", "flac", "aac", "ogg", "m4a", "wma"]) {
        "Audio"
    } else if matches_any_ext(
        ext,
        &[
            "pdf", "doc", "docx", "xls", "xlsx", "ppt", "pptx", "txt", "md", "csv",
        ],
    ) {
        "Document"
    } else if matches_any_ext(ext, &["zip", "rar", "7z", "tar", "gz", "xz", "iso", "cab"]) {
        "Archive"
    } else if matches_any_ext(
        ext,
        &[
            "rs", "py", "js", "ts", "jsx", "tsx", "c", "cpp", "h", "cs", "java", "go", "json",
            "toml", "yaml", "yml", "html", "css",
        ],
    ) {
        "Code"
    } else if matches_any_ext(ext, &["exe", "msi", "dll", "sys", "bat", "cmd", "ps1"]) {
        "Executable"
    } else {
        "Other"
    }
}

pub(crate) fn regular_location(path: &Path) -> bool {
    path.is_absolute()
        && path
            .components()
            .all(|c| !matches!(c, std::path::Component::ParentDir))
        && path.ancestors().all(|parent| {
            fs::symlink_metadata(parent)
                .is_ok_and(|m| m.file_attributes() & FILE_ATTRIBUTE_REPARSE_POINT == 0)
        })
}

fn scan_directory(root: &str) -> Result<PathBuf, String> {
    if root.trim().is_empty() {
        return Err("Elige una carpeta.".into());
    }
    let path = std::path::absolute(root).map_err(|e| e.to_string())?;
    if !regular_location(&path) || !path.is_dir() {
        return Err(format!(
            "La carpeta no está disponible o contiene un enlace: {root}"
        ));
    }
    fs::read_dir(&path).map_err(|e| format!("No se pudo abrir la carpeta: {e}"))?;
    Ok(path)
}

fn metadata_allowed(
    entry: &walkdir::DirEntry,
    metadata: &fs::Metadata,
    ignore_hidden: bool,
) -> bool {
    let attrs = metadata.file_attributes();
    attrs & (FILE_ATTRIBUTE_REPARSE_POINT | FILE_ATTRIBUTE_OFFLINE) == 0
        && (entry.depth() == 0
            || !ignore_hidden
            || (attrs & FILE_ATTRIBUTE_HIDDEN == 0
                && !entry.file_name().to_string_lossy().starts_with('.')))
}

fn visit_dir_entry(entry: &walkdir::DirEntry, ignore_hidden: bool) -> bool {
    if !entry.file_type().is_dir() {
        return true;
    }
    let Ok(metadata) = entry.metadata() else {
        return false;
    };
    metadata_allowed(entry, &metadata, ignore_hidden)
}

pub fn analyze_path(root: &str, max_depth: Option<usize>) -> Result<DiskAnalyzeReport, String> {
    let start = Instant::now();
    let root_path = scan_directory(root)?;

    let walker = match max_depth {
        Some(d) => WalkDir::new(&root_path).max_depth(d).follow_links(false),
        None => WalkDir::new(&root_path).follow_links(false),
    };

    let mut cat_map: HashMap<&'static str, (u64, u64)> = HashMap::new();
    let mut folder_map: HashMap<PathBuf, (u64, u64)> = HashMap::new();
    let mut largest = BinaryHeap::new();
    let mut total_files = 0u64;
    let mut total_bytes = 0u64;

    for entry in walker
        .into_iter()
        .filter_entry(|e| visit_dir_entry(e, false))
        .filter_map(Result::ok)
    {
        if !entry.file_type().is_file() {
            continue;
        }
        let Ok(metadata) = entry.metadata() else {
            continue;
        };
        if !metadata_allowed(&entry, &metadata, false) {
            continue;
        }
        let path = entry.path();
        let size = metadata.len();
        let cat = classify_extension(path);

        total_files += 1;
        total_bytes += size;

        let ce = cat_map.entry(cat).or_insert((0, 0));
        ce.0 += 1;
        ce.1 += size;

        if let Ok(rel) = path.strip_prefix(&root_path) {
            if let Some(first) = rel.components().next() {
                let top = root_path.join(first.as_os_str());
                if top != path {
                    let fe = folder_map.entry(top).or_insert((0, 0));
                    fe.0 += size;
                    fe.1 += 1;
                }
            }
        }

        if largest.len() < 100 || largest.peek().is_some_and(|Reverse((min, _))| size > *min) {
            if largest.len() == 100 {
                largest.pop();
            }
            largest.push(Reverse((size, path.to_owned())));
        }
    }

    let files = largest
        .into_sorted_vec()
        .into_iter()
        .map(|Reverse((size, p))| LargeFileEntry {
            size,
            category: classify_extension(&p).into(),
            name: p
                .file_name()
                .unwrap_or_default()
                .to_string_lossy()
                .into_owned(),
            path: p.to_string_lossy().into_owned(),
        })
        .collect();

    let mut categories: Vec<CategoryStat> = cat_map
        .into_iter()
        .map(|(category, (file_count, total_bytes))| CategoryStat {
            category: category.to_string(),
            file_count,
            total_bytes,
        })
        .collect();
    categories.sort_by_key(|a| std::cmp::Reverse(a.total_bytes));

    let mut top_folders: Vec<FolderSizeEntry> = folder_map
        .into_iter()
        .map(|(p, (total_bytes, file_count))| FolderSizeEntry {
            name: p
                .file_name()
                .map(|n| n.to_string_lossy().to_string())
                .unwrap_or_else(|| p.to_string_lossy().to_string()),
            path: p.to_string_lossy().to_string(),
            total_bytes,
            file_count,
        })
        .collect();
    top_folders.sort_by_key(|a| std::cmp::Reverse(a.total_bytes));
    top_folders.truncate(50);

    Ok(DiskAnalyzeReport {
        root: root.to_string(),
        total_files,
        total_bytes,
        categories,
        largest_files: files,
        top_folders,
        elapsed_ms: start.elapsed().as_millis() as u64,
    })
}

fn partial_blake3(path: &Path, size: u64) -> Option<[u8; 32]> {
    let mut file = File::open(path).ok()?;
    let mut info: BY_HANDLE_FILE_INFORMATION = unsafe { std::mem::zeroed() };
    // The open File owns this valid handle for the duration of the call.
    if unsafe { GetFileInformationByHandle(file.as_raw_handle(), &mut info) } == 0
        || info.nNumberOfLinks != 1
    {
        return None;
    }
    if file.metadata().ok()?.len() != size {
        return None;
    }
    let mut hasher = blake3::Hasher::new();
    let mut buf = [0u8; 4096];

    let n = file.read(&mut buf).ok()?;
    hasher.update(&buf[..n]);

    if size > 4096 {
        let tail_start = size.saturating_sub(4096);
        file.seek(SeekFrom::Start(tail_start)).ok()?;
        let n2 = file.read(&mut buf).ok()?;
        hasher.update(&buf[..n2]);
    }

    Some(*hasher.finalize().as_bytes())
}

fn full_blake3(path: &Path, expected_size: u64) -> Option<String> {
    let file = File::options()
        .read(true)
        .custom_flags(FILE_FLAG_OPEN_REPARSE_POINT)
        .open(path)
        .ok()?;
    let meta = file.metadata().ok()?;
    if !meta.is_file()
        || meta.file_attributes() & FILE_ATTRIBUTE_REPARSE_POINT != 0
        || meta.len() != expected_size
    {
        return None;
    }
    let mut info: BY_HANDLE_FILE_INFORMATION = unsafe { std::mem::zeroed() };
    if unsafe { GetFileInformationByHandle(file.as_raw_handle(), &mut info) } == 0
        || info.nNumberOfLinks != 1
    {
        return None;
    }
    let mut reader = BufReader::with_capacity(64 * 1024, file);
    let mut hasher = blake3::Hasher::new();
    let mut buf = [0u8; 64 * 1024];
    loop {
        let n = reader.read(&mut buf).ok()?;
        if n == 0 {
            break;
        }
        hasher.update(&buf[..n]);
    }
    Some(hasher.finalize().to_hex().to_string())
}

pub fn find_duplicates(
    root: &str,
    min_size_bytes: u64,
    ignore_hidden: bool,
) -> Result<DuplicateReport, String> {
    let start = Instant::now();
    let root_path = scan_directory(root)?;

    // Stage 1: Group by exact file size
    let mut size_buckets: HashMap<u64, Vec<PathBuf>> = HashMap::new();
    for entry in WalkDir::new(&root_path)
        .follow_links(false)
        .into_iter()
        .filter_entry(|e| visit_dir_entry(e, ignore_hidden))
        .filter_map(|e| e.ok())
    {
        if !entry.file_type().is_file() {
            continue;
        }
        let Ok(metadata) = entry.metadata() else {
            continue;
        };
        if !metadata_allowed(&entry, &metadata, ignore_hidden) {
            continue;
        }
        let size = metadata.len();
        if size < min_size_bytes {
            continue;
        }
        size_buckets
            .entry(size)
            .or_default()
            .push(entry.path().to_path_buf());
    }

    let size_candidates: Vec<(u64, PathBuf)> = size_buckets
        .into_iter()
        .filter(|(_, paths)| paths.len() >= 2)
        .flat_map(|(size, paths)| paths.into_iter().map(move |p| (size, p)))
        .collect();

    // Stage 2: Parallel partial BLAKE3 (first 4 KiB + last 4 KiB)
    let partial_results: Vec<(u64, [u8; 32], PathBuf)> = size_candidates
        .into_par_iter()
        .filter_map(|(size, path)| partial_blake3(&path, size).map(|h| (size, h, path)))
        .collect();

    let mut partial_buckets: HashMap<(u64, [u8; 32]), Vec<PathBuf>> = HashMap::new();
    for (size, h, path) in partial_results {
        partial_buckets.entry((size, h)).or_default().push(path);
    }

    let full_candidates: Vec<(u64, PathBuf)> = partial_buckets
        .into_iter()
        .filter(|(_, paths)| paths.len() >= 2)
        .flat_map(|((size, _), paths)| paths.into_iter().map(move |p| (size, p)))
        .collect();

    // Stage 3: Parallel full BLAKE3 hash
    let full_results: Vec<(u64, String, PathBuf)> = full_candidates
        .into_par_iter()
        .filter_map(|(size, path)| full_blake3(&path, size).map(|h| (size, h, path)))
        .collect();

    let mut full_buckets: HashMap<(u64, String), Vec<PathBuf>> = HashMap::new();
    for (size, h, path) in full_results {
        full_buckets.entry((size, h)).or_default().push(path);
    }

    let mut groups: Vec<DuplicateGroup> = full_buckets
        .into_iter()
        .filter(|(_, paths)| paths.len() >= 2)
        .map(|((size, hash), mut paths)| {
            paths.sort();
            let wasted_bytes = size * (paths.len() as u64 - 1);
            DuplicateGroup {
                hash,
                size,
                wasted_bytes,
                files: paths
                    .into_iter()
                    .map(|p| p.to_string_lossy().to_string())
                    .collect(),
            }
        })
        .collect();

    groups.sort_by_key(|a| std::cmp::Reverse(a.wasted_bytes));
    let total_wasted_bytes = groups.iter().map(|g| g.wasted_bytes).sum();
    let total_duplicate_files = groups.iter().map(|g| g.files.len().saturating_sub(1)).sum();

    Ok(DuplicateReport {
        root: root.to_string(),
        groups,
        total_wasted_bytes,
        total_duplicate_files,
        elapsed_ms: start.elapsed().as_millis() as u64,
    })
}

pub fn delete_files(paths: &[String], use_recycle_bin: bool) -> DeleteFilesReport {
    let mut deleted_count = 0usize;
    let mut failed_count = 0usize;
    let mut bytes_freed = 0u64;
    let mut bytes_recycled = 0u64;
    let mut protected_roots: Vec<PathBuf> = Vec::new();
    let win_dir = crate::engine::cleaner::windows_dir();
    if win_dir.is_absolute() {
        protected_roots.push(win_dir);
    } else if let Some(sr) = std::env::var_os("SystemRoot") {
        protected_roots.push(PathBuf::from(sr));
    }
    for var in ["ProgramFiles", "ProgramFiles(x86)", "ProgramData"] {
        if let Some(val) = std::env::var_os(var) {
            protected_roots.push(PathBuf::from(val));
        }
    }
    let protected: Vec<String> = protected_roots
        .into_iter()
        .filter_map(|p| fs::canonicalize(p).ok())
        .map(|p| p.to_string_lossy().to_lowercase())
        .collect();

    for raw in paths {
        let p = Path::new(raw);
        let local_file = matches!(p.components().next(), Some(std::path::Component::Prefix(pre))
            if matches!(pre.kind(), std::path::Prefix::Disk(_)));
        let alternate_stream = p.components().any(
            |c| matches!(c, std::path::Component::Normal(s) if s.to_string_lossy().contains(':')),
        );
        if !local_file || alternate_stream || !regular_location(p) {
            failed_count += 1;
            continue;
        }
        let Ok(meta) = fs::symlink_metadata(p) else {
            failed_count += 1;
            continue;
        };
        if !meta.is_file() || meta.file_attributes() & FILE_ATTRIBUTE_REPARSE_POINT != 0 {
            failed_count += 1;
            continue;
        }
        let allowed = fs::canonicalize(p).is_ok_and(|target| {
            let target = target.to_string_lossy().to_lowercase();
            !protected
                .iter()
                .any(|dir| Path::new(&target).starts_with(dir))
        });
        if !allowed {
            failed_count += 1;
            continue;
        }
        if use_recycle_bin {
            let size = meta.len();
            match trash::delete(p) {
                Ok(_) => {
                    deleted_count += 1;
                    bytes_recycled += size;
                }
                Err(_) => {
                    failed_count += 1;
                }
            }
        } else if let Some(size) = crate::engine::cleaner::delete_file_by_handle(p, None) {
            deleted_count += 1;
            bytes_freed += size;
        } else {
            failed_count += 1;
        }
    }

    DeleteFilesReport {
        deleted_count,
        failed_count,
        bytes_freed,
        bytes_recycled,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::{SystemTime, UNIX_EPOCH};

    #[test]
    fn test_three_stage_blake3_duplicate_finder() {
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let dir = std::env::temp_dir().join(format!("mycleaner_dup_{nanos}"));
        fs::create_dir_all(&dir).unwrap();

        // Two identical files (> 8 KiB to exercise head+tail partial hash + full hash)
        let mut content_a = vec![b'A'; 12000];
        content_a[5000] = b'Z';
        let mut content_b = vec![b'A'; 12000];
        content_b[5000] = b'X'; // Same size, same head/tail, differs in middle!

        fs::write(dir.join("dup1.bin"), &content_a).unwrap();
        fs::write(dir.join("dup2.bin"), &content_a).unwrap();
        fs::write(dir.join("same_size_diff_mid.bin"), &content_b).unwrap();
        fs::write(dir.join("unique.bin"), b"small unique").unwrap();
        fs::create_dir(dir.join(".hidden")).unwrap();
        fs::write(dir.join(".hidden").join("duplicate.bin"), &content_a).unwrap();
        fs::write(dir.join("hardlink.bin"), &content_a).unwrap();
        fs::hard_link(dir.join("hardlink.bin"), dir.join("alias.bin")).unwrap();

        let report = find_duplicates(dir.to_str().unwrap(), 100, true).unwrap();
        assert_eq!(report.groups.len(), 1);
        assert_eq!(report.groups[0].files.len(), 2);
        assert_eq!(report.groups[0].size, 12000);
        assert_eq!(report.groups[0].wasted_bytes, 12000);

        let _ = fs::remove_dir_all(&dir);
    }
}
