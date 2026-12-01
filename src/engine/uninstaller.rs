use crate::engine::process_util::{system32_exe, CREATE_NO_WINDOW};
use serde::{Deserialize, Serialize};
use std::collections::HashSet;
use std::os::windows::ffi::OsStrExt;
use std::os::windows::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::Command;
use winreg::enums::*;
use winreg::{RegKey, HKEY};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct InstalledApp {
    pub id: String,
    pub name: String,
    pub version: String,
    pub publisher: String,
    pub estimated_bytes: u64,
    pub install_date: String,
    pub install_location: String,
    pub uninstall_string: String,
    pub quiet_uninstall_string: Option<String>,
    pub source: String,
}

fn read_uninstall_hive(
    hkey: HKEY,
    hive_label: &str,
    subkey: &str,
    seen: &mut HashSet<String>,
    out: &mut Vec<InstalledApp>,
) {
    let root = RegKey::predef(hkey);
    let Ok(parent) = root.open_subkey_with_flags(subkey, KEY_READ) else {
        return;
    };

    for key_name in parent.enum_keys().flatten() {
        let Ok(app_key) = parent.open_subkey_with_flags(&key_name, KEY_READ) else {
            continue;
        };

        let sys_comp: u32 = app_key.get_value("SystemComponent").unwrap_or(0);
        if sys_comp == 1 {
            continue;
        }

        let name: String = match app_key.get_value("DisplayName") {
            Ok(n) => n,
            Err(_) => continue,
        };
        let name = name.trim().to_string();
        if name.is_empty() {
            continue;
        }

        let uninstall_string: String = app_key.get_value("UninstallString").unwrap_or_default();
        if uninstall_string.trim().is_empty() {
            continue;
        }

        let version: String = app_key.get_value("DisplayVersion").unwrap_or_default();
        let dedup_key = format!("{}|{}", name.to_lowercase(), version.to_lowercase());
        if !seen.insert(dedup_key) {
            continue;
        }

        let publisher: String = app_key.get_value("Publisher").unwrap_or_default();
        let estimated_kb: u32 = app_key.get_value("EstimatedSize").unwrap_or(0);
        let install_date: String = app_key.get_value("InstallDate").unwrap_or_default();
        let install_location: String = app_key.get_value("InstallLocation").unwrap_or_default();
        let quiet_uninstall_string: Option<String> = app_key
            .get_value::<String, _>("QuietUninstallString")
            .ok()
            .filter(|s| !s.trim().is_empty());

        out.push(InstalledApp {
            id: format!("{hive_label}:{key_name}"),
            name,
            version,
            publisher,
            estimated_bytes: (estimated_kb as u64) * 1024,
            install_date,
            install_location,
            uninstall_string,
            quiet_uninstall_string,
            source: hive_label.to_string(),
        });
    }
}

pub fn list_installed_apps() -> Vec<InstalledApp> {
    let mut seen = HashSet::new();
    let mut apps = Vec::new();

    read_uninstall_hive(
        HKEY_LOCAL_MACHINE,
        "HKLM64",
        r"SOFTWARE\Microsoft\Windows\CurrentVersion\Uninstall",
        &mut seen,
        &mut apps,
    );
    read_uninstall_hive(
        HKEY_LOCAL_MACHINE,
        "HKLM32",
        r"SOFTWARE\WOW6432Node\Microsoft\Windows\CurrentVersion\Uninstall",
        &mut seen,
        &mut apps,
    );
    read_uninstall_hive(
        HKEY_CURRENT_USER,
        "HKCU",
        r"Software\Microsoft\Windows\CurrentVersion\Uninstall",
        &mut seen,
        &mut apps,
    );

    apps.sort_by_cached_key(|a| a.name.to_lowercase());
    apps
}

fn split_command(command: &str) -> Option<(&str, &str)> {
    let command = command.trim();
    if let Some(quoted) = command.strip_prefix('"') {
        let (exe, args) = quoted.split_once('"')?;
        return (!exe.is_empty() && (args.is_empty() || args.starts_with(char::is_whitespace)))
            .then_some((exe, args.trim_start()));
    }
    if Path::new(command).is_absolute() {
        let lower = command.to_ascii_lowercase();
        let end = lower
            .match_indices(".exe")
            .map(|(i, _)| i + 4)
            .find(|&i| command[i..].is_empty() || command[i..].starts_with(char::is_whitespace))?;
        return Some((&command[..end], command[end..].trim_start()));
    }
    let (exe, args) = command
        .split_once(char::is_whitespace)
        .unwrap_or((command, ""));
    (!exe.is_empty()).then_some((exe, args.trim_start()))
}

fn expand_env_vars(input: &str) -> String {
    let mut out = String::with_capacity(input.len());
    let mut rest = input;
    while let Some(start) = rest.find('%') {
        out.push_str(&rest[..start]);
        let after = &rest[start + 1..];
        if let Some(end) = after.find('%') {
            let name = &after[..end];
            if !name.is_empty() && !name.contains(['\\', '/', ' ', '\t']) {
                if let Some(val) = std::env::var_os(name) {
                    out.push_str(&val.to_string_lossy());
                    rest = &after[end + 1..];
                    continue;
                }
            }
        }
        out.push('%');
        rest = after;
    }
    out.push_str(rest);
    out
}

