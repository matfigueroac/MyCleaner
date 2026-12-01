use crate::engine::{cleaner, disk_analyzer};
use rayon::prelude::*;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, HashMap, HashSet};
use std::fs;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant, SystemTime};
use sysinfo::{ProcessesToUpdate, System};
use walkdir::WalkDir;

const MIN_BUILD_ARTIFACT_BYTES: u64 = 5 * 1024 * 1024;
const MIN_OLD_LOG_BYTES: u64 = 1024 * 1024;

const PROTECTED_EXTENSIONS: &[&str] = &[
    "pfx", "p12", "cer", "crt", "pem", "key", "env", "md", "ps1", "rs", "ts", "tsx", "js", "jsx",
    "py", "cs", "cpp", "h", "hpp", "java", "kt", "go", "json", "toml", "yaml", "yml", "sql", "db",
    "sqlite", "txt", "docx", "xlsx", "pdf", "vhdx", "vhd", "vmdk", "vdi", "ova", "ovf", "iso",
    "img", "qcow2",
];

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TopProcessInfo {
    pub name: String,
    pub pid: u32,
    pub memory_bytes: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SystemHealthSnapshot {
    pub drives: Vec<disk_analyzer::DriveInfo>,
    pub ram_total_bytes: u64,
    pub ram_used_bytes: u64,
    pub ram_free_bytes: u64,
    pub ram_used_pct: f64,
    pub top_ram_processes: Vec<TopProcessInfo>,
    pub pagefile_bytes: Option<u64>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DeepCleanItem {
    pub id: String,
    pub phase: String,
    pub phase_label: String,
    pub name: String,
    pub description: String,
    pub path: String,
    pub safety_label: String,
    pub recommended: bool,
    pub file_count: u64,
    pub total_bytes: u64,
    pub sample_files: Vec<String>,
    pub blocked_by_processes: Vec<String>,
    pub warning: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DeepCleanReport {
    pub system_health: SystemHealthSnapshot,
    pub items: Vec<DeepCleanItem>,
    pub protected_notes: Vec<String>,
    pub total_items: usize,
    pub total_files: u64,
    pub total_bytes: u64,
    pub recommended_bytes: u64,
    pub elapsed_ms: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DeepCleanItemResult {
    pub id: String,
    pub name: String,
    pub bytes_freed: u64,
    pub files_deleted: u64,
    pub files_skipped: u64,
    pub note: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DeepCleanResult {
    pub results: Vec<DeepCleanItemResult>,
    pub bytes_freed: u64,
    pub files_deleted: u64,
    pub files_skipped: u64,
    pub drive_c_before_free: u64,
    pub drive_c_after_free: u64,
    pub drive_c_total: u64,
    pub elapsed_ms: u64,
}

#[derive(Debug, Clone)]
enum DeepAction {
    CleanerRule {
        rule_id: String,
    },
    DirectoryTree {
        path: PathBuf,
        remove_root: bool,
        min_age: Option<Duration>,
        respect_protected_exts: bool,
        process_names: Vec<String>,
    },
    SingleFile {
        path: PathBuf,
        process_names: Vec<String>,
    },
    DirectoryGroup {
        paths: Vec<PathBuf>,
        remove_roots: bool,
        process_names: Vec<String>,
    },
    AgedFilesInDir {
        path: PathBuf,
        min_age: Duration,
        extensions: Option<Vec<String>>,
        process_names: Vec<String>,
    },
}

#[derive(Debug, Clone)]
struct StoredItem {
    name: String,
    action: DeepAction,
}

#[derive(Default)]
pub struct DeepCleanSession {
    items: HashMap<String, StoredItem>,
}

fn is_protected_extension(path: &Path) -> bool {
    path.extension()
        .and_then(|e| e.to_str())
        .is_some_and(|ext| {
            PROTECTED_EXTENSIONS
                .iter()
                .any(|p| p.eq_ignore_ascii_case(ext))
        })
}

fn contains_git_repo(dir: &Path) -> bool {
    if !dir.is_dir() || !cleaner::plain_path(dir) {
        return false;
    }
    WalkDir::new(dir)
        .max_depth(3)
        .follow_root_links(false)
        .follow_links(false)
        .into_iter()
        .filter_entry(|e| {
            !e.file_type().is_dir() || e.metadata().is_ok_and(|m| cleaner::is_plain(&m))
        })
        .flatten()
        .any(|e| e.file_name().to_string_lossy().eq_ignore_ascii_case(".git"))
}

fn system_drive_prefix() -> String {
    let win = cleaner::windows_dir();
    if let Some(std::path::Component::Prefix(prefix)) = win.components().next() {
        let s = prefix.as_os_str().to_string_lossy();
        if s.len() == 2 && s.ends_with(':') {
            return s.to_ascii_uppercase();
        }
    }
    std::env::var("SystemDrive")
        .ok()
        .filter(|s| s.len() == 2 && s.ends_with(':'))
        .map(|s| s.to_ascii_uppercase())
        .unwrap_or_else(|| "C:".to_string())
}

fn measure_tree(
    root: &Path,
    exclusions: &[String],
    min_age: Option<Duration>,
    respect_protected_exts: bool,
    allowed_exts: Option<&[&str]>,
) -> (u64, u64, Vec<String>) {
    if !cleaner::is_safe_path(root) || !cleaner::plain_path(root) || !root.is_dir() {
        return (0, 0, Vec::new());
    }
    let mut files = 0u64;
    let mut bytes = 0u64;
    let mut samples = Vec::new();

    let walker = WalkDir::new(root)
        .follow_root_links(false)
        .follow_links(false)
        .into_iter()
        .filter_entry(|e| {
            let name = e.file_name().to_string_lossy();
            !name.eq_ignore_ascii_case(".git")
                && !cleaner::is_excluded(e.path(), exclusions)
                && (!e.file_type().is_dir() || e.metadata().is_ok_and(|m| cleaner::is_plain(&m)))
        });

    for entry in walker.flatten().filter(|e| e.file_type().is_file()) {
        let p = entry.path();
        if respect_protected_exts && is_protected_extension(p) {
            continue;
        }
        if let Some(exts) = allowed_exts {
            let ok = p
                .extension()
                .and_then(|e| e.to_str())
                .is_some_and(|ext| exts.iter().any(|x| x.eq_ignore_ascii_case(ext)));
            if !ok {
                continue;
            }
        }
        if let Ok(meta) = entry.metadata() {
            if !cleaner::is_plain(&meta) {
                continue;
            }
            if let Some(min) = min_age {
                let old = meta
                    .modified()
                    .ok()
                    .and_then(|t| t.elapsed().ok())
                    .is_some_and(|a| a >= min);
                if !old {
                    continue;
                }
            }
            files += 1;
            bytes += meta.len();
            if samples.len() < 10 {
                samples.push(p.to_string_lossy().to_string());
            }
        }
    }
    (files, bytes, samples)
}

fn make_item_id(prefix: &str, key: &str) -> String {
    let hash = blake3::hash(key.to_lowercase().as_bytes()).to_hex();
    format!("{prefix}.{}", &hash[..12])
}

pub fn capture_system_health() -> SystemHealthSnapshot {
    let drives = disk_analyzer::list_drives();
    let mut sys = System::new();
    sys.refresh_memory();
    sys.refresh_processes(ProcessesToUpdate::All, true);

    let ram_total_bytes = sys.total_memory();
    let ram_used_bytes = sys.used_memory();
    let ram_free_bytes = ram_total_bytes.saturating_sub(ram_used_bytes);
    let ram_used_pct = if ram_total_bytes > 0 {
        ((ram_used_bytes as f64 / ram_total_bytes as f64) * 1000.0).round() / 10.0
    } else {
        0.0
    };

    let mut procs: Vec<TopProcessInfo> = sys
        .processes()
        .iter()
        .map(|(pid, p)| TopProcessInfo {
            name: p.name().to_string_lossy().to_string(),
            pid: pid.as_u32(),
            memory_bytes: p.memory(),
        })
        .collect();
    procs.sort_by_key(|a| std::cmp::Reverse(a.memory_bytes));
    procs.truncate(5);

    let pagefile_path = format!(r"{}\pagefile.sys", system_drive_prefix());
    let pagefile_bytes = fs::symlink_metadata(pagefile_path)
        .ok()
        .map(|m| m.len())
        .filter(|&len| len > 0);

    SystemHealthSnapshot {
        drives,
        ram_total_bytes,
        ram_used_bytes,
        ram_free_bytes,
        ram_used_pct,
        top_ram_processes: procs,
        pagefile_bytes,
    }
}

fn drive_c_stats() -> (u64, u64) {
    let sys_drive = system_drive_prefix();
    for d in disk_analyzer::list_drives() {
        if d.mount_point.to_ascii_uppercase().starts_with(&sys_drive) {
            return (d.available_bytes, d.total_bytes);
        }
    }
    (0, 0)
}

fn resolve_workspace_roots(configured: &[String]) -> Vec<PathBuf> {
    let mut candidates: Vec<(String, PathBuf)> = Vec::new();
    for raw in configured {
        let trimmed = raw.trim();
        if trimmed.is_empty() {
            continue;
        }
        let c = PathBuf::from(trimmed);
        if c.is_dir() && cleaner::is_safe_path(&c) && cleaner::plain_path(&c) {
            let norm = cleaner::normalize_existing(&c);
            candidates.push((norm, c));
        }
    }
    // Sort shortest first so parent workspace roots supersede nested child paths.
    candidates.sort_by_key(|(norm, _)| norm.len());
    let mut kept: Vec<(String, PathBuf)> = Vec::new();
    for (norm, path) in candidates {
        if !kept
            .iter()
            .any(|(parent, _)| cleaner::within(&norm, parent))
        {
            kept.push((norm, path));
        }
    }
    kept.into_iter().map(|(_, path)| path).collect()
}

/// Extracts a `(product_template, parsed_version_tuple)` from a versioned name
/// like `MyApp-1.4.2-Setup-x64.exe` -> `("myapp-{v}-setup-x64.exe", vec![1, 4, 2])`.
pub(crate) fn parse_versioned_name(name: &str) -> Option<(String, Vec<u64>)> {
    let lower = name.to_lowercase();
    let bytes = lower.as_bytes();
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i].is_ascii_digit() {
            let prev_ok = i == 0 || matches!(bytes[i - 1], b'-' | b'_' | b' ' | b'v' | b'.');
            if prev_ok {
                let start = i;
                let mut parts = Vec::new();
                let mut cur = i;
                while cur < bytes.len() {
                    let num_start = cur;
                    while cur < bytes.len() && bytes[cur].is_ascii_digit() {
                        cur += 1;
                    }
                    if cur == num_start {
                        break;
                    }
                    let num = lower[num_start..cur].parse::<u64>().ok()?;
                    parts.push(num);
                    if cur < bytes.len()
                        && bytes[cur] == b'.'
                        && cur + 1 < bytes.len()
                        && bytes[cur + 1].is_ascii_digit()
                    {
                        cur += 1;
                    } else {
                        break;
                    }
                }
                let next_ok = cur == bytes.len() || matches!(bytes[cur], b'-' | b'_' | b' ' | b'.');
                if parts.len() >= 2 && next_ok {
                    // Reject dates like 2026.11.25 (year >= 2000 as major)
                    if parts[0] >= 1990 && parts[0] <= 2100 && parts.len() == 3 {
                        i = cur;
                        continue;
                    }
                    let mut template = String::with_capacity(lower.len());
                    template.push_str(&lower[..start]);
                    template.push_str("{v}");
                    template.push_str(&lower[cur..]);
                    return Some((template, parts));
                }
                i = cur;
                continue;
            }
        }
        i += 1;
    }
    None
}

fn is_installer_or_preview_entry(name: &str, is_dir: bool) -> bool {
    if is_dir {
        return false;
    }
    let lower = name.to_lowercase();
    (lower.ends_with(".exe")
        || lower.ends_with(".msi")
        || lower.ends_with(".msix")
        || lower.ends_with(".appx")
        || lower.ends_with(".zip"))
        && !lower.ends_with(".sha256")
}

fn scan_versioned_dir(
    dir: &Path,
    exclusions: &[String],
    items: &mut Vec<(DeepCleanItem, StoredItem)>,
    protected_notes: &mut Vec<String>,
) {
    if !cleaner::is_safe_path(dir) || !cleaner::plain_path(dir) || !dir.is_dir() {
        return;
    }
    let Ok(entries) = fs::read_dir(dir) else {
        return;
    };

    #[derive(Clone)]
    struct Candidate {
        path: PathBuf,
        name: String,
        is_dir: bool,
        version: Vec<u64>,
        modified: SystemTime,
    }

    let mut groups: BTreeMap<(String, bool), Vec<Candidate>> = BTreeMap::new();
    for entry in entries.flatten() {
        let p = entry.path();
        if cleaner::is_excluded(&p, exclusions) {
            continue;
        }
        let Ok(meta) = fs::symlink_metadata(&p) else {
            continue;
        };
        if !cleaner::is_plain(&meta) {
            continue;
        }
        let is_dir = meta.is_dir();
        if is_dir && contains_git_repo(&p) {
            continue;
        }
        let name = entry.file_name().to_string_lossy().to_string();
        if !is_installer_or_preview_entry(&name, is_dir) {
            continue;
        }
        if let Some((template, version)) = parse_versioned_name(&name) {
            let modified = meta.modified().unwrap_or(SystemTime::UNIX_EPOCH);
            groups
                .entry((template, is_dir))
                .or_default()
                .push(Candidate {
                    path: p,
                    name,
                    is_dir,
                    version,
                    modified,
                });
        }
    }

    for ((_, _), mut group) in groups {
        if group.len() < 2 {
            continue;
        }
        group.sort_by(|a, b| {
            a.version
                .cmp(&b.version)
                .then_with(|| a.modified.cmp(&b.modified))
        });
        let latest = group.pop().unwrap();
        protected_notes.push(format!(
            "Última versión protegida: {} ({})",
            latest.name,
            dir.to_string_lossy()
        ));

        for old in group {
            let (file_count, total_bytes, sample_files, action) = if old.is_dir {
                let (fc, tb, sf) = measure_tree(&old.path, exclusions, None, true, None);
                (
                    fc,
                    tb,
                    sf,
                    DeepAction::DirectoryTree {
                        path: old.path.clone(),
                        remove_root: true,
                        min_age: None,
                        respect_protected_exts: true,
                        process_names: Vec::new(),
                    },
                )
            } else {
                let sz = fs::symlink_metadata(&old.path)
                    .map(|m| m.len())
                    .unwrap_or(0);
                (
                    1,
                    sz,
                    vec![old.path.to_string_lossy().to_string()],
                    DeepAction::SingleFile {
                        path: old.path.clone(),
                        process_names: Vec::new(),
                    },
                )
            };
            if total_bytes < 5 * 1024 * 1024 {
                continue;
            }
            let id = make_item_id("oldver", &old.path.to_string_lossy());
            let name = format!("Versión anterior: {}", old.name);
            let desc = format!(
                "Reemplazada por la versión más reciente ({}). Nunca afecta la aplicación final.",
                latest.name
            );
            items.push((
                DeepCleanItem {
                    id: id.clone(),
                    phase: "old_versions".into(),
                    phase_label: "Versiones anteriores y temporales".into(),
                    name: name.clone(),
                    description: desc,
                    path: old.path.to_string_lossy().to_string(),
                    safety_label: "Versión anterior · Revisar".into(),
                    recommended: false,
                    file_count,
                    total_bytes,
                    sample_files,
                    blocked_by_processes: Vec::new(),
                    warning: Some("Revisa que no necesites conservar esta versión anterior antes de eliminarla.".into()),
                },
                StoredItem { name, action },
            ));
        }
    }
}

fn scan_workspaces(
    roots: &[PathBuf],
    exclusions: &[String],
    active_procs: &HashSet<String>,
) -> (Vec<(DeepCleanItem, StoredItem)>, Vec<String>) {
    let mut results = Vec::new();
    let mut protected_notes = Vec::new();

    let cargo_running: Vec<String> = ["cargo.exe", "rustc.exe"]
        .iter()
        .filter(|p| active_procs.contains(&p.to_lowercase()))
        .map(|s| s.to_string())
        .collect();

    for root in roots {
        // Walk configured workspace projects up to depth 4 (skipping .git, node_modules, Archive, Backups)
        let mut rust_targets = Vec::new();
        let mut py_web_caches: BTreeMap<PathBuf, Vec<PathBuf>> = BTreeMap::new();
        let mut versioned_dirs = Vec::new();

        let mut stack = vec![(root.clone(), 0usize)];
        while let Some((dir, depth)) = stack.pop() {
            if depth > 4 || !cleaner::plain_path(&dir) || cleaner::is_excluded(&dir, exclusions) {
                continue;
            }
            let Ok(entries) = fs::read_dir(&dir) else {
                continue;
            };
            for entry in entries.flatten() {
                let p = entry.path();
                let Ok(meta) = fs::symlink_metadata(&p) else {
                    continue;
                };
                if !meta.is_dir() || !cleaner::is_plain(&meta) {
                    continue;
                }
                let fname = entry.file_name().to_string_lossy().to_string();
                let lower = fname.to_lowercase();

                if matches!(
                    lower.as_str(),
                    ".git" | "node_modules" | ".venv" | "venv" | ".scratch" | "archive" | "backups"
                ) {
                    continue;
                }

                // Rust target/ verified by sibling Cargo.toml
                if lower == "target" && dir.join("Cargo.toml").is_file() {
                    rust_targets.push(p);
                    continue;
                }

                // Regenerable Python/Web build caches
                if matches!(
                    lower.as_str(),
                    "__pycache__"
                        | ".pytest_cache"
                        | ".mypy_cache"
                        | ".ruff_cache"
                        | ".turbo"
                        | ".parcel-cache"
                ) {
                    py_web_caches.entry(dir.clone()).or_default().push(p);
                    continue;
                }
                if lower == ".next" && p.join("cache").is_dir() {
                    py_web_caches
                        .entry(dir.clone())
                        .or_default()
                        .push(p.join("cache"));
                    continue;
                }

                // Versioned installer / release directories (always opt-in, never pre-selected)
                if matches!(lower.as_str(), "dist" | "release" | "releases" | "out") {
                    versioned_dirs.push(p.clone());
                }

                stack.push((p, depth + 1));
            }
        }

        // Measure Rust targets in parallel
        let rust_items: Vec<(DeepCleanItem, StoredItem)> = rust_targets
            .par_iter()
            .filter_map(|tp| {
                let (fc, tb, sf) = measure_tree(tp, exclusions, None, false, None);
                if tb < MIN_BUILD_ARTIFACT_BYTES {
                    return None;
                }
                let proj = tp
                    .parent()
                    .and_then(|p| p.file_name())
                    .map(|n| n.to_string_lossy().to_string())
                    .unwrap_or_else(|| "Proyecto Rust".into());
                let id = make_item_id("rust_target", &tp.to_string_lossy());
                let name = format!("Compilación Rust (target/): {proj}");
                let blocked = !cargo_running.is_empty();
                Some((
                    DeepCleanItem {
                        id,
                        phase: "build_artifacts".into(),
                        phase_label: "Compilaciones regenerables".into(),
                        name: name.clone(),
                        description: "Artefactos intermedios de Rust verificados con Cargo.toml. Se regeneran con cargo build sin afectar el código.".into(),
                        path: tp.to_string_lossy().to_string(),
                        safety_label: if blocked {
                            "Bloqueado · Cargo activo".into()
                        } else {
                            "Seguro · Regenerable".into()
                        },
                        recommended: !blocked,
                        file_count: fc,
                        total_bytes: tb,
                        sample_files: sf,
                        blocked_by_processes: cargo_running.clone(),
                        warning: None,
                    },
                    StoredItem {
                        name,
                        action: DeepAction::DirectoryTree {
                            path: tp.clone(),
                            remove_root: true,
                            min_age: None,
                            respect_protected_exts: false,
                            process_names: vec!["cargo.exe".into(), "rustc.exe".into()],
                        },
                    },
                ))
            })
            .collect();
        results.extend(rust_items);

        // Measure Python/Web caches per project
        for (proj_dir, cache_dirs) in py_web_caches {
            let mut fc = 0u64;
            let mut tb = 0u64;
            let mut sf = Vec::new();
            for cd in &cache_dirs {
                let (c, b, s) = measure_tree(cd, exclusions, None, false, None);
                fc += c;
                tb += b;
                for sample in s {
                    if sf.len() < 10 {
                        sf.push(sample);
                    }
                }
            }
            if tb < MIN_BUILD_ARTIFACT_BYTES {
                continue;
            }
            let proj = proj_dir
                .file_name()
                .map(|n| n.to_string_lossy().to_string())
                .unwrap_or_else(|| "Proyecto".into());
            let id = make_item_id("build_cache", &proj_dir.to_string_lossy());
            let name = format!("Cachés de compilación/lint: {proj}");
            results.push((
                DeepCleanItem {
                    id,
                    phase: "build_artifacts".into(),
                    phase_label: "Compilaciones regenerables".into(),
                    name: name.clone(),
                    description: "Carpetas __pycache__, .pytest_cache, .ruff_cache, .mypy_cache o cachés web regenerables.".into(),
                    path: proj_dir.to_string_lossy().to_string(),
                    safety_label: "Seguro · Regenerable".into(),
                    recommended: true,
                    file_count: fc,
                    total_bytes: tb,
                    sample_files: sf,
                    blocked_by_processes: Vec::new(),
                    warning: None,
                },
                StoredItem {
                    name,
                    action: DeepAction::DirectoryGroup {
                        paths: cache_dirs,
                        remove_roots: true,
                        process_names: Vec::new(),
                    },
                },
            ));
        }

        // Measure versioned installers (protects newest and leaves older copies opt-in)
        for vd in versioned_dirs {
            scan_versioned_dir(&vd, exclusions, &mut results, &mut protected_notes);
        }
    }

    (results, protected_notes)
}

fn scan_old_logs_and_sessions(
    exclusions: &[String],
) -> (Vec<(DeepCleanItem, StoredItem)>, Vec<String>) {
    let mut results = Vec::new();
    let protected_notes = Vec::new();

    if let Some(local) = dirs::data_local_dir() {
        let crash_dumps = local.join("CrashDumps");
        if crash_dumps.is_dir() && cleaner::is_safe_path(&crash_dumps) {
            let (fc, tb, sf) = measure_tree(&crash_dumps, exclusions, None, false, Some(&["dmp"]));
            if tb >= MIN_OLD_LOG_BYTES {
                let id = "logs.crash_dumps".to_string();
                let name = "Volcados de fallos (CrashDumps)".to_string();
                results.push((
                    DeepCleanItem {
                        id,
                        phase: "old_logs".into(),
                        phase_label: "Sesiones y logs antiguos".into(),
                        name: name.clone(),
                        description:
                            "Archivos .dmp de diagnóstico de fallos anteriores de aplicaciones."
                                .into(),
                        path: crash_dumps.to_string_lossy().to_string(),
                        safety_label: "Seguro · Diagnóstico".into(),
                        recommended: true,
                        file_count: fc,
                        total_bytes: tb,
                        sample_files: sf,
                        blocked_by_processes: Vec::new(),
                        warning: None,
                    },
                    StoredItem {
                        name,
                        action: DeepAction::AgedFilesInDir {
                            path: crash_dumps,
                            min_age: Duration::ZERO,
                            extensions: Some(vec!["dmp".into()]),
                            process_names: Vec::new(),
                        },
                    },
                ));
            }
        }
    }

    (results, protected_notes)
}

pub fn scan_deep_clean(
    exclusions: &[String],
    workspace_roots: &[String],
) -> (DeepCleanReport, DeepCleanSession) {
    let start = Instant::now();
    let system_health = capture_system_health();
    let active_procs = cleaner::running_process_names();

    let mut all_items: Vec<DeepCleanItem> = Vec::new();
    let mut session = DeepCleanSession::default();
    let mut protected_notes: Vec<String> = vec![
        "Carpetas personales (Documentos, Descargas, Escritorio, Imágenes, Vídeos), código fuente y repositorios .git están protegidos por diseño.".into(),
        "Cookies, contraseñas, marcadores y sesiones de navegadores nunca se tocan en la limpieza profunda.".into(),
    ];

    // Phase 1 & 2: Safe system/browser/GPU caches + developer package caches via cleaner engine
    let safe_system_rule_ids: Vec<String> = [
        "chrome.cache",
        "edge.cache",
        "brave.cache",
        "vivaldi.cache",
        "opera.cache",
        "operagx.cache",
        "firefox.cache",
        "win.user_temp_recent",
        "win.sys_temp",
        "win.thumbnails",
        "win.shader_cache",
        "app.discord",
        "app.steam",
        "dev.vscode",
    ]
    .iter()
    .map(|s| s.to_string())
    .collect();

    let dev_cache_rule_ids: Vec<String> = [
        "dev.npm",
        "dev.pnpm_yarn",
        "dev.pip",
        "dev.uv",
        "dev.electron",
        "dev.nuget",
        "dev.gradle",
        "dev.cargo",
    ]
    .iter()
    .map(|s| s.to_string())
    .collect();

    let mut combined_ids = safe_system_rule_ids.clone();
    combined_ids.extend(dev_cache_rule_ids.clone());
    let rule_meta: HashMap<String, cleaner::CleanRuleInfo> = cleaner::list_rules()
        .into_iter()
        .map(|r| (r.id.clone(), r))
        .collect();
    let dev_set: HashSet<&str> = dev_cache_rule_ids.iter().map(String::as_str).collect();

    let cleaner_report = cleaner::analyze_rules(Some(combined_ids), exclusions);
    for r in cleaner_report.rules {
        let is_dev = dev_set.contains(r.id.as_str());
        let blocked = !r.running_processes.is_empty();
        if r.total_bytes == 0 && !blocked {
            continue;
        }
        if blocked {
            protected_notes.push(format!(
                "{} protegido automáticamente porque está en ejecución: {}",
                r.name,
                r.running_processes.join(", ")
            ));
        }
        let meta = rule_meta.get(&r.id);
        let id = format!("rule.{}", r.id);
        let display_name = if r.category == "Browsers" {
            format!("{} — {}", r.group, r.name)
        } else {
            r.name.clone()
        };
        let description = meta
            .map(|m| m.description.clone())
            .unwrap_or_else(|| r.group.clone());
        let path = r
            .sample_files
            .first()
            .and_then(|s| Path::new(s).parent())
            .map(|p| p.to_string_lossy().to_string())
            .unwrap_or_else(|| r.group.clone());

        all_items.push(DeepCleanItem {
            id: id.clone(),
            phase: if is_dev {
                "dev_caches"
            } else {
                "system_caches"
            }
            .into(),
            phase_label: if is_dev {
                "Cachés de desarrollo"
            } else {
                "Sistema, navegadores y GPU"
            }
            .into(),
            name: display_name.clone(),
            description,
            path,
            safety_label: if blocked {
                "Bloqueado · App activa".into()
            } else {
                "Seguro · Caché".into()
            },
            recommended: !blocked,
            file_count: r.file_count,
            total_bytes: r.total_bytes,
            sample_files: r.sample_files,
            blocked_by_processes: r.running_processes,
            warning: meta.and_then(|m| m.warning.clone()),
        });
        session.items.insert(
            id,
            StoredItem {
                name: display_name,
                action: DeepAction::CleanerRule { rule_id: r.id },
            },
        );
    }

    // Phase 3 & 4: User-configured workspaces (opt-in: Rust targets, build caches, old installers)
    let workspaces = resolve_workspace_roots(workspace_roots);
    if workspaces.is_empty() {
        protected_notes.push(
            "El escaneo de carpetas de desarrollo (target/, cachés de compilación) es opcional y puede activarse en Ajustes."
                .into(),
        );
    } else {
        let (ws_items, ws_notes) = scan_workspaces(&workspaces, exclusions, &active_procs);
        protected_notes.extend(ws_notes);
        for (item, stored) in ws_items {
            session.items.insert(item.id.clone(), stored);
            all_items.push(item);
        }
    }

    // Phase 5: Diagnostic crash dumps
    let (log_items, log_notes) = scan_old_logs_and_sessions(exclusions);
    protected_notes.extend(log_notes);
    for (item, stored) in log_items {
        session.items.insert(item.id.clone(), stored);
        all_items.push(item);
    }

    if let Some(pf) = system_health.pagefile_bytes {
        if pf >= 16 * 1024 * 1024 * 1024 {
            protected_notes.push(format!(
                "Archivo del sistema {}\\pagefile.sys ocupa {:.1} GiB (administrado por Windows, solo informativo).",
                system_drive_prefix(),
                pf as f64 / (1024.0 * 1024.0 * 1024.0)
            ));
        }
    }

    all_items.sort_by_key(|a| std::cmp::Reverse(a.total_bytes));

    let total_items = all_items.len();
    let total_files = all_items.iter().map(|i| i.file_count).sum();
    let total_bytes = all_items.iter().map(|i| i.total_bytes).sum();
    let recommended_bytes = all_items
        .iter()
        .filter(|i| i.recommended && i.blocked_by_processes.is_empty())
        .map(|i| i.total_bytes)
        .sum();

    let report = DeepCleanReport {
        system_health,
        items: all_items,
        protected_notes,
        total_items,
        total_files,
        total_bytes,
        recommended_bytes,
        elapsed_ms: start.elapsed().as_millis() as u64,
    };
    (report, session)
}

fn clean_tree_safe(
    root: &Path,
    remove_root: bool,
    min_age: Option<Duration>,
    respect_protected_exts: bool,
    allowed_exts: Option<&[String]>,
    exclusions: &[String],
) -> (u64, u64, u64) {
    if !cleaner::is_safe_path(root) || !cleaner::plain_path(root) || !root.is_dir() {
        return (0, 0, 0);
    }
    let mut bytes_freed = 0u64;
    let mut files_deleted = 0u64;
    let mut files_skipped = 0u64;

    let walker = WalkDir::new(root)
        .follow_root_links(false)
        .follow_links(false)
        .into_iter()
        .filter_entry(|e| {
            let name = e.file_name().to_string_lossy();
            !name.eq_ignore_ascii_case(".git")
                && !cleaner::is_excluded(e.path(), exclusions)
                && (!e.file_type().is_dir() || e.metadata().is_ok_and(|m| cleaner::is_plain(&m)))
        });

    for entry in walker.flatten().filter(|e| e.file_type().is_file()) {
        let p = entry.path();
        if respect_protected_exts && is_protected_extension(p) {
            continue;
        }
        if let Some(exts) = allowed_exts {
            let ok = p
                .extension()
                .and_then(|e| e.to_str())
                .is_some_and(|ext| exts.iter().any(|x| x.eq_ignore_ascii_case(ext)));
            if !ok {
                continue;
            }
        }
        if let Some(age) = min_age {
            let Ok(meta) = entry.metadata() else {
                continue;
            };
            if !cleaner::old_enough(&meta, Some(age)) {
                continue;
            }
        }
        if let Some(size) = cleaner::remove_candidate(p, min_age) {
            bytes_freed += size;
            files_deleted += 1;
        } else {
            files_skipped += 1;
        }
    }
    cleaner::remove_empty_subdirs(root, remove_root, exclusions, true);
    (bytes_freed, files_deleted, files_skipped)
}

impl DeepCleanSession {
    pub fn clean(
        &self,
        item_ids: &[String],
        exclusions: &[String],
    ) -> Result<DeepCleanResult, String> {
        if item_ids.is_empty() {
            return Err("Selecciona al menos un elemento para limpiar.".into());
        }
        let mut seen = HashSet::new();
        let mut selected: Vec<(String, StoredItem)> = Vec::new();
        for id in item_ids {
            if !seen.insert(id) {
                continue;
            }
            let stored = self.items.get(id).ok_or_else(|| {
                "La selección ya no pertenece al escaneo actual. Vuelve a escanear.".to_string()
            })?;
            selected.push((id.clone(), stored.clone()));
        }

        let start = Instant::now();
        let (drive_c_before_free, drive_c_total) = drive_c_stats();

        let mut rule_items: Vec<(String, StoredItem, String)> = Vec::new();
        let mut other_items: Vec<(String, StoredItem)> = Vec::new();
        for (id, stored) in selected {
            if let DeepAction::CleanerRule { rule_id } = &stored.action {
                let rid = rule_id.clone();
                rule_items.push((id, stored, rid));
            } else {
                other_items.push((id, stored));
            }
        }

        let mut results: Vec<DeepCleanItemResult> = Vec::new();
        if !rule_items.is_empty() {
            let rule_ids: Vec<String> = rule_items.iter().map(|(_, _, rid)| rid.clone()).collect();
            let rep = cleaner::clean_rules(rule_ids, exclusions);
            let mut by_rule: HashMap<String, cleaner::RuleCleanResult> =
                rep.results.into_iter().map(|r| (r.id.clone(), r)).collect();
            for (id, stored, rid) in rule_items {
                if let Some(r) = by_rule.remove(&rid) {
                    results.push(DeepCleanItemResult {
                        id,
                        name: stored.name,
                        bytes_freed: r.bytes_freed,
                        files_deleted: r.files_deleted,
                        files_skipped: r.files_skipped,
                        note: r.note,
                    });
                } else {
                    results.push(DeepCleanItemResult {
                        id,
                        name: stored.name,
                        bytes_freed: 0,
                        files_deleted: 0,
                        files_skipped: 0,
                        note: None,
                    });
                }
            }
        }

        if !other_items.is_empty() {
            let active_procs = cleaner::running_process_names();
            let other_results: Vec<DeepCleanItemResult> = other_items
                .par_iter()
                .map(|(id, stored)| match &stored.action {
                    DeepAction::CleanerRule { .. } => unreachable!(),
                    DeepAction::DirectoryTree {
                        path,
                        remove_root,
                        min_age,
                        respect_protected_exts,
                        process_names,
                    } => {
                        let blocked: Vec<_> = process_names
                            .iter()
                            .filter(|p| active_procs.contains(&p.to_lowercase()))
                            .cloned()
                            .collect();
                        if !blocked.is_empty() {
                            return DeepCleanItemResult {
                                id: id.clone(),
                                name: stored.name.clone(),
                                bytes_freed: 0,
                                files_deleted: 0,
                                files_skipped: 0,
                                note: Some(format!(
                                    "Omitido por proceso activo: {}",
                                    blocked.join(", ")
                                )),
                            };
                        }
                        let (b, d, s) = clean_tree_safe(
                            path,
                            *remove_root,
                            *min_age,
                            *respect_protected_exts,
                            None,
                            exclusions,
                        );
                        DeepCleanItemResult {
                            id: id.clone(),
                            name: stored.name.clone(),
                            bytes_freed: b,
                            files_deleted: d,
                            files_skipped: s,
                            note: None,
                        }
                    }
                    DeepAction::SingleFile {
                        path,
                        process_names,
                    } => {
                        let blocked: Vec<_> = process_names
                            .iter()
                            .filter(|p| active_procs.contains(&p.to_lowercase()))
                            .cloned()
                            .collect();
                        if !blocked.is_empty() {
                            return DeepCleanItemResult {
                                id: id.clone(),
                                name: stored.name.clone(),
                                bytes_freed: 0,
                                files_deleted: 0,
                                files_skipped: 1,
                                note: Some(format!(
                                    "Omitido por proceso activo: {}",
                                    blocked.join(", ")
                                )),
                            };
                        }
                        if cleaner::is_excluded(path, exclusions) {
                            return DeepCleanItemResult {
                                id: id.clone(),
                                name: stored.name.clone(),
                                bytes_freed: 0,
                                files_deleted: 0,
                                files_skipped: 1,
                                note: Some("Protegido por exclusión.".into()),
                            };
                        }
                        if let Some(size) = cleaner::remove_candidate(path, None) {
                            DeepCleanItemResult {
                                id: id.clone(),
                                name: stored.name.clone(),
                                bytes_freed: size,
                                files_deleted: 1,
                                files_skipped: 0,
                                note: None,
                            }
                        } else {
                            DeepCleanItemResult {
                                id: id.clone(),
                                name: stored.name.clone(),
                                bytes_freed: 0,
                                files_deleted: 0,
                                files_skipped: 1,
                                note: Some("Archivo en uso o no disponible.".into()),
                            }
                        }
                    }
                    DeepAction::DirectoryGroup {
                        paths,
                        remove_roots,
                        process_names,
                    } => {
                        let blocked: Vec<_> = process_names
                            .iter()
                            .filter(|p| active_procs.contains(&p.to_lowercase()))
                            .cloned()
                            .collect();
                        if !blocked.is_empty() {
                            return DeepCleanItemResult {
                                id: id.clone(),
                                name: stored.name.clone(),
                                bytes_freed: 0,
                                files_deleted: 0,
                                files_skipped: 0,
                                note: Some(format!(
                                    "Omitido por proceso activo: {}",
                                    blocked.join(", ")
                                )),
                            };
                        }
                        let mut tb = 0u64;
                        let mut td = 0u64;
                        let mut ts = 0u64;
                        for p in paths {
                            let (b, d, s) =
                                clean_tree_safe(p, *remove_roots, None, false, None, exclusions);
                            tb += b;
                            td += d;
                            ts += s;
                        }
                        DeepCleanItemResult {
                            id: id.clone(),
                            name: stored.name.clone(),
                            bytes_freed: tb,
                            files_deleted: td,
                            files_skipped: ts,
                            note: None,
                        }
                    }
                    DeepAction::AgedFilesInDir {
                        path,
                        min_age,
                        extensions,
                        process_names,
                    } => {
                        let blocked: Vec<_> = process_names
                            .iter()
                            .filter(|p| active_procs.contains(&p.to_lowercase()))
                            .cloned()
                            .collect();
                        if !blocked.is_empty() {
                            return DeepCleanItemResult {
                                id: id.clone(),
                                name: stored.name.clone(),
                                bytes_freed: 0,
                                files_deleted: 0,
                                files_skipped: 0,
                                note: Some(format!(
                                    "Omitido por proceso activo: {}",
                                    blocked.join(", ")
                                )),
                            };
                        }
                        let age = (*min_age > Duration::ZERO).then_some(*min_age);
                        let (b, d, s) = clean_tree_safe(
                            path,
                            false,
                            age,
                            false,
                            extensions.as_deref(),
                            exclusions,
                        );
                        DeepCleanItemResult {
                            id: id.clone(),
                            name: stored.name.clone(),
                            bytes_freed: b,
                            files_deleted: d,
                            files_skipped: s,
                            note: None,
                        }
                    }
                })
                .collect();
            results.extend(other_results);
        }

        let bytes_freed = results.iter().map(|r| r.bytes_freed).sum();
        let files_deleted = results.iter().map(|r| r.files_deleted).sum();
        let files_skipped = results.iter().map(|r| r.files_skipped).sum();
        let (drive_c_after_free, _) = drive_c_stats();

        Ok(DeepCleanResult {
            results,
            bytes_freed,
            files_deleted,
            files_skipped,
            drive_c_before_free,
            drive_c_after_free,
            drive_c_total,
            elapsed_ms: start.elapsed().as_millis() as u64,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::UNIX_EPOCH;

    fn make_sandbox(label: &str) -> PathBuf {
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let dir = std::env::temp_dir().join(format!("mycleaner_deep_{label}_{nanos}"));
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn parses_versioned_installers_and_always_protects_latest_version() {
        assert_eq!(
            parse_versioned_name("MyApp-0.4.31-Setup-x64.exe"),
            Some(("myapp-{v}-setup-x64.exe".into(), vec![0, 4, 31]))
        );
        assert_eq!(
            parse_versioned_name("sample-1.12.8.zip"),
            Some(("sample-{v}.zip".into(), vec![1, 12, 8]))
        );
        assert_eq!(parse_versioned_name("backup-2026.11.25.zip"), None);

        let dir = make_sandbox("versions");
        let payload = vec![0u8; 6 * 1024 * 1024];
        fs::write(dir.join("App-0.4.20-Setup-x64.exe"), &payload).unwrap();
        fs::write(dir.join("App-0.4.30-Setup-x64.exe"), &payload).unwrap();
        fs::write(dir.join("App-0.4.32-Setup-x64.exe"), &payload).unwrap();

        let mut items = Vec::new();
        let mut notes = Vec::new();
        scan_versioned_dir(&dir, &[], &mut items, &mut notes);

        let paths: Vec<_> = items.iter().map(|(i, _)| i.path.clone()).collect();
        assert_eq!(paths.len(), 2);
        assert!(items.iter().all(|(i, _)| !i.recommended));
        assert!(paths
            .iter()
            .any(|p| p.ends_with("App-0.4.20-Setup-x64.exe")));
        assert!(paths
            .iter()
            .any(|p| p.ends_with("App-0.4.30-Setup-x64.exe")));
        assert!(!paths
            .iter()
            .any(|p| p.ends_with("App-0.4.32-Setup-x64.exe")));
        assert!(notes.iter().any(|n| n.contains("App-0.4.32-Setup-x64.exe")));

        let _ = fs::remove_dir_all(dir);
    }

    #[test]
    fn rust_target_requires_cargo_toml_and_protected_extensions_survive_work_clean() {
        let root = make_sandbox("workspace");
        let real_rust = root.join("RealRust");
        let fake_proj = root.join("NotRust");
        fs::create_dir_all(real_rust.join("target")).unwrap();
        fs::create_dir_all(fake_proj.join("target")).unwrap();
        fs::write(real_rust.join("Cargo.toml"), "[package]\nname='a'\n").unwrap();
        let big = vec![1u8; 6 * 1024 * 1024];
        fs::write(real_rust.join("target\\artifact.rlib"), &big).unwrap();
        fs::write(fake_proj.join("target\\data.bin"), &big).unwrap();

        let (found, _) = scan_workspaces(std::slice::from_ref(&root), &[], &HashSet::new());
        assert_eq!(found.len(), 1);
        assert!(found[0].0.path.ends_with(r"RealRust\target"));

        // Verify protected extensions survive cleanup (including VM disks)
        let work_dir = root.join("mixed_work");
        fs::create_dir_all(&work_dir).unwrap();
        fs::write(work_dir.join("cert.cer"), b"cert").unwrap();
        fs::write(work_dir.join("notes.md"), b"doc").unwrap();
        fs::write(work_dir.join("disk.vhdx"), b"vm").unwrap();
        fs::write(work_dir.join("temp.bin"), b"junk").unwrap();
        let (freed, deleted, _) = clean_tree_safe(&work_dir, false, None, true, None, &[]);
        assert_eq!(deleted, 1);
        assert_eq!(freed, 4);
        assert!(work_dir.join("cert.cer").exists());
        assert!(work_dir.join("notes.md").exists());
        assert!(work_dir.join("disk.vhdx").exists());
        assert!(!work_dir.join("temp.bin").exists());

        let _ = fs::remove_dir_all(root);
    }

    #[test]
    fn session_rejects_unknown_ids() {
        let session = DeepCleanSession::default();
        assert!(session.clean(&["unknown.id".into()], &[]).is_err());
        assert!(session.clean(&[], &[]).is_err());
    }

    #[test]
    fn resolve_workspace_roots_deduplicates_nested_and_trailing_slashes() {
        let sandbox = make_sandbox("ws_dedup");
        let child = sandbox.join("subproj");
        fs::create_dir_all(&child).unwrap();
        let raw = vec![
            format!("{}\\", child.display()),
            sandbox.to_string_lossy().replace('\\', "/"),
            format!("{}\\", sandbox.display()),
        ];
        let resolved = resolve_workspace_roots(&raw);
        assert_eq!(resolved.len(), 1);
        let _ = fs::remove_dir_all(sandbox);
    }
}
