use glob_match::glob_match;
use rayon::prelude::*;
use serde::{Deserialize, Serialize};
use std::collections::HashSet;
use std::ffi::OsString;
use std::fs::{self, Metadata, OpenOptions};
use std::mem::{size_of, size_of_val};
use std::os::windows::ffi::OsStringExt;
use std::os::windows::fs::{MetadataExt, OpenOptionsExt};
use std::os::windows::io::AsRawHandle;
use std::os::windows::process::CommandExt;
use std::path::{Component, Path, PathBuf, Prefix};
use std::process::Command;
use std::sync::LazyLock;
use std::time::{Duration, Instant};
use sysinfo::System;
use walkdir::WalkDir;
use windows_sys::Win32::Storage::FileSystem::{
    FileDispositionInfo, GetFinalPathNameByHandleW, GetLongPathNameW, SetFileInformationByHandle,
    DELETE, FILE_ATTRIBUTE_REPARSE_POINT, FILE_DISPOSITION_INFO, FILE_FLAG_OPEN_REPARSE_POINT,
    FILE_READ_ATTRIBUTES,
};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CleanRuleInfo {
    pub id: String,
    pub category: String,
    pub group: String,
    pub name: String,
    pub description: String,
    pub default_enabled: bool,
    pub process_names: Vec<String>,
    pub warning: Option<String>,
    pub detected: bool,
}

#[derive(Debug, Clone)]
enum CleanTarget {
    OldTempFiles(PathBuf),
    AgedDirContents {
        path: PathBuf,
        recursive: bool,
        min_age: Duration,
    },
    DirContents {
        path: PathBuf,
        recursive: bool,
        extensions: Option<Vec<&'static str>>,
    },
    GlobDirFiles {
        dir: PathBuf,
        prefix: &'static str,
        ext: &'static str,
    },
    ChromiumProfiles {
        user_data: PathBuf,
        subpaths: Vec<&'static str>,
        files: Vec<&'static str>,
    },
    FirefoxProfiles {
        profiles_root: PathBuf,
        subpaths: Vec<&'static str>,
        files: Vec<&'static str>,
    },
    RecycleBin,
    DnsFlush,
}

