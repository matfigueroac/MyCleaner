use crate::state::AppState;
use chrono::Utc;
use serde::{Deserialize, Serialize};
use std::fs;
use std::io::Write;
use std::path::Path;
use winreg::enums::*;
use winreg::{RegKey, RegValue, HKEY};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RegistryIssue {
    pub id: String,
    pub category: String,
    pub hive: String,
    pub key_path: String,
    pub value_name: Option<String>,
    pub raw_value: String,
    pub reason: String,
    pub delete_whole_key: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RegistryFixReport {
    pub backup_path: String,
    pub fixed_count: usize,
    pub failed_count: usize,
}

fn hive_from_str(hive: &str) -> HKEY {
    if hive == "HKCU" {
        HKEY_CURRENT_USER
    } else {
        HKEY_LOCAL_MACHINE
    }
}

fn hive_reg_prefix(hive: &str) -> &'static str {
    if hive == "HKCU" {
        "HKEY_CURRENT_USER"
    } else {
        "HKEY_LOCAL_MACHINE"
    }
}

fn clean_file_path(raw: &str) -> Option<String> {
    let mut s = raw.trim();
    if s.is_empty() {
        return None;
    }
    if let Some(rest) = s.strip_prefix('"') {
        s = rest.split('"').next().unwrap_or("");
    } else {
        let lower = s.to_ascii_lowercase();
        if let Some(end) = [".exe", ".dll"]
            .iter()
            .flat_map(|ext| lower.match_indices(ext).map(|(i, _)| i + ext.len()))
            .find(|&end| s[end..].is_empty() || s[end..].starts_with(char::is_whitespace))
        {
            s = &s[..end];
        }
    }
    let s = s.trim();
    if !Path::new(s).is_absolute()
        || !matches!(Path::new(s).components().next(),
        Some(std::path::Component::Prefix(p)) if matches!(p.kind(), std::path::Prefix::Disk(_)))
    {
        return None;
    }
    // Skip paths with unresolved environment variables
    if s.contains('%') {
        return None;
    }
    Some(s.to_string())
}

fn confirmed_missing(path: &str) -> bool {
    // An inaccessible path or an offline drive is not evidence of a stale entry.
    Path::new(path).ancestors().last().is_some_and(Path::is_dir)
        && matches!(Path::new(path).try_exists(), Ok(false))
}