fn resolve_program(executable: &str) -> Option<PathBuf> {
    let path = Path::new(executable);
    if path.is_absolute() {
        return (path.extension()?.eq_ignore_ascii_case("exe") && path.is_file())
            .then(|| path.to_path_buf());
    }
    if path.components().count() != 1 {
        return None;
    }
    let program = if path.extension().is_none() {
        path.with_extension("exe")
    } else if path.extension()?.eq_ignore_ascii_case("exe") {
        path.to_path_buf()
    } else {
        return None;
    };
    let sys_exe = system32_exe(&program.to_string_lossy());
    if sys_exe.is_file() {
        return Some(sys_exe);
    }
    let system32 = PathBuf::from(std::env::var_os("SystemRoot")?).join("System32");
    let ps = system32.join(r"WindowsPowerShell\v1.0").join(&program);
    ps.is_file().then_some(ps)
}

fn launch_elevated_uninstaller(program: &Path, args: &str, silent: bool) -> Result<(), String> {
    use windows_sys::Win32::Foundation::ERROR_CANCELLED;
    use windows_sys::Win32::UI::Shell::{ShellExecuteExW, SEE_MASK_FLAG_NO_UI, SHELLEXECUTEINFOW};
    use windows_sys::Win32::UI::WindowsAndMessaging::{SW_HIDE, SW_SHOWNORMAL};

    let exe: Vec<u16> = program.as_os_str().encode_wide().chain([0]).collect();
    let verb: Vec<u16> = "runas".encode_utf16().chain([0]).collect();
    let params: Vec<u16> = args.encode_utf16().chain([0]).collect();
    let mut info = SHELLEXECUTEINFOW {
        cbSize: std::mem::size_of::<SHELLEXECUTEINFOW>() as u32,
        fMask: SEE_MASK_FLAG_NO_UI,
        lpVerb: verb.as_ptr(),
        lpFile: exe.as_ptr(),
        lpParameters: if args.is_empty() {
            std::ptr::null()
        } else {
            params.as_ptr()
        },
        nShow: if silent { SW_HIDE } else { SW_SHOWNORMAL },
        ..Default::default()
    };
    if unsafe { ShellExecuteExW(&mut info) } == 0 {
        let err = std::io::Error::last_os_error();
        return Err(if err.raw_os_error() == Some(ERROR_CANCELLED as i32) {
            "Se canceló la autorización de Windows para desinstalar.".into()
        } else {
            format!("No se pudo abrir el desinstalador con permisos de administrador: {err}")
        });
    }
    Ok(())
}

pub fn uninstall_app(id: &str, silent: bool) -> Result<String, String> {
    let apps = list_installed_apps();
    let app = apps
        .into_iter()
        .find(|a| a.id == id)
        .ok_or_else(|| format!("No se encontró la aplicación instalada: {id}"))?;

    let cmd_str = if silent {
        app.quiet_uninstall_string
            .as_ref()
            .ok_or("Esta aplicación no registró un desinstalador silencioso.")?
    } else {
        &app.uninstall_string
    };

    let expanded = expand_env_vars(cmd_str);
    let (executable, args) =
        split_command(&expanded).ok_or("El comando del desinstalador no es válido.")?;
    let program = resolve_program(executable)
        .ok_or("No se encontró el ejecutable de desinstalación registrado.")?;
    let mut command = Command::new(&program);
    if silent {
        command.creation_flags(CREATE_NO_WINDOW);
    }
    if !args.is_empty() {
        command.raw_arg(args);
    }
    if let Err(err) = command.spawn() {
        if err.raw_os_error() == Some(740) {
            launch_elevated_uninstaller(&program, args, silent)?;
        } else {
            return Err(format!("No se pudo abrir el desinstalador: {err}"));
        }
    }

    Ok(format!("Se abrió el desinstalador de {}.", app.name))
}

pub fn check_leftovers(install_location: &str) -> Vec<String> {
    let mut found = Vec::new();
    let trimmed = install_location.trim().trim_matches('"');
    if !trimmed.is_empty() && Path::new(trimmed).exists() {
        found.push(trimmed.to_string());
    }
    found
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn preserves_registered_program_arguments_without_a_shell() {
        let expected = (r"C:\Program Files\A & B\uninstall.exe", r#"/arg "A & B""#);
        assert_eq!(
            split_command(r#""C:\Program Files\A & B\uninstall.exe" /arg "A & B""#),
            Some(expected)
        );
        assert_eq!(
            split_command(r#"C:\Program Files\A & B\uninstall.exe /arg "A & B""#),
            Some(expected)
        );
        assert!(split_command(r#""C:\Program Files\broken.exe"#).is_none());
    }

    #[test]
    fn expands_env_vars_in_uninstall_strings() {
        let expanded = expand_env_vars(r"%SystemRoot%\System32\msiexec.exe /X{1234}");
        assert!(!expanded.contains("%SystemRoot%"));
        let (exe, args) = split_command(&expanded).unwrap();
        assert!(exe.to_ascii_lowercase().ends_with(r"\system32\msiexec.exe"));
        assert_eq!(args, "/X{1234}");
    }
}