#[derive(Debug, Clone)]
struct CleanRule {
    id: &'static str,
    category: &'static str,
    group: &'static str,
    name: &'static str,
    description: &'static str,
    default_enabled: bool,
    process_names: Vec<&'static str>,
    warning: Option<&'static str>,
    targets: Vec<CleanTarget>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RuleAnalyzeResult {
    pub id: String,
    pub category: String,
    pub group: String,
    pub name: String,
    pub file_count: u64,
    pub total_bytes: u64,
    pub sample_files: Vec<String>,
    pub running_processes: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AnalyzeReport {
    pub rules: Vec<RuleAnalyzeResult>,
    pub total_files: u64,
    pub total_bytes: u64,
    pub running_processes: Vec<String>,
    pub closable_processes: Vec<String>,
    pub elapsed_ms: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RuleCleanResult {
    pub id: String,
    pub name: String,
    pub bytes_freed: u64,
    pub files_deleted: u64,
    pub files_skipped: u64,
    pub note: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CleanReport {
    pub results: Vec<RuleCleanResult>,
    pub bytes_freed: u64,
    pub files_deleted: u64,
    pub files_skipped: u64,
    pub elapsed_ms: u64,
}

pub fn is_safe_path(path: &Path) -> bool {
    if !path.is_absolute()
        || !matches!(path.components().next(),
        Some(Component::Prefix(p)) if matches!(p.kind(), Prefix::Disk(_)))
        || path.components().any(|c| matches!(c, Component::ParentDir))
    {
        return false;
    }
    let norm = normalize_existing(path);
    if norm.len() <= 2 {
        return false;
    }

    let forbidden_exact = [
        "/windows",
        "/program files",
        "/program files (x86)",
        "/users",
        "/programdata",
    ];
    let rel = &norm[2..];
    if forbidden_exact.contains(&rel) {
        return false;
    }
    let forbidden_subtrees = ["/windows/system32", "/windows/syswow64", "/windows/winsxs"];
    if forbidden_subtrees.iter().any(|dir| within(rel, dir)) {
        return false;
    }
    static PERSONAL: LazyLock<Vec<String>> = LazyLock::new(|| {
        [
            dirs::document_dir(),
            dirs::desktop_dir(),
            dirs::picture_dir(),
            dirs::video_dir(),
            dirs::audio_dir(),
            dirs::download_dir(),
        ]
        .into_iter()
        .flatten()
        .map(|p| normalize_existing(&p))
        .collect()
    });
    static HOME_DIR: LazyLock<Option<String>> =
        LazyLock::new(|| dirs::home_dir().map(|p| normalize_existing(&p)));
    !HOME_DIR.as_ref().is_some_and(|home| within(home, &norm))
        && !PERSONAL
            .iter()
            .any(|p| within(&norm, p) || within(p, &norm))
}

fn strip_win32_component_suffixes(raw: &str) -> String {
    let mut parts: Vec<&str> = raw.split('/').collect();
    // Preserve drive prefix / UNC prefix; trim trailing Win32 spaces/dots from path segments.
    let start_idx = if raw.starts_with("//") {
        4
    } else if raw.get(1..2) == Some(":") {
        1
    } else {
        0
    };
    for part in parts.iter_mut().skip(start_idx) {
        if !part.is_empty() && *part != "." && *part != ".." {
            *part = part.trim_end_matches([' ', '.']);
        }
    }
    parts.join("/")
}

pub(crate) fn normalize_existing(path: &Path) -> String {
    if path.is_absolute() {
        let expanded = expand_short_path_best_effort(path);
        normalize(&expanded)
    } else {
        normalize(path)
    }
}

fn normalize(path: &Path) -> String {
    let normalized = path
        .to_string_lossy()
        .replace('\\', "/")
        .trim_end_matches('/')
        .to_lowercase();
    let unprefixed = if let Some(unc) = normalized.strip_prefix("//?/unc/") {
        format!("//{unc}")
    } else {
        normalized
            .strip_prefix("//?/")
            .map(str::to_owned)
            .unwrap_or(normalized)
    };
    strip_win32_component_suffixes(&unprefixed)
        .trim_end_matches('/')
        .to_owned()
}

pub(crate) fn within(path: &str, dir: &str) -> bool {
    path == dir
        || path
            .strip_prefix(dir)
            .is_some_and(|rest| rest.starts_with('/'))
}

pub(crate) fn is_excluded(path: &Path, exclusions: &[String]) -> bool {
    if exclusions.is_empty() {
        return false;
    }
    let path = normalize_existing(path);
    exclusions
        .iter()
        .map(|s| s.trim())
        .filter(|s| !s.is_empty())
        .any(|pattern| {
            let pattern_path = Path::new(pattern);
            let pattern = if pattern_path.is_absolute() {
                normalize_existing(pattern_path)
            } else {
                normalize(pattern_path)
            };
            within(&path, &pattern)
                || glob_match(&pattern, &path)
                || if pattern.contains('/') {
                    path.match_indices('/')
                        .any(|(end, _)| glob_match(&pattern, &path[..end]))
                } else {
                    path.split('/')
                        .any(|component| glob_match(&pattern, component))
                }
        })
}

fn local_app_data() -> PathBuf {
    dirs::data_local_dir().unwrap_or_default()
}

fn roaming_app_data() -> PathBuf {
    dirs::config_dir().unwrap_or_default()
}

fn home_dir() -> PathBuf {
    dirs::home_dir().unwrap_or_default()
}

pub(crate) fn windows_dir() -> PathBuf {
    use windows_sys::Win32::System::SystemInformation::GetSystemWindowsDirectoryW;
    let mut buf = [0u16; 260];
    let n = unsafe { GetSystemWindowsDirectoryW(buf.as_mut_ptr(), buf.len() as u32) } as usize;
    if n > 0 && n < buf.len() {
        PathBuf::from(OsString::from_wide(&buf[..n]))
    } else {
        PathBuf::new()
    }
}

fn run_windows_utility(name: &str, args: &[&str]) -> bool {
    let dir = windows_dir();
    dir.is_absolute()
        && Command::new(dir.join("System32").join(name))
            .args(args)
            .creation_flags(0x08000000) // CREATE_NO_WINDOW
            .output()
            .is_ok_and(|out| out.status.success())
}

fn chromium_browser_rules(
    ids: [&'static str; 4],
    group: &'static str,
    user_data: PathBuf,
    exe: &'static str,
) -> Vec<CleanRule> {
    vec![
        CleanRule {
            id: ids[0],
            category: "Browsers",
            group,
            name: "Caché de navegación y gráficos",
            description: "Páginas, medios, gráficos y código almacenados temporalmente.",
            default_enabled: true,
            process_names: vec![exe],
            warning: None,
            targets: vec![CleanTarget::ChromiumProfiles {
                user_data: user_data.clone(),
                subpaths: vec![
                    "Cache",
                    "Code Cache",
                    "GPUCache",
                    "Media Cache",
                    "Service Worker\\CacheStorage",
                    "Service Worker\\ScriptCache",
                ],
                files: vec![],
            }]
            .into_iter()
            .chain(
                ["ShaderCache", "GrShaderCache", "GraphiteDawnCache"].map(|sub| {
                    CleanTarget::DirContents {
                        path: user_data.join(sub),
                        recursive: true,
                        extensions: None,
                    }
                }),
            )
            .collect(),
        },
        CleanRule {
            id: ids[1],
            category: "Browsers",
            group,
            name: "Historial de navegación",
            description: "Sitios visitados, historial de descargas y páginas frecuentes.",
            default_enabled: false,
            process_names: vec![exe],
            warning: Some("Se eliminará el historial local de navegación y descargas."),
            targets: vec![CleanTarget::ChromiumProfiles {
                user_data: user_data.clone(),
                subpaths: vec![],
                files: vec![
                    "History",
                    "History-journal",
                    "History-wal",
                    "History-shm",
                    "Top Sites",
                    "Top Sites-journal",
                    "Top Sites-wal",
                    "Top Sites-shm",
                    "Visited Links",
                ],
            }],
        },
        CleanRule {
            id: ids[2],
            category: "Browsers",
            group,
            name: "Cookies y datos de sesión",
            description: "Cookies de sitios web y datos temporales de sesión.",
            default_enabled: false,
            process_names: vec![exe],
            warning: Some("Puede cerrar tus sesiones en sitios web."),
            targets: vec![CleanTarget::ChromiumProfiles {
                user_data: user_data.clone(),
                subpaths: vec!["Session Storage"],
                files: vec![
                    "Network\\Cookies",
                    "Network\\Cookies-journal",
                    "Network\\Cookies-wal",
                    "Network\\Cookies-shm",
                    "Cookies",
                    "Cookies-journal",
                    "Cookies-wal",
                    "Cookies-shm",
                ],
            }],
        },
        CleanRule {
            id: ids[3],
            category: "Browsers",
            group,
            name: "Informes de fallos",
            description: "Informes de errores guardados por el navegador.",
            default_enabled: false,
            process_names: vec![exe],
            warning: Some("Elimina información que podría servir para investigar un fallo."),
            targets: vec![CleanTarget::DirContents {
                path: user_data.join(r"Crashpad\reports"),
                recursive: true,
                extensions: None,
            }],
        },
    ]
}

fn build_rules() -> Vec<CleanRule> {
    let local = local_app_data();
    let roaming = roaming_app_data();
    let home = home_dir();

    let mut rules = Vec::new();

    // Browsers
    rules.extend(chromium_browser_rules(
        [
            "chrome.cache",
            "chrome.history",
            "chrome.cookies",
            "chrome.crashes",
        ],
        "Google Chrome",
        local.join("Google\\Chrome\\User Data"),
        "chrome.exe",
    ));
    rules.extend(chromium_browser_rules(
        ["edge.cache", "edge.history", "edge.cookies", "edge.crashes"],
        "Microsoft Edge",
        local.join("Microsoft\\Edge\\User Data"),
        "msedge.exe",
    ));
    rules.extend(chromium_browser_rules(
        [
            "brave.cache",
            "brave.history",
            "brave.cookies",
            "brave.crashes",
        ],
        "Brave Browser",
        local.join("BraveSoftware\\Brave-Browser\\User Data"),
        "brave.exe",
    ));
    rules.extend(chromium_browser_rules(
        [
            "vivaldi.cache",
            "vivaldi.history",
            "vivaldi.cookies",
            "vivaldi.crashes",
        ],
        "Vivaldi",
        local.join("Vivaldi\\User Data"),
        "vivaldi.exe",
    ));
    rules.extend(chromium_browser_rules(
        [
            "opera.cache",
            "opera.history",
            "opera.cookies",
            "opera.crashes",
        ],
        "Opera",
        roaming.join("Opera Software\\Opera Stable"),
        "opera.exe",
    ));
    rules.extend(chromium_browser_rules(
        [
            "operagx.cache",
            "operagx.history",
            "operagx.cookies",
            "operagx.crashes",
        ],
        "Opera GX",
        roaming.join("Opera Software\\Opera GX Stable"),
        "opera.exe",
    ));

    // Firefox
    let ff_profiles = roaming.join("Mozilla\\Firefox\\Profiles");
    let ff_local_profiles = local.join("Mozilla\\Firefox\\Profiles");
    rules.push(CleanRule {
        id: "firefox.cache",
        category: "Browsers",
        group: "Mozilla Firefox",
        name: "Caché de navegación",
        description: "Páginas, miniaturas y gráficos guardados en caché.",
        default_enabled: true,
        process_names: vec!["firefox.exe"],
        warning: None,
        targets: vec![CleanTarget::FirefoxProfiles {
            profiles_root: ff_local_profiles,
            subpaths: vec!["cache2", "startupCache", "thumbnails", "shader-cache"],
            files: vec![],
        }],
    });
    rules.push(CleanRule {
        id: "firefox.crashes",
        category: "Browsers",
        group: "Mozilla Firefox",
        name: "Informes de fallos",
        description: "Informes y volcados de fallos del navegador.",
        default_enabled: false,
        process_names: vec!["firefox.exe"],
        warning: Some("Elimina información que podría servir para investigar un fallo."),
        targets: vec![CleanTarget::FirefoxProfiles {
            profiles_root: ff_profiles.clone(),
            subpaths: vec!["crashes", "minidumps"],
            files: vec![],
        }],
    });
    rules.push(CleanRule {
        id: "firefox.history",
        category: "Browsers",
        group: "Mozilla Firefox",
        name: "Formularios y sesiones",
        description: "Copias de sesiones anteriores y datos de formularios.",
        default_enabled: false,
        process_names: vec!["firefox.exe"],
        warning: Some(
            "Elimina las copias de recuperación de sesión y el historial de formularios.",
        ),
        targets: vec![CleanTarget::FirefoxProfiles {
            profiles_root: ff_profiles.clone(),
            subpaths: vec!["sessionstore-backups"],
            files: vec![
                "formhistory.sqlite",
                "formhistory.sqlite-wal",
                "formhistory.sqlite-shm",
            ],
        }],
    });
    rules.push(CleanRule {
        id: "firefox.cookies",
        category: "Browsers",
        group: "Mozilla Firefox",
        name: "Cookies",
        description: "Cookies guardadas por los sitios web.",
        default_enabled: false,
        process_names: vec!["firefox.exe"],
        warning: Some("Puede cerrar tus sesiones en sitios web de Firefox."),
        targets: vec![CleanTarget::FirefoxProfiles {
            profiles_root: ff_profiles,
            subpaths: vec![],
            files: vec!["cookies.sqlite", "cookies.sqlite-wal", "cookies.sqlite-shm"],
        }],
    });

    // Windows System
    rules.push(CleanRule {
        id: "win.user_temp",
        category: "Windows System",
        group: "Temporary Files",
        name: "Temporales del usuario",
        description: "Archivos de %LOCALAPPDATA%\\Temp sin cambios durante al menos siete días.",
        default_enabled: true,
        process_names: vec![],
        warning: None,
        targets: vec![CleanTarget::OldTempFiles(local.join("Temp"))],
    });
    rules.push(CleanRule {
        id: "win.user_temp_recent",
        category: "Windows System",
        group: "Temporary Files",
        name: "Temporales recientes sin bloqueo (> 1 h)",
        description:
            "Archivos en %TEMP% sin uso durante al menos 1 hora (omite archivos bloqueados).",
        default_enabled: false,
        process_names: vec![],
        warning: None,
        targets: vec![CleanTarget::AgedDirContents {
            path: local.join("Temp"),
            recursive: true,
            min_age: Duration::from_secs(60 * 60),
        }],
    });
    rules.push(CleanRule {
        id: "win.shader_cache",
        category: "Windows System",
        group: "Graphics & Shaders",
        name: "Caché de shaders DirectX y GPU",
        description: "Shaders compilados de DirectX, NVIDIA, AMD e Intel (se regeneran al abrir apps o juegos).",
        default_enabled: true,
        process_names: vec![],
        warning: None,
        targets: vec![
            CleanTarget::DirContents {
                path: local.join("D3DSCache"),
                recursive: true,
                extensions: None,
            },
            CleanTarget::DirContents {
                path: local.join("NVIDIA\\DXCache"),
                recursive: true,
                extensions: None,
            },
            CleanTarget::DirContents {
                path: local.join("NVIDIA\\GLCache"),
                recursive: true,
                extensions: None,
            },
            CleanTarget::DirContents {
                path: local.join("AMD\\DxCache"),
                recursive: true,
                extensions: None,
            },
            CleanTarget::DirContents {
                path: local.join("AMD\\GLCache"),
                recursive: true,
                extensions: None,
            },
            CleanTarget::DirContents {
                path: local.join("Intel\\ShaderCache"),
                recursive: true,
                extensions: None,
            },
        ],
    });
    rules.push(CleanRule {
        id: "win.sys_temp",
        category: "Windows System",
        group: "Temporary Files",
        name: "Temporales de Windows",
        description: "Archivos temporales de Windows sin cambios durante al menos siete días.",
        default_enabled: true,
        process_names: vec![],
        warning: None,
        targets: vec![CleanTarget::OldTempFiles(windows_dir().join("Temp"))],
    });
    rules.push(CleanRule {
        id: "win.recycle_bin",
        category: "Windows System",
        group: "System Storage",
        name: "Papelera de reciclaje",
        description: "Elementos eliminados que aún se pueden recuperar desde la papelera.",
        default_enabled: false,
        process_names: vec![],
        warning: Some("Vaciar la papelera elimina sus elementos definitivamente."),
        targets: vec![CleanTarget::RecycleBin],
    });
    rules.push(CleanRule {
        id: "win.thumbnails",
        category: "Windows System",
        group: "Explorer",
        name: "Caché de miniaturas",
        description: "Bases de datos de miniaturas del Explorador de archivos.",
        default_enabled: true,
        process_names: vec![],
        warning: None,
        targets: vec![CleanTarget::GlobDirFiles {
            dir: local.join("Microsoft\\Windows\\Explorer"),
            prefix: "thumbcache_",
            ext: ".db",
        }],
    });
    rules.push(CleanRule {
        id: "win.wer",
        category: "Windows System",
        group: "Diagnostics & Logs",
        name: "Informes de errores de Windows",
        description: "Volcados de memoria e informes de errores pendientes.",
        default_enabled: false,
        process_names: vec![],
        warning: Some("Elimina información que podría servir para investigar un fallo."),
        targets: vec![
            CleanTarget::DirContents {
                path: local.join("CrashDumps"),
                recursive: true,
                extensions: None,
            },
            CleanTarget::DirContents {
                path: local.join("Microsoft\\Windows\\WER\\ReportQueue"),
                recursive: true,
                extensions: None,
            },
            CleanTarget::DirContents {
                path: PathBuf::from(r"C:\ProgramData\Microsoft\Windows\WER\ReportQueue"),
                recursive: true,
                extensions: None,
            },
        ],
    });
    rules.push(CleanRule {
        id: "win.update_cache",
        category: "Windows System",
        group: "Windows Update",
        name: "Descargas de Windows Update",
        description: "Paquetes de instalación descargados por Windows Update.",
        default_enabled: false,
        process_names: vec![
            "TiWorker.exe",
            "MoUsoCoreWorker.exe",
            "TrustedInstaller.exe",
        ],
        warning: Some("Windows puede requerir permisos de administrador."),
        targets: vec![CleanTarget::DirContents {
            path: windows_dir().join(r"SoftwareDistribution\Download"),
            recursive: true,
            extensions: None,
        }],
    });
    rules.push(CleanRule {
        id: "win.recent",
        category: "Windows System",
        group: "Explorer",
        name: "Accesos a documentos recientes",
        description: "Accesos directos recientes del Explorador (.lnk).",
        default_enabled: false,
        process_names: vec![],
        warning: None,
        targets: vec![CleanTarget::DirContents {
            path: roaming.join("Microsoft\\Windows\\Recent"),
            recursive: false,
            extensions: Some(vec!["lnk"]),
        }],
    });
    rules.push(CleanRule {
        id: "win.dns_cache",
        category: "Windows System",
        group: "Network",
        name: "Caché DNS",
        description: "Vacía la caché de nombres de red de Windows. No libera espacio en disco.",
        default_enabled: false,
        process_names: vec![],
        warning: None,
        targets: vec![CleanTarget::DnsFlush],
    });

    // Apps & Developer Caches
    rules.push(CleanRule {
        id: "app.discord",
        category: "Applications & Dev",
        group: "Communication",
        name: "Caché de Discord",
        description: "Imágenes, código y gráficos en caché de Discord.",
        default_enabled: true,
        process_names: vec!["Discord.exe"],
        warning: None,
        targets: vec![
            CleanTarget::DirContents {
                path: roaming.join("discord\\Cache"),
                recursive: true,
                extensions: None,
            },
            CleanTarget::DirContents {
                path: roaming.join("discord\\Code Cache"),
                recursive: true,
                extensions: None,
            },
            CleanTarget::DirContents {
                path: roaming.join("discord\\GPUCache"),
                recursive: true,
                extensions: None,
            },
        ],
    });
    rules.push(CleanRule {
        id: "app.spotify",
        category: "Applications & Dev",
        group: "Media",
        name: "Caché de Spotify",
        description: "Audio y carátulas guardados en caché por Spotify.",
        default_enabled: false,
        process_names: vec!["Spotify.exe"],
        warning: Some(
            "Es posible que debas volver a descargar música para escucharla sin conexión.",
        ),
        targets: vec![
            CleanTarget::DirContents {
                path: local.join("Spotify\\Storage"),
                recursive: true,
                extensions: None,
            },
            CleanTarget::DirContents {
                path: local.join("Spotify\\Browser\\Cache"),
                recursive: true,
                extensions: None,
            },
        ],
    });
    rules.push(CleanRule {
        id: "app.steam",
        category: "Applications & Dev",
        group: "Gaming",
        name: "Caché web de Steam",
        description: "Archivos temporales del navegador integrado de Steam.",
        default_enabled: true,
        process_names: vec!["steam.exe"],
        warning: None,
        targets: vec![
            CleanTarget::DirContents {
                path: local.join("Steam\\htmlcache"),
                recursive: true,
                extensions: None,
            },
            CleanTarget::DirContents {
                path: PathBuf::from(r"C:\Program Files (x86)\Steam\appcache\httpcache"),
                recursive: true,
                extensions: None,
            },
        ],
    });
    rules.push(CleanRule {
        id: "dev.vscode",
        category: "Applications & Dev",
        group: "Developer Tools",
        name: "Caché de Visual Studio Code",
        description: "Cachés de código y gráficos de Visual Studio Code.",
        default_enabled: true,
        process_names: vec!["Code.exe"],
        warning: None,
        targets: vec![
            CleanTarget::DirContents {
                path: roaming.join("Code\\Cache"),
                recursive: true,
                extensions: None,
            },
            CleanTarget::DirContents {
                path: roaming.join("Code\\CachedData"),
                recursive: true,
                extensions: None,
            },
            CleanTarget::DirContents {
                path: roaming.join("Code\\GPUCache"),
                recursive: true,
                extensions: None,
            },
        ],
    });
    rules.push(CleanRule {
        id: "dev.npm",
        category: "Applications & Dev",
        group: "Developer Tools",
        name: "Caché de npm",
        description: "Paquetes y archivos guardados en la caché local de npm.",
        default_enabled: false,
        process_names: vec!["npm.exe"],
        warning: Some("npm volverá a descargar los paquetes que necesite."),
        targets: vec![
            CleanTarget::DirContents {
                path: local.join("npm-cache"),
                recursive: true,
                extensions: None,
            },
            CleanTarget::DirContents {
                path: roaming.join("npm-cache"),
                recursive: true,
                extensions: None,
            },
        ],
    });
    rules.push(CleanRule {
        id: "dev.pnpm_yarn",
        category: "Applications & Dev",
        group: "Developer Tools",
        name: "Caché de pnpm y Yarn",
        description: "Almacén local de paquetes descargados por pnpm y Yarn.",
        default_enabled: false,
        process_names: vec!["pnpm.exe", "yarn.exe"],
        warning: Some("pnpm y Yarn volverán a descargar paquetes cuando sea necesario."),
        targets: vec![
            CleanTarget::DirContents {
                path: local.join("pnpm\\store"),
                recursive: true,
                extensions: None,
            },
            CleanTarget::DirContents {
                path: local.join("Yarn\\Cache"),
                recursive: true,
                extensions: None,
            },
        ],
    });
    rules.push(CleanRule {
        id: "dev.pip",
        category: "Applications & Dev",
        group: "Developer Tools",
        name: "Caché de pip",
        description: "Descargas y paquetes de Python almacenados por pip.",
        default_enabled: false,
        process_names: vec!["pip.exe", "pip3.exe"],
        warning: None,
        targets: vec![CleanTarget::DirContents {
            path: local.join("pip\\Cache"),
            recursive: true,
            extensions: None,
        }],
    });
    rules.push(CleanRule {
        id: "dev.uv",
        category: "Applications & Dev",
        group: "Developer Tools",
        name: "Caché de uv (Python)",
        description: "Paquetes y ruedas de Python almacenados en caché por uv.",
        default_enabled: false,
        process_names: vec!["uv.exe", "uvx.exe"],
        warning: Some("Se omite automáticamente mientras uv o uvx estén en ejecución."),
        targets: vec![CleanTarget::DirContents {
            path: local.join("uv\\cache"),
            recursive: true,
            extensions: None,
        }],
    });
    rules.push(CleanRule {
        id: "dev.electron",
        category: "Applications & Dev",
        group: "Developer Tools",
        name: "Caché de Electron",
        description: "Binarios descargados en caché local por Electron.",
        default_enabled: false,
        process_names: vec![],
        warning: None,
        targets: vec![CleanTarget::DirContents {
            path: local.join("electron\\Cache"),
            recursive: true,
            extensions: None,
        }],
    });
    rules.push(CleanRule {
        id: "dev.nuget",
        category: "Applications & Dev",
        group: "Developer Tools",
        name: "Caché de NuGet (.NET)",
        description: "Paquetes y caché HTTP v3 de NuGet (regenerables con dotnet restore).",
        default_enabled: false,
        process_names: vec!["dotnet.exe", "MSBuild.exe"],
        warning: Some("Los proyectos .NET restaurarán paquetes al compilar de nuevo."),
        targets: vec![
            CleanTarget::DirContents {
                path: local.join("NuGet\\v3-cache"),
                recursive: true,
                extensions: None,
            },
            CleanTarget::DirContents {
                path: home.join(".nuget\\packages"),
                recursive: true,
                extensions: None,
            },
        ],
    });
    rules.push(CleanRule {
        id: "dev.gradle",
        category: "Applications & Dev",
        group: "Developer Tools",
        name: "Caché de Gradle",
        description: "Dependencias y artefactos cacheados de Gradle.",
        default_enabled: false,
        process_names: vec!["gradle.exe", "java.exe", "javaw.exe"],
        warning: Some("Gradle volverá a descargar dependencias en la próxima compilación."),
        targets: vec![CleanTarget::DirContents {
            path: home.join(".gradle\\caches"),
            recursive: true,
            extensions: None,
        }],
    });
    rules.push(CleanRule {
        id: "dev.cargo",
        category: "Applications & Dev",
        group: "Developer Tools",
        name: "Caché de Cargo (Rust)",
        description: "Crates (.crate) y fuentes desempaquetadas del registro de Cargo.",
        default_enabled: false,
        process_names: vec!["cargo.exe", "rustc.exe"],
        warning: Some("Cargo volverá a descargar los paquetes que necesite."),
        targets: vec![
            CleanTarget::DirContents {
                path: home.join(".cargo\\registry\\cache"),
                recursive: true,
                extensions: None,
            },
            CleanTarget::DirContents {
                path: home.join(".cargo\\registry\\src"),
                recursive: true,
                extensions: None,
            },
        ],
    });

    rules
}

fn rule_detected(rule: &CleanRule) -> bool {
    rule.targets.iter().any(|t| match t {
        CleanTarget::OldTempFiles(path) => path.is_dir(),
        CleanTarget::AgedDirContents { path, .. } => path.is_dir(),
        CleanTarget::DirContents { path, .. } => path.exists(),
        CleanTarget::GlobDirFiles { dir, .. } => dir.exists(),
        CleanTarget::ChromiumProfiles { user_data, .. } => user_data.exists(),
        CleanTarget::FirefoxProfiles { profiles_root, .. } => profiles_root.exists(),
        CleanTarget::RecycleBin | CleanTarget::DnsFlush => true,
    })
}

pub fn list_rules() -> Vec<CleanRuleInfo> {
    build_rules()
        .into_iter()
        .map(|r| {
            let detected = rule_detected(&r);
            CleanRuleInfo {
                id: r.id.to_string(),
                category: r.category.to_string(),
                group: r.group.to_string(),
                name: r.name.to_string(),
                description: r.description.to_string(),
                default_enabled: r.default_enabled,
                process_names: r.process_names.iter().map(|s| s.to_string()).collect(),
                warning: r.warning.map(|s| s.to_string()),
                detected,
            }
        })
        .collect()
}

pub fn default_rule_ids() -> Vec<String> {
    build_rules()
        .into_iter()
        .filter(|r| r.default_enabled)
        .map(|r| r.id.to_string())
        .collect()
}

pub(crate) fn is_plain(meta: &Metadata) -> bool {
    meta.file_attributes() & FILE_ATTRIBUTE_REPARSE_POINT == 0
}

pub(crate) fn plain_path(path: &Path) -> bool {
    path.ancestors()
        .all(|ancestor| fs::symlink_metadata(ancestor).is_ok_and(|meta| is_plain(&meta)))
}

pub(crate) fn remove_empty_subdirs(
    root: &Path,
    remove_root: bool,
    exclusions: &[String],
    skip_git: bool,
) {
    if !is_safe_path(root) || !plain_path(root) || !root.is_dir() || is_excluded(root, exclusions) {
        return;
    }
    let mut dirs: Vec<PathBuf> = WalkDir::new(root)
        .min_depth(1)
        .follow_root_links(false)
        .follow_links(false)
        .into_iter()
        .filter_entry(|e| {
            if skip_git && e.file_name().to_string_lossy().eq_ignore_ascii_case(".git") {
                return false;
            }
            if is_excluded(e.path(), exclusions) {
                return false;
            }
            !e.file_type().is_dir() || e.metadata().is_ok_and(|m| is_plain(&m))
        })
        .flatten()
        .filter(|e| e.file_type().is_dir())
        .map(|e| e.into_path())
        .collect();
    dirs.sort_by_key(|a| std::cmp::Reverse(a.as_os_str().len()));
    for dir in dirs {
        if !is_excluded(&dir, exclusions)
            && plain_path(&dir)
            && fs::symlink_metadata(&dir).is_ok_and(|m| m.is_dir() && is_plain(&m))
        {
            let _ = fs::remove_dir(&dir);
        }
    }
    if remove_root
        && !is_excluded(root, exclusions)
        && plain_path(root)
        && fs::symlink_metadata(root).is_ok_and(|m| m.is_dir() && is_plain(&m))
    {
        let _ = fs::remove_dir(root);
    }
}

fn expand_profile_dirs(root: &Path, is_firefox: bool) -> Vec<PathBuf> {
    if !is_safe_path(root) || !plain_path(root) {
        return Vec::new();
    }
    let mut profiles = Vec::new();
    if !is_firefox && (root.join("Cache").is_dir() || root.join("Network").is_dir()) {
        profiles.push(root.to_owned());
    }
    if let Ok(entries) = fs::read_dir(root) {
        for entry in entries.flatten() {
            let name = entry.file_name();
            let name = name.to_string_lossy();
            if (is_firefox
                || name == "Default"
                || name.starts_with("Profile ")
                || name == "Guest Profile")
                && entry.metadata().is_ok_and(|m| m.is_dir() && is_plain(&m))
            {
                profiles.push(entry.path());
            }
        }
    }
    profiles
}

const MIN_TEMP_AGE: Duration = Duration::from_secs(7 * 24 * 60 * 60);

pub(crate) fn old_enough(meta: &Metadata, min_age: Option<Duration>) -> bool {
    min_age.is_none_or(|min| {
        meta.modified()
            .ok()
            .and_then(|time| time.elapsed().ok())
            .is_some_and(|age| age >= min)
    })
}

fn visit_target_files(
    target: &CleanTarget,
    exclusions: &[String],
    visit: &mut impl FnMut(&Path, u64, Option<Duration>),
) {
    match target {
        CleanTarget::DirContents { path, .. }
        | CleanTarget::OldTempFiles(path)
        | CleanTarget::AgedDirContents { path, .. } => {
            if !is_safe_path(path) || !plain_path(path) || !path.is_dir() {
                return;
            }
            let (depth, extensions, min_age) = match target {
                CleanTarget::DirContents {
                    recursive,
                    extensions,
                    ..
                } => (
                    if *recursive { usize::MAX } else { 1 },
                    extensions.as_deref(),
                    None,
                ),
                CleanTarget::AgedDirContents {
                    recursive, min_age, ..
                } => (
                    if *recursive { usize::MAX } else { 1 },
                    None,
                    Some(*min_age),
                ),
                _ => (usize::MAX, None, Some(MIN_TEMP_AGE)),
            };
            let entries = WalkDir::new(path)
                .max_depth(depth)
                .follow_root_links(false)
                .follow_links(false)
                .into_iter()
                .filter_entry(|e| {
                    !is_excluded(e.path(), exclusions)
                        && (!e.file_type().is_dir() || e.metadata().is_ok_and(|m| is_plain(&m)))
                });
            for entry in entries.flatten().filter(|e| e.file_type().is_file()) {
                let path = entry.path();
                if extensions.is_some_and(|exts| {
                    !path
                        .extension()
                        .and_then(|e| e.to_str())
                        .is_some_and(|ext| exts.iter().any(|x| x.eq_ignore_ascii_case(ext)))
                }) {
                    continue;
                }
                if let Ok(meta) = entry.metadata() {
                    if is_plain(&meta) && old_enough(&meta, min_age) {
                        visit(path, meta.len(), min_age);
                    }
                }
            }
        }
        CleanTarget::GlobDirFiles { dir, prefix, ext } => {
            if !is_safe_path(dir) || !plain_path(dir) {
                return;
            }
            if let Ok(entries) = fs::read_dir(dir) {
                for entry in entries.flatten() {
                    let name = entry.file_name().to_string_lossy().to_lowercase();
                    if !name.starts_with(prefix) || !name.ends_with(ext) {
                        continue;
                    }
                    let path = entry.path();
                    if let Ok(meta) = entry.metadata() {
                        if meta.is_file() && is_plain(&meta) && !is_excluded(&path, exclusions) {
                            visit(&path, meta.len(), None);
                        }
                    }
                }
            }
        }
        CleanTarget::ChromiumProfiles {
            user_data: root,
            subpaths,
            files,
        }
        | CleanTarget::FirefoxProfiles {
            profiles_root: root,
            subpaths,
            files,
        } => {
            for profile in
                expand_profile_dirs(root, matches!(target, CleanTarget::FirefoxProfiles { .. }))
            {
                for sub in subpaths {
                    visit_target_files(
                        &CleanTarget::DirContents {
                            path: profile.join(sub),
                            recursive: true,
                            extensions: None,
                        },
                        exclusions,
                        visit,
                    );
                }
                for relative in files {
                    let path = profile.join(relative);
                    if !is_safe_path(&path) || is_excluded(&path, exclusions) || !plain_path(&path)
                    {
                        continue;
                    }
                    if let Ok(meta) = fs::symlink_metadata(&path) {
                        if meta.is_file() && is_plain(&meta) {
                            visit(&path, meta.len(), None);
                        }
                    }
                }
            }
        }
        CleanTarget::RecycleBin | CleanTarget::DnsFlush => {}
    }
}

// Verify the resolved name and delete through the same exclusively opened handle.
// A moved directory or a replaced junction cannot redirect the later deletion.
fn try_expand_short_path(path: &Path) -> Option<PathBuf> {
    use std::os::windows::ffi::OsStrExt;
    let wide: Vec<u16> = path.as_os_str().encode_wide().chain(Some(0)).collect();
    let mut buf = vec![0u16; 512];
    let mut len =
        unsafe { GetLongPathNameW(wide.as_ptr(), buf.as_mut_ptr(), buf.len() as u32) } as usize;
    if len >= buf.len() {
        buf.resize(len + 1, 0);
        len =
            unsafe { GetLongPathNameW(wide.as_ptr(), buf.as_mut_ptr(), buf.len() as u32) } as usize;
    }
    (len > 0 && len < buf.len()).then(|| PathBuf::from(OsString::from_wide(&buf[..len])))
}

fn expand_short_path(path: &Path) -> PathBuf {
    try_expand_short_path(path).unwrap_or_else(|| path.to_path_buf())
}

fn expand_short_path_best_effort(path: &Path) -> PathBuf {
    if let Some(long) = try_expand_short_path(path) {
        return long;
    }
    if !path.to_string_lossy().contains('~') {
        return path.to_path_buf();
    }
    let mut suffix = Vec::new();
    let mut cur = path;
    while let Some(parent) = cur.parent() {
        if let Some(name) = cur.file_name() {
            suffix.push(name.to_os_string());
        }
        if let Some(mut resolved) = try_expand_short_path(parent) {
            for seg in suffix.into_iter().rev() {
                resolved.push(seg);
            }
            return resolved;
        }
        cur = parent;
    }
    path.to_path_buf()
}

fn resolved_matches_expected(resolved: &Path, expected_path: &Path) -> bool {
    let expanded = expand_short_path(expected_path);
    let mut actual = resolved.components();
    let mut expected = expanded.components();
    let (Some(Component::Prefix(a)), Some(Component::Prefix(e))) = (actual.next(), expected.next())
    else {
        return false;
    };
    let same_disk = match (a.kind(), e.kind()) {
        (Prefix::VerbatimDisk(x), Prefix::Disk(y))
        | (Prefix::VerbatimDisk(x), Prefix::VerbatimDisk(y))
        | (Prefix::Disk(x), Prefix::Disk(y)) => x.eq_ignore_ascii_case(&y),
        _ => false,
    };
    if !same_disk {
        return false;
    }
    loop {
        match (actual.next(), expected.next()) {
            (None, None) => return true,
            (Some(Component::RootDir), Some(Component::RootDir)) => {}
            (Some(Component::Normal(a_seg)), Some(Component::Normal(e_seg))) => {
                if a_seg.to_string_lossy().to_lowercase() != e_seg.to_string_lossy().to_lowercase()
                {
                    return false;
                }
            }
            _ => return false,
        }
    }
}

pub(crate) fn remove_candidate(path: &Path, min_age: Option<Duration>) -> Option<u64> {
    if !is_safe_path(path) {
        return None;
    }
    delete_file_by_handle(path, min_age)
}

pub(crate) fn delete_file_by_handle(path: &Path, min_age: Option<Duration>) -> Option<u64> {
    use windows_sys::Win32::Storage::FileSystem::{
        GetFileInformationByHandle, BY_HANDLE_FILE_INFORMATION,
    };
    let file = OpenOptions::new()
        .access_mode(DELETE | FILE_READ_ATTRIBUTES)
        .share_mode(0)
        .custom_flags(FILE_FLAG_OPEN_REPARSE_POINT)
        .open(path)
        .ok()?;
    let meta = file.metadata().ok()?;
    if !meta.is_file() || !is_plain(&meta) || !old_enough(&meta, min_age) {
        return None;
    }

    let handle = file.as_raw_handle();
    let mut full_name = vec![0u16; 512];
    let mut length = unsafe {
        GetFinalPathNameByHandleW(handle, full_name.as_mut_ptr(), full_name.len() as u32, 0)
    };
    if length as usize >= full_name.len() {
        full_name.resize(length as usize, 0);
        length = unsafe {
            GetFinalPathNameByHandleW(handle, full_name.as_mut_ptr(), full_name.len() as u32, 0)
        };
    }
    if length == 0 || length as usize >= full_name.len() {
        return None;
    }
    let resolved = PathBuf::from(OsString::from_wide(&full_name[..length as usize]));
    if !resolved_matches_expected(&resolved, path) {
        return None;
    }

    let mut info = BY_HANDLE_FILE_INFORMATION::default();
    if unsafe { GetFileInformationByHandle(handle, &mut info) } == 0 || info.nNumberOfLinks != 1 {
        return None;
    }
    let disposition = FILE_DISPOSITION_INFO { DeleteFile: true };
    let ok = unsafe {
        SetFileInformationByHandle(
            handle,
            FileDispositionInfo,
            (&raw const disposition).cast(),
            size_of_val(&disposition) as u32,
        )
    };
    (ok != 0).then_some(meta.len())
}

fn recycle_bin_stats() -> Option<(u64, u64)> {
    use windows_sys::Win32::UI::Shell::{SHQueryRecycleBinW, SHQUERYRBINFO};
    let mut info = SHQUERYRBINFO {
        cbSize: size_of::<SHQUERYRBINFO>() as u32,
        ..Default::default()
    };
    let status = unsafe { SHQueryRecycleBinW(std::ptr::null(), &mut info) };
    (status == 0).then_some((info.i64NumItems.max(0) as u64, info.i64Size.max(0) as u64))
}

#[derive(Default)]
struct RecycleResult {
    count: u64,
    bytes: u64,
    skipped: u64,
    note: Option<String>,
}

fn process_recycle_bin(exclusions: &[String], clean: bool) -> RecycleResult {
    use windows_sys::Win32::UI::Shell::{
        SHEmptyRecycleBinW, SHERB_NOCONFIRMATION, SHERB_NOPROGRESSUI, SHERB_NOSOUND,
    };
    let mut result = RecycleResult::default();
    if exclusions.is_empty() {
        let Some((count, bytes)) = recycle_bin_stats() else {
            result.note = Some("Windows no pudo consultar la papelera.".into());
            return result;
        };
        if !clean || count == 0 {
            return RecycleResult {
                count,
                bytes,
                ..result
            };
        }
        let status = unsafe {
            SHEmptyRecycleBinW(
                std::ptr::null_mut(),
                std::ptr::null(),
                SHERB_NOCONFIRMATION | SHERB_NOPROGRESSUI | SHERB_NOSOUND,
            )
        };
        let remaining = recycle_bin_stats().unwrap_or((count, bytes));
        result.count = count.saturating_sub(remaining.0);
        result.bytes = bytes.saturating_sub(remaining.1);
        result.skipped = remaining.0.min(count);
        if status != 0 || result.skipped != 0 {
            result.note =
                Some("Windows no pudo confirmar el vaciado completo de la papelera.".into());
        }
        return result;
    }

    let Ok(items) = trash::os_limited::list() else {
        result.note = Some("Windows no pudo consultar los elementos de la papelera.".into());
        return result;
    };
    for item in items {
        if is_excluded(&item.original_path(), exclusions) {
            continue;
        }
        let size = trash::os_limited::metadata(&item)
            .ok()
            .and_then(|meta| meta.size.size());
        // A recycled directory can contain an excluded descendant.
        if let Some(size) = size {
            if !clean || trash::os_limited::purge_all([&item]).is_ok() {
                result.count += 1;
                result.bytes += size;
                continue;
            }
        }
        result.skipped += 1;
    }
    if result.skipped > 0 {
        result.note = Some(
            "Se conservaron carpetas o elementos no verificables para respetar tus exclusiones."
                .into(),
        );
    }
    result
}

pub(crate) fn running_process_names() -> HashSet<String> {
    let mut sys = System::new();
    sys.refresh_processes(sysinfo::ProcessesToUpdate::All, true);
    sys.processes()
        .values()
        .map(|p| p.name().to_string_lossy().to_lowercase())
        .collect()
}

pub fn analyze_rules(rule_ids: Option<Vec<String>>, exclusions: &[String]) -> AnalyzeReport {
    let start = Instant::now();
    let all_rules = build_rules();
    let selected: Vec<CleanRule> = match rule_ids {
        Some(ids) => {
            let set: HashSet<String> = ids.into_iter().collect();
            all_rules
                .into_iter()
                .filter(|r| set.contains(r.id))
                .collect()
        }
        _ => all_rules
            .into_iter()
            .filter(|r| r.default_enabled)
            .collect(),
    };

    let active_procs = running_process_names();

    let results: Vec<RuleAnalyzeResult> = selected
        .par_iter()
        .map(|rule| {
            let mut file_count = 0u64;
            let mut total_bytes = 0u64;
            let mut sample_files = Vec::new();

            let rule_running: Vec<String> = rule
                .process_names
                .iter()
                .filter(|p| active_procs.contains(&p.to_lowercase()))
                .map(|p| p.to_string())
                .collect();

            for target in rule.targets.iter().filter(|_| rule_running.is_empty()) {
                match target {
                    CleanTarget::RecycleBin => {
                        let bin = process_recycle_bin(exclusions, false);
                        file_count += bin.count;
                        total_bytes += bin.bytes;
                        if bin.count > 0 {
                            sample_files.push(format!("Papelera ({} elementos)", bin.count));
                        }
                        if let Some(note) = bin.note {
                            sample_files.push(note);
                        }
                    }
                    CleanTarget::DnsFlush => {
                        if sample_files.len() < 10 {
                            sample_files.push("Caché DNS de Windows".to_string());
                        }
                    }
                    _ => {
                        visit_target_files(target, exclusions, &mut |path, size, _| {
                            file_count += 1;
                            total_bytes += size;
                            if sample_files.len() < 10 {
                                sample_files.push(path.to_string_lossy().to_string());
                            }
                        });
                    }
                }
            }

            RuleAnalyzeResult {
                id: rule.id.to_string(),
                category: rule.category.to_string(),
                group: rule.group.to_string(),
                name: rule.name.to_string(),
                file_count,
                total_bytes,
                sample_files,
                running_processes: rule_running,
            }
        })
        .collect();

    let mut all_running = HashSet::new();
    let mut total_files = 0u64;
    let mut total_bytes = 0u64;
    for r in &results {
        total_files += r.file_count;
        total_bytes += r.total_bytes;
        for p in &r.running_processes {
            all_running.insert(p.clone());
        }
    }

    let mut running_processes: Vec<_> = all_running.into_iter().collect();
    running_processes.sort();
    let closable_processes = running_processes
        .iter()
        .filter(|name| {
            selected.iter().any(|rule| {
                rule.category != "Windows System"
                    && rule
                        .process_names
                        .iter()
                        .any(|exe| exe.eq_ignore_ascii_case(name))
            })
        })
        .cloned()
        .collect();
    AnalyzeReport {
        rules: results,
        total_files,
        total_bytes,
        running_processes,
        closable_processes,
        elapsed_ms: start.elapsed().as_millis() as u64,
    }
}

pub fn clean_rules(rule_ids: Vec<String>, exclusions: &[String]) -> CleanReport {
    let start = Instant::now();
    let all_rules = build_rules();
    let set: HashSet<String> = rule_ids.into_iter().collect();
    let active_procs = running_process_names();
    let selected: Vec<CleanRule> = all_rules
        .into_iter()
        .filter(|r| set.contains(r.id))
        .collect();

    let results: Vec<RuleCleanResult> = selected
        .par_iter()
        .map(|rule| {
            let mut bytes_freed = 0u64;
            let mut files_deleted = 0u64;
            let mut files_skipped = 0u64;
            let mut note: Option<String> = None;
            let active: Vec<_> = rule
                .process_names
                .iter()
                .copied()
                .filter(|name| active_procs.contains(&name.to_lowercase()))
                .collect();
            if !active.is_empty() {
                note = Some(format!("Aplicación abierta: {}", active.join(", ")));
            }

            for target in &rule.targets {
                match target {
                    CleanTarget::RecycleBin => {
                        let bin = process_recycle_bin(exclusions, true);
                        files_deleted += bin.count;
                        bytes_freed += bin.bytes;
                        files_skipped += bin.skipped;
                        note = bin.note;
                    }
                    CleanTarget::DnsFlush => {
                        if active.is_empty() {
                            let ok = run_windows_utility("ipconfig.exe", &["/flushdns"]);
                            note = Some(if ok {
                                "Se vació la caché DNS.".to_string()
                            } else {
                                "Windows no pudo vaciar la caché DNS.".to_string()
                            });
                        }
                    }
                    _ => {
                        if !active.is_empty() {
                            continue;
                        }
                        visit_target_files(target, exclusions, &mut |path, _, min_age| {
                            if let Some(size) = remove_candidate(path, min_age) {
                                bytes_freed += size;
                                files_deleted += 1;
                            } else {
                                files_skipped += 1;
                            }
                        });
                        match target {
                            CleanTarget::DirContents {
                                path,
                                recursive: true,
                                ..
                            }
                            | CleanTarget::OldTempFiles(path)
                            | CleanTarget::AgedDirContents {
                                path,
                                recursive: true,
                                ..
                            } => {
                                remove_empty_subdirs(path, false, exclusions, false);
                            }
                            _ => {}
                        }
                    }
                }
            }

            RuleCleanResult {
                id: rule.id.to_string(),
                name: rule.name.to_string(),
                bytes_freed,
                files_deleted,
                files_skipped,
                note,
            }
        })
        .collect();

    let bytes_freed = results.iter().map(|r| r.bytes_freed).sum();
    let files_deleted = results.iter().map(|r| r.files_deleted).sum();
    let files_skipped = results.iter().map(|r| r.files_skipped).sum();

    CleanReport {
        results,
        bytes_freed,
        files_deleted,
        files_skipped,
        elapsed_ms: start.elapsed().as_millis() as u64,
    }
}

pub fn close_processes(names: &[String]) -> Vec<String> {
    let mut closed = Vec::new();
    let applications: HashSet<_> = build_rules()
        .into_iter()
        .filter(|rule| rule.category != "Windows System")
        .flat_map(|rule| rule.process_names)
        .collect();
    for exe in names {
        let trimmed = exe.trim();
        if !applications
            .iter()
            .any(|name| trimmed.eq_ignore_ascii_case(name))
        {
            continue;
        }
        let ok = run_windows_utility("taskkill.exe", &["/IM", trimmed]);
        if ok {
            closed.push(trimmed.to_string());
        }
    }
    closed
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::{SystemTime, UNIX_EPOCH};

    fn make_temp_dir(label: &str) -> PathBuf {
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let dir = std::env::temp_dir().join(format!("mycleaner_test_{label}_{nanos}"));
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn test_safety_path_guard_rejects_system_and_user_roots() {
        assert!(!is_safe_path(Path::new(r"C:\")));
        assert!(!is_safe_path(Path::new(r"C:\Windows")));
        assert!(!is_safe_path(Path::new(r"C:\Windows\System32")));
        assert!(!is_safe_path(Path::new(r"C:\Program Files")));
        assert!(!is_safe_path(Path::new(r"C:\Users")));
        if let Some(docs) = dirs::document_dir() {
            assert!(!is_safe_path(&docs));
        }
        assert!(is_safe_path(&std::env::temp_dir().join("mycleaner_sub")));
    }

    #[test]
    fn test_collect_and_clean_respects_exclusions() {
        let dir = make_temp_dir("exclusions");
        let keep_file = dir.join("keep_me.tmp");
        let del_file = dir.join("delete_me.tmp");
        fs::write(&keep_file, b"hello world").unwrap();
        fs::write(&del_file, b"junk data 12345").unwrap();

        let exclusions = vec![keep_file.to_string_lossy().to_string()];
        let target = CleanTarget::DirContents {
            path: dir.clone(),
            recursive: true,
            extensions: None,
        };
        let mut count = 0;
        visit_target_files(&target, &exclusions, &mut |path, size, age| {
            assert_eq!(path, del_file);
            assert_eq!(remove_candidate(path, age), Some(size));
            count += 1;
        });
        assert_eq!(count, 1);
        assert!(keep_file.exists());
        assert!(!del_file.exists());

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn preserves_recent_temporary_files_and_rechecks_age_before_deletion() {
        let dir = make_temp_dir("age");
        let old = dir.join("old.tmp");
        fs::write(&old, b"fixture").unwrap();
        fs::File::options()
            .write(true)
            .open(&old)
            .unwrap()
            .set_modified(SystemTime::now() - MIN_TEMP_AGE - Duration::from_secs(2))
            .unwrap();
        fs::write(dir.join("new.tmp"), b"fixture").unwrap();
        let mut matches = Vec::new();
        visit_target_files(
            &CleanTarget::OldTempFiles(dir.clone()),
            &[],
            &mut |p, _, age| {
                matches.push((p.to_owned(), age));
            },
        );
        assert_eq!(matches, vec![(old.clone(), Some(MIN_TEMP_AGE))]);
        fs::write(&old, b"updated").unwrap();
        assert_eq!(remove_candidate(&old, Some(MIN_TEMP_AGE)), None);
        assert!(old.exists());
        fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn exclusions_match_components_ancestors_and_wildcards() {
        let patterns = vec![r"C:/cache/work/".into(), "**/keep".into(), "*.log".into()];
        assert!(is_excluded(Path::new(r"c:\Cache\work\a.bin"), &patterns));
        assert!(is_excluded(
            Path::new(r"\\?\C:\cache\work\a.bin"),
            &patterns
        ));
        assert!(!is_excluded(
            Path::new(r"C:\cache\workshop\a.bin"),
            &patterns
        ));
        assert!(is_excluded(
            Path::new(r"C:\cache\keep\nested\a.bin"),
            &patterns
        ));
        assert!(is_excluded(Path::new(r"C:\cache\a.log"), &patterns));
    }

    #[test]
    fn destructive_rules_require_explicit_selection() {
        let defaults = default_rule_ids();
        for id in [
            "win.recycle_bin",
            "win.dns_cache",
            "chrome.history",
            "firefox.cookies",
        ] {
            assert!(!defaults.iter().any(|s| s == id));
        }
        assert!(analyze_rules(Some(Vec::new()), &[]).rules.is_empty());
    }

    #[test]
    fn skips_junctions_in_roots_and_subtrees_and_during_deletion() {
        let sandbox = make_temp_dir("junction");
        let root = sandbox.join("cache");
        let target = sandbox.join("private");
        let link = root.join("linked");
        fs::create_dir(&root).unwrap();
        fs::create_dir(&target).unwrap();
        fs::write(target.join("keep.txt"), b"private").unwrap();
        let output = Command::new(windows_dir().join(r"System32\WindowsPowerShell\v1.0\powershell.exe"))
            .args(["-NoProfile","-NonInteractive","-Command",
                "$ErrorActionPreference='Stop'; New-Item -ItemType Junction -Path $env:MYCLEANER_TEST_LINK -Target $env:MYCLEANER_TEST_TARGET | Out-Null"])
            .env("MYCLEANER_TEST_LINK", &link).env("MYCLEANER_TEST_TARGET", &target)
            .creation_flags(0x08000000).output().unwrap();
        assert!(
            output.status.success(),
            "{}",
            String::from_utf8_lossy(&output.stderr)
        );
        for path in [&root, &link] {
            visit_target_files(
                &CleanTarget::DirContents {
                    path: path.to_owned(),
                    recursive: true,
                    extensions: None,
                },
                &[],
                &mut |_, _, _| panic!("Traversed a junction"),
            );
        }
        assert_eq!(remove_candidate(&link.join("keep.txt"), None), None);
        assert!(target.join("keep.txt").exists());
        fs::remove_dir(link).unwrap();
        fs::remove_dir_all(sandbox).unwrap();
    }

    #[test]
    fn resolved_path_comparison_tolerates_windows_case_differences() {
        assert!(resolved_matches_expected(
            Path::new(r"\\?\C:\Users\Alice\AppData\Local\Temp\File.TMP"),
            Path::new(r"c:\users\alice\appdata\local\temp\file.tmp"),
        ));
        assert!(!resolved_matches_expected(
            Path::new(r"\\?\C:\Users\Alice\Private\file.tmp"),
            Path::new(r"C:\Users\Alice\Temp\file.tmp"),
        ));
    }

    #[test]
    fn is_safe_path_blocks_system_subtrees_and_trailing_dots() {
        assert!(!is_safe_path(Path::new(r"C:\Windows\System32\drivers")));
        assert!(!is_safe_path(Path::new(r"C:\Windows\SysWOW64\config")));
        assert!(!is_safe_path(Path::new(r"C:\Windows\WinSxS\Manifests")));
        assert!(!is_safe_path(Path::new(r"C:\Windows. ")));
        assert!(!is_safe_path(Path::new(r"C:\Program Files. ")));
        assert!(is_safe_path(Path::new(r"C:\Windows\Temp")));
    }

    #[test]
    fn remove_empty_subdirs_respects_exclusions_and_skip_git() {
        let sandbox = make_temp_dir("empty_subdirs");
        let excluded_dir = sandbox.join("keep_empty");
        let removable_dir = sandbox.join("drop_empty");
        let git_branches = sandbox.join(".git").join("branches");
        fs::create_dir_all(&excluded_dir).unwrap();
        fs::create_dir_all(&removable_dir).unwrap();
        fs::create_dir_all(&git_branches).unwrap();

        let exclusions = vec![excluded_dir.to_string_lossy().into_owned()];
        remove_empty_subdirs(&sandbox, false, &exclusions, true);

        assert!(excluded_dir.exists());
        assert!(git_branches.exists());
        assert!(!removable_dir.exists());

        fs::remove_dir_all(sandbox).unwrap();
    }
}