pub fn scan_registry_issues() -> Vec<RegistryIssue> {
    let mut issues = Vec::new();

    // 1. Broken Uninstallers (DisplayIcon / InstallLocation points to missing path)
    let uninstall_targets = [
        (
            "HKCU",
            HKEY_CURRENT_USER,
            r"Software\Microsoft\Windows\CurrentVersion\Uninstall",
        ),
        (
            "HKLM",
            HKEY_LOCAL_MACHINE,
            r"SOFTWARE\Microsoft\Windows\CurrentVersion\Uninstall",
        ),
        (
            "HKLM",
            HKEY_LOCAL_MACHINE,
            r"SOFTWARE\WOW6432Node\Microsoft\Windows\CurrentVersion\Uninstall",
        ),
    ];

    for (hive_str, hkey, subkey) in uninstall_targets {
        let root = RegKey::predef(hkey);
        if let Ok(parent) = root.open_subkey_with_flags(subkey, KEY_READ) {
            for kname in parent.enum_keys().flatten() {
                if let Ok(sub) = parent.open_subkey_with_flags(&kname, KEY_READ) {
                    let display_name: String = sub.get_value("DisplayName").unwrap_or_default();
                    if display_name.is_empty() {
                        continue;
                    }
                    if let Ok(install_loc) = sub.get_value::<String, _>("InstallLocation") {
                        if let Some(clean_loc) = clean_file_path(&install_loc) {
                            if confirmed_missing(&clean_loc) {
                                let full_path = format!("{subkey}\\{kname}");
                                issues.push(RegistryIssue {
                                    id: format!("uninst:{hive_str}:{full_path}"),
                                    category: "Carpeta de instalación ausente".to_string(),
                                    hive: hive_str.to_string(),
                                    key_path: full_path,
                                    value_name: Some("InstallLocation".to_string()),
                                    raw_value: install_loc,
                                    reason: format!(
                                        "No se encontró la carpeta de instalación de «{display_name}»"
                                    ),
                                    delete_whole_key: false,
                                });
                            }
                        }
                    }
                }
            }
        }
    }

    // 2. Dead App Paths
    let app_paths_sub = r"SOFTWARE\Microsoft\Windows\CurrentVersion\App Paths";
    if let Ok(ap_key) =
        RegKey::predef(HKEY_LOCAL_MACHINE).open_subkey_with_flags(app_paths_sub, KEY_READ)
    {
        for exe_key in ap_key.enum_keys().flatten() {
            if let Ok(sub) = ap_key.open_subkey_with_flags(&exe_key, KEY_READ) {
                if let Ok(default_val) = sub.get_value::<String, _>("") {
                    if let Some(clean) = clean_file_path(&default_val) {
                        if confirmed_missing(&clean) {
                            let full_path = format!("{app_paths_sub}\\{exe_key}");
                            issues.push(RegistryIssue {
                                id: format!("apppath:HKLM:{full_path}"),
                                category: "Dead App Path".to_string(),
                                hive: "HKLM".to_string(),
                                key_path: full_path,
                                value_name: Some(String::new()),
                                raw_value: default_val,
                                reason: format!(
                                    "No se encontró el ejecutable registrado para «{exe_key}»"
                                ),
                                delete_whole_key: false,
                            });
                        }
                    }
                }
            }
        }
    }

    // 3. Missing SharedDLLs
    let shared_sub = r"SOFTWARE\Microsoft\Windows\CurrentVersion\SharedDLLs";
    if let Ok(sd_key) =
        RegKey::predef(HKEY_LOCAL_MACHINE).open_subkey_with_flags(shared_sub, KEY_READ)
    {
        for (val_name, _) in sd_key.enum_values().flatten() {
            if let Some(clean) = clean_file_path(&val_name) {
                if confirmed_missing(&clean) {
                    issues.push(RegistryIssue {
                        id: format!("shareddll:HKLM:{val_name}"),
                        category: "Missing Shared DLL".to_string(),
                        hive: "HKLM".to_string(),
                        key_path: shared_sub.to_string(),
                        value_name: Some(val_name.clone()),
                        raw_value: clean,
                        reason: "La biblioteca compartida registrada ya no existe en el disco"
                            .to_string(),
                        delete_whole_key: false,
                    });
                }
            }
        }
    }

    // 4. Stale MuiCache
    let mui_sub = r"Software\Classes\Local Settings\Software\Microsoft\Windows\Shell\MuiCache";
    if let Ok(mui_key) = RegKey::predef(HKEY_CURRENT_USER).open_subkey_with_flags(mui_sub, KEY_READ)
    {
        for (val_name, _) in mui_key.enum_values().flatten() {
            if val_name.starts_with('@') || val_name.eq_ignore_ascii_case("LangID") {
                continue;
            }
            // Value names in MuiCache often look like "C:\path\app.exe.FriendlyAppName"
            let Some(candidate) = val_name
                .strip_suffix(".FriendlyAppName")
                .or_else(|| val_name.strip_suffix(".ApplicationCompany"))
            else {
                continue;
            };
            if let Some(clean) = clean_file_path(candidate) {
                if confirmed_missing(&clean) {
                    issues.push(RegistryIssue {
                        id: format!("muicache:HKCU:{val_name}"),
                        category: "Stale MUI Cache".to_string(),
                        hive: "HKCU".to_string(),
                        key_path: mui_sub.to_string(),
                        value_name: Some(val_name.clone()),
                        raw_value: clean,
                        reason:
                            "La caché de Windows hace referencia a un ejecutable que ya no existe."
                                .to_string(),
                        delete_whole_key: false,
                    });
                }
            }
        }
    }

    issues
}

fn escape_reg_string(s: &str) -> String {
    s.replace('\\', "\\\\").replace('"', "\\\"")
}

fn encode_reg_value(name: &str, value: &RegValue) -> String {
    let label = if name.is_empty() {
        "@".into()
    } else {
        format!("\"{}\"", escape_reg_string(name))
    };
    let chunks: Vec<String> = value
        .bytes
        .chunks(24)
        .map(|chunk| {
            chunk
                .iter()
                .map(|b| format!("{b:02x}"))
                .collect::<Vec<_>>()
                .join(",")
        })
        .collect();
    format!(
        "{label}=hex({:x}):{}\r\n",
        value.vtype.clone() as u32,
        chunks.join(",\\\r\n  ")
    )
}

fn create_reg_backup(selected: &[(RegistryIssue, RegValue)]) -> Result<String, String> {
    let backups_dir = AppState::backups_dir();
    fs::create_dir_all(&backups_dir).map_err(|e| e.to_string())?;
    let ts = Utc::now().format("%Y%m%d_%H%M%S_%f");
    let path = backups_dir.join(format!("registry_backup_{ts}.reg"));
    let mut content = String::from("Windows Registry Editor Version 5.00\r\n\r\n");
    for (issue, value) in selected {
        let name = issue
            .value_name
            .as_deref()
            .ok_or("Falta el nombre del valor.")?;
        if name.contains(['\r', '\n']) || issue.key_path.contains(['\r', '\n', ']']) {
            return Err("No se puede representar esta entrada en una copia .reg.".into());
        }
        let hive = hive_reg_prefix(&issue.hive);
        content.push_str(&format!("[{hive}\\{}]\r\n", issue.key_path));
        content.push_str(&encode_reg_value(name, value));
        content.push_str("\r\n");
    }
    let bytes: Vec<u8> = [0xfeff]
        .into_iter()
        .chain(content.encode_utf16())
        .flat_map(u16::to_le_bytes)
        .collect();
    let mut backup = fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(&path)
        .map_err(|e| e.to_string())?;
    backup
        .write_all(&bytes)
        .and_then(|_| backup.sync_all())
        .map_err(|e| format!("No se pudo guardar la copia del registro: {e}"))?;
    Ok(path.to_string_lossy().into_owned())
}

pub fn fix_registry_issues(issue_ids: &[String]) -> Result<RegistryFixReport, String> {
    let mut selected = Vec::new();
    let mut pre_failed = 0usize;
    let mut saw_permission_denied = false;
    for issue in scan_registry_issues()
        .into_iter()
        .filter(|i| issue_ids.contains(&i.id))
    {
        let key = match RegKey::predef(hive_from_str(&issue.hive))
            .open_subkey_with_flags(&issue.key_path, KEY_QUERY_VALUE | KEY_SET_VALUE)
        {
            Ok(k) => k,
            Err(e) if e.kind() == std::io::ErrorKind::PermissionDenied => {
                pre_failed += 1;
                saw_permission_denied = true;
                continue;
            }
            Err(e) => return Err(e.to_string()),
        };
        let name = issue
            .value_name
            .as_deref()
            .ok_or("Falta el nombre del valor.")?;
        let raw = key.get_raw_value(name).map_err(|e| e.to_string())?;
        if issue.id.starts_with("apppath:") || issue.id.starts_with("uninst:") {
            use winreg::types::FromRegValue;
            if String::from_reg_value(&raw).ok().as_ref() != Some(&issue.raw_value) {
                return Err("Una entrada cambió durante el análisis. Vuelve a analizar.".into());
            }
        }
        selected.push((issue, raw));
    }
    if selected.is_empty() {
        if saw_permission_denied {
            return Err(
                "Se necesitan permisos de administrador para reparar estas claves del registro."
                    .into(),
            );
        }
        return Err("Los problemas seleccionados ya no están presentes.".into());
    }

    let backup_path = create_reg_backup(&selected)?;
    let mut fixed_count = 0;
    for (issue, original) in &selected {
        let root = RegKey::predef(hive_from_str(&issue.hive));
        if let Ok(key) =
            root.open_subkey_with_flags(&issue.key_path, KEY_QUERY_VALUE | KEY_SET_VALUE)
        {
            if let Some(name) = &issue.value_name {
                // Preserve values that changed after the backup was written.
                let unchanged = key
                    .get_raw_value(name)
                    .is_ok_and(|v| v.vtype == original.vtype && v.bytes == original.bytes);
                if unchanged && key.delete_value(name).is_ok() {
                    fixed_count += 1;
                }
            }
        }
    }
    Ok(RegistryFixReport {
        backup_path,
        fixed_count,
        failed_count: pre_failed + (selected.len() - fixed_count),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reg_backup_preserves_dword_type_and_bytes() {
        let value = RegValue {
            vtype: REG_DWORD,
            bytes: vec![7, 0, 0, 0],
        };
        assert_eq!(
            encode_reg_value("Número", &value),
            "\"Número\"=hex(4):07,00,00,00\r\n"
        );
        assert_eq!(encode_reg_value("", &value), "@=hex(4):07,00,00,00\r\n");
    }

    #[test]
    fn path_with_comma_is_preserved() {
        assert_eq!(
            clean_file_path(r"C:\Apps\One, Two"),
            Some(r"C:\Apps\One, Two".into())
        );
        assert_eq!(
            clean_file_path(r"C:\Apps\One\app.exe /silent --flag"),
            Some(r"C:\Apps\One\app.exe".into())
        );
    }
}
