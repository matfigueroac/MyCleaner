use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::fs;
use std::io;
use std::os::windows::ffi::{OsStrExt, OsStringExt};
use std::path::{Path, PathBuf};
use std::ptr;
use std::sync::Mutex;
use windows::core::{Interface, GUID, PCWSTR};
use windows::Win32::Foundation::RPC_E_CHANGED_MODE;
use windows::Win32::System::Com::{
    CoCreateInstance, CoInitializeEx, CoTaskMemFree, CoUninitialize, IPersistFile,
    CLSCTX_INPROC_SERVER, COINIT_APARTMENTTHREADED, STGM_READ,
};
use windows::Win32::UI::Shell::{
    FOLDERID_CommonStartup, FOLDERID_Startup, IShellLinkW, SHGetKnownFolderPath, ShellLink,
    KF_FLAG_DEFAULT, SLGP_RAWPATH,
};
use winreg::enums::*;
use winreg::{RegKey, RegValue, HKEY};

const APPROVED_FOLDER: &str =
    r"Software\Microsoft\Windows\CurrentVersion\Explorer\StartupApproved\StartupFolder";
pub(crate) static STARTUP_CHANGES: Mutex<()> = Mutex::new(());

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct StartupItem {
    pub id: String,
    pub name: String,
    pub command: String,
    pub executable: String,
    pub source: String,
    pub scope: String,
    pub enabled: bool,
    pub can_toggle: bool,
    pub requires_admin: bool,
    pub impact: String,
}

struct ComApartment(bool);

impl ComApartment {
    fn enter() -> windows::core::Result<Self> {
        let status = unsafe { CoInitializeEx(None, COINIT_APARTMENTTHREADED) };
        if status == RPC_E_CHANGED_MODE {
            return Ok(Self(false));
        }
        status.ok()?;
        Ok(Self(true))
    }
}

impl Drop for ComApartment {
    fn drop(&mut self) {
        if self.0 {
            unsafe { CoUninitialize() };
        }
    }
}

fn startup_folder(id: &GUID) -> Option<PathBuf> {
    let path = unsafe { SHGetKnownFolderPath(id, KF_FLAG_DEFAULT, None).ok()? };
    let result = unsafe { PathBuf::from(std::ffi::OsString::from_wide(path.as_wide())) };
    unsafe { CoTaskMemFree(Some(path.0.cast())) };
    Some(result)
}

fn shortcut_executable(path: &Path) -> Option<String> {
    let _com = ComApartment::enter().ok()?;
    let name: Vec<_> = path.as_os_str().encode_wide().chain([0]).collect();
    unsafe {
        let link: IShellLinkW = CoCreateInstance(&ShellLink, None, CLSCTX_INPROC_SERVER).ok()?;
        link.cast::<IPersistFile>()
            .ok()?
            .Load(PCWSTR(name.as_ptr()), STGM_READ)
            .ok()?;
        let mut target = vec![0u16; 32_768];
        link.GetPath(&mut target, ptr::null_mut(), SLGP_RAWPATH.0 as u32)
            .ok()?;
        let len = target.iter().position(|&ch| ch == 0)?;
        let target = PathBuf::from(std::ffi::OsString::from_wide(&target[..len]));
        target
            .file_name()
            .map(|name| name.to_string_lossy().into_owned())
    }
}

#[derive(Debug, Clone)]
enum StartupLocation {
    Registry {
        hive: &'static str,
        subkey: &'static str,
        approved_subkey: Option<&'static str>,
        value_name: String,
    },
    Folder {
        path: PathBuf,
        legacy_disabled: bool,
        hive: &'static str,
    },
}

fn hive_from_str(h: &str) -> HKEY {
    if h == "HKCU" {
        HKEY_CURRENT_USER
    } else {
        HKEY_LOCAL_MACHINE
    }
}

fn extract_exe(cmd: &str) -> String {
    let trimmed = cmd.trim();
    let candidate = if let Some(rest) = trimmed.strip_prefix('"') {
        rest.split('"').next().unwrap_or(trimmed)
    } else {
        let lower = trimmed.to_ascii_lowercase();
        lower
            .match_indices(".exe")
            .find_map(|(index, _)| {
                let end = index + 4;
                (trimmed[end..].is_empty() || trimmed[end..].starts_with(char::is_whitespace))
                    .then_some(&trimmed[..end])
            })
            .unwrap_or_else(|| trimmed.split_whitespace().next().unwrap_or(trimmed))
    };
    Path::new(candidate)
        .file_name()
        .map(|n| n.to_string_lossy().to_string())
        .unwrap_or_else(|| candidate.to_string())
}

fn estimate_impact(command: &str) -> String {
    let low = command.to_lowercase();
    if low.contains("steam")
        || low.contains("discord")
        || low.contains("teams")
        || low.contains("onedrive")
        || low.contains("adobe")
        || low.contains("spotify")
        || low.contains("epic")
        || low.contains("chrome")
        || low.contains("edge")
    {
        "High".to_string()
    } else if low.contains("tray") || low.contains("helper") || low.contains("updater") {
        "Low".to_string()
    } else {
        "Medium".to_string()
    }
}

fn read_approved_map(hkey: HKEY, approved_subkey: &str) -> HashMap<String, bool> {
    let mut map = HashMap::new();
    let root = RegKey::predef(hkey);
    if let Ok(key) = root.open_subkey_with_flags(approved_subkey, KEY_READ) {
        for (name, val) in key.enum_values().flatten() {
            if let Some(enabled) = approval_enabled(&val) {
                map.insert(name.to_lowercase(), enabled);
            }
        }
    }
    map
}

fn approval_enabled(value: &RegValue) -> Option<bool> {
    match (&value.vtype, value.bytes.first()?) {
        (REG_BINARY, 0x00 | 0x02 | 0x06) => Some(true),
        (REG_BINARY, 0x03 | 0x07) => Some(false),
        _ => None,
    }
}

fn requires_admin(hive: &str, path: &str) -> bool {
    hive == "HKLM"
        && matches!(
            RegKey::predef(HKEY_LOCAL_MACHINE).open_subkey_with_flags(path, KEY_SET_VALUE),
            Err(err) if err.kind() == io::ErrorKind::PermissionDenied
        )
}

fn collect_startup_entries(resolve_shortcuts: bool) -> Vec<(StartupItem, StartupLocation)> {
    let mut out = Vec::new();

    let reg_sources: Vec<(
        &'static str,
        &'static str,
        &'static str,
        Option<&'static str>,
    )> = vec![
        (
            "HKCU",
            "HKCU\\Run",
            r"Software\Microsoft\Windows\CurrentVersion\Run",
            Some(r"Software\Microsoft\Windows\CurrentVersion\Explorer\StartupApproved\Run"),
        ),
        (
            "HKCU",
            "HKCU\\RunOnce",
            r"Software\Microsoft\Windows\CurrentVersion\RunOnce",
            None,
        ),
        (
            "HKLM",
            "HKLM\\Run",
            r"Software\Microsoft\Windows\CurrentVersion\Run",
            Some(r"Software\Microsoft\Windows\CurrentVersion\Explorer\StartupApproved\Run"),
        ),
        (
            "HKLM",
            "HKLM\\WOW6432Node\\Run",
            r"SOFTWARE\WOW6432Node\Microsoft\Windows\CurrentVersion\Run",
            Some(r"SOFTWARE\Microsoft\Windows\CurrentVersion\Explorer\StartupApproved\Run32"),
        ),
        (
            "HKLM",
            "HKLM\\RunOnce",
            r"Software\Microsoft\Windows\CurrentVersion\RunOnce",
            None,
        ),
        (
            "HKLM",
            "HKLM\\WOW6432Node\\RunOnce",
            r"SOFTWARE\WOW6432Node\Microsoft\Windows\CurrentVersion\RunOnce",
            None,
        ),
    ];

    for (hive_name, label, subkey, approved_opt) in reg_sources {
        let hkey = hive_from_str(hive_name);
        let root = RegKey::predef(hkey);
        let approved = approved_opt
            .map(|ak| read_approved_map(hkey, ak))
            .unwrap_or_default();
        let requires_admin = requires_admin(hive_name, approved_opt.unwrap_or(subkey));

        if let Ok(key) = root.open_subkey_with_flags(subkey, KEY_READ) {
            for (name, val) in key.enum_values().flatten() {
                if val.vtype != REG_SZ && val.vtype != REG_EXPAND_SZ {
                    continue;
                }
                let cmd_clean = key.get_value::<String, _>(&name).unwrap_or_default();
                if cmd_clean.is_empty() {
                    continue;
                }
                let enabled = approved.get(&name.to_lowercase()).copied().unwrap_or(true);
                let id = format!("reg:{label}:{name}");
                let executable = extract_exe(&cmd_clean);
                let impact = estimate_impact(&cmd_clean);
                out.push((
                    StartupItem {
                        id,
                        name: name.clone(),
                        command: cmd_clean,
                        executable,
                        source: label.to_string(),
                        scope: if hive_name == "HKCU" {
                            "Current User".to_string()
                        } else {
                            "All Users".to_string()
                        },
                        enabled,
                        can_toggle: approved_opt.is_some(),
                        requires_admin,
                        impact,
                    },
                    StartupLocation::Registry {
                        hive: hive_name,
                        subkey,
                        approved_subkey: approved_opt,
                        value_name: name,
                    },
                ));
            }
        }
    }

    for (source, scope, hive, folder_id) in [
        (
            "User Startup Folder",
            "Current User",
            "HKCU",
            &FOLDERID_Startup,
        ),
        (
            "Common Startup Folder",
            "All Users",
            "HKLM",
            &FOLDERID_CommonStartup,
        ),
    ] {
        let Some(folder) = startup_folder(folder_id) else {
            continue;
        };
        let approved = read_approved_map(hive_from_str(hive), APPROVED_FOLDER);
        let requires_admin = requires_admin(hive, APPROVED_FOLDER);
        if let Ok(entries) = fs::read_dir(&folder) {
            for entry in entries.flatten() {
                let path = entry.path();
                if !entry.file_type().is_ok_and(|kind| kind.is_file()) {
                    continue;
                }
                let file_name = path
                    .file_name()
                    .map(|n| n.to_string_lossy().to_string())
                    .unwrap_or_default();
                if file_name.eq_ignore_ascii_case("desktop.ini") {
                    continue;
                }

                let legacy_disabled = file_name.ends_with(".disabled");
                let clean_name = file_name
                    .strip_suffix(".disabled")
                    .unwrap_or(&file_name)
                    .to_string();
                let enabled = !legacy_disabled
                    && approved
                        .get(&clean_name.to_lowercase())
                        .copied()
                        .unwrap_or(true);
                let mut id = format!("folder:{source}:{clean_name}");
                if legacy_disabled && folder.join(&clean_name).exists() {
                    id.push_str(":legacy-disabled");
                }
                let executable =
                    if resolve_shortcuts && clean_name.to_ascii_lowercase().ends_with(".lnk") {
                        shortcut_executable(&path).unwrap_or_default()
                    } else {
                        clean_name.clone()
                    };
                out.push((
                    StartupItem {
                        id,
                        name: clean_name.clone(),
                        command: path.to_string_lossy().to_string(),
                        executable,
                        source: source.to_string(),
                        scope: scope.to_string(),
                        enabled,
                        can_toggle: !legacy_disabled || hive == "HKCU",
                        requires_admin: !legacy_disabled && requires_admin,
                        impact: "Medium".to_string(),
                    },
                    StartupLocation::Folder {
                        path,
                        legacy_disabled,
                        hive,
                    },
                ));
            }
        }
    }

    out
}

pub fn list_startup_items() -> Vec<StartupItem> {
    collect_startup_entries(true)
        .into_iter()
        .map(|(item, _)| item)
        .collect()
}

fn set_approved(hive: &str, subkey: &str, name: &str, enable: bool) -> io::Result<()> {
    let root = RegKey::predef(hive_from_str(hive));
    let access = KEY_SET_VALUE | KEY_QUERY_VALUE;
    let key = match root.open_subkey_with_flags(subkey, access) {
        Err(err) if err.kind() == io::ErrorKind::NotFound => {
            root.create_subkey_with_flags(subkey, access)?.0
        }
        result => result?,
    };
    key.set_raw_value(
        name,
        &RegValue {
            bytes: approval_bytes(enable).to_vec(),
            vtype: REG_BINARY,
        },
    )?;
    if approval_enabled(&key.get_raw_value(name)?) != Some(enable) {
        return Err(io::Error::other("Windows no conservó el estado solicitado"));
    }
    Ok(())
}

fn approval_bytes(enable: bool) -> [u8; 12] {
    let mut bytes = [0u8; 12];
    bytes[0] = if enable { 0x02 } else { 0x03 };
    if !enable {
        // StartupApproved stores the disable time as a Windows FILETIME.
        let micros = chrono::Utc::now().timestamp_micros().max(0) as u64;
        let ticks = (micros + 11_644_473_600_000_000) * 10;
        bytes[4..].copy_from_slice(&ticks.to_le_bytes());
    }
    bytes
}

pub fn toggle_startup_item(id: &str, enable: bool) -> Result<(), String> {
    let _guard = STARTUP_CHANGES
        .lock()
        .map_err(|_| "No se pudo bloquear el cambio de inicio.")?;
    toggle_startup_item_unlocked(id, enable)
}

pub(crate) fn toggle_startup_item_unlocked(id: &str, enable: bool) -> Result<(), String> {
    let (item, loc) = collect_startup_entries(false)
        .into_iter()
        .find(|(item, _)| item.id == id)
        .ok_or_else(|| format!("No se encontró la entrada de inicio: {id}"))?;
    if !item.can_toggle {
        return Err("Esta entrada de inicio no admite activación o pausa desde MyCleaner.".into());
    }
    if item.enabled == enable {
        return Ok(());
    }
    match apply_startup_approval(&item, &loc, enable) {
        Err(err) if item.requires_admin && err.kind() == io::ErrorKind::PermissionDenied => {
            let (subkey, name) = match &loc {
                StartupLocation::Registry {
                    hive: "HKLM",
                    approved_subkey: Some(path),
                    value_name,
                    ..
                } => (*path, value_name.as_str()),
                StartupLocation::Folder {
                    hive: "HKLM",
                    legacy_disabled: false,
                    ..
                } => (APPROVED_FOLDER, item.name.as_str()),
                _ => {
                    return Err(
                        "Esta entrada no admite cambios con autorización de administrador.".into(),
                    )
                }
            };
            request_administrator_approval(subkey, name, enable)?;
        }
        Err(err) => return Err(format!("No se pudo cambiar la entrada de inicio: {err}")),
        Ok(()) => {}
    }
    if !collect_startup_entries(false)
        .iter()
        .any(|(entry, _)| entry.id == id && entry.enabled == enable)
    {
        return Err("No se pudo confirmar el estado de la entrada de inicio en Windows.".into());
    }
    Ok(())
}

fn apply_startup_approval(
    item: &StartupItem,
    loc: &StartupLocation,
    enable: bool,
) -> io::Result<()> {
    match loc {
        StartupLocation::Registry {
            hive,
            approved_subkey: Some(path),
            value_name,
            ..
        } => set_approved(hive, path, value_name, enable),
        StartupLocation::Folder {
            legacy_disabled: false,
            hive,
            ..
        } => set_approved(hive, APPROVED_FOLDER, &item.name, enable),
        StartupLocation::Folder {
            path,
            legacy_disabled: true,
            hive: "HKCU",
        } if enable => {
            use windows_sys::Win32::Storage::FileSystem::MoveFileW;
            let to = path.with_file_name(&item.name);
            let from: Vec<u16> = path.as_os_str().encode_wide().chain([0]).collect();
            let to: Vec<u16> = to.as_os_str().encode_wide().chain([0]).collect();
            // MoveFileW refuses to replace an existing shortcut.
            if unsafe { MoveFileW(from.as_ptr(), to.as_ptr()) } == 0 {
                return Err(io::Error::last_os_error());
            }
            if let Err(err) = set_approved("HKCU", APPROVED_FOLDER, &item.name, true) {
                if unsafe { MoveFileW(to.as_ptr(), from.as_ptr()) } == 0 {
                    return Err(io::Error::other(format!(
                        "{err}. No se pudo restaurar el nombre del archivo: {}",
                        io::Error::last_os_error()
                    )));
                }
                return Err(err);
            }
            Ok(())
        }
        _ => Err(io::ErrorKind::Unsupported.into()),
    }
}

fn quote_windows_argument(argument: &str) -> String {
    let mut quoted = String::from("\"");
    let mut backslashes = 0;
    for character in argument.chars() {
        if character == '\\' {
            backslashes += 1;
            continue;
        }
        let extra = usize::from(character == '"');
        quoted.extend(std::iter::repeat_n('\\', backslashes * (1 + extra) + extra));
        quoted.push(character);
        backslashes = 0;
    }
    quoted.extend(std::iter::repeat_n('\\', backslashes * 2));
    quoted.push('"');
    quoted
}

fn request_administrator_approval(subkey: &str, name: &str, enable: bool) -> Result<(), String> {
    let key = quote_windows_argument(&format!(r"HKLM\{subkey}"));
    let value = quote_windows_argument(name);
    let binary: String = approval_bytes(enable)
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect();
    run_elevated_reg(&format!(
        "add {key} /v {value} /t REG_BINARY /d {binary} /f /reg:64"
    ))
}

fn run_elevated_reg(args: &str) -> Result<(), String> {
    use windows_sys::Win32::Foundation::{
        CloseHandle, ERROR_CANCELLED, WAIT_OBJECT_0, WAIT_TIMEOUT,
    };
    use windows_sys::Win32::System::SystemInformation::GetSystemDirectoryW;
    use windows_sys::Win32::System::Threading::{GetExitCodeProcess, WaitForSingleObject};
    use windows_sys::Win32::UI::Shell::{
        ShellExecuteExW, SEE_MASK_FLAG_NO_UI, SEE_MASK_NOASYNC, SEE_MASK_NOCLOSEPROCESS,
        SHELLEXECUTEINFOW,
    };
    use windows_sys::Win32::UI::WindowsAndMessaging::SW_HIDE;
    const ELEVATED_TIMEOUT_MS: u32 = 60_000;
    let mut system_dir = [0; 260];
    let len =
        unsafe { GetSystemDirectoryW(system_dir.as_mut_ptr(), system_dir.len() as u32) } as usize;
    if len == 0 || len >= system_dir.len() {
        return Err("No se pudo encontrar la carpeta del sistema de Windows.".into());
    }
    let exe = PathBuf::from(std::ffi::OsString::from_wide(&system_dir[..len])).join("reg.exe");
    let exe: Vec<_> = exe.as_os_str().encode_wide().chain([0]).collect();
    let verb: Vec<_> = "runas".encode_utf16().chain([0]).collect();
    // Run the Windows utility directly, without elevating the per-user app or invoking a shell.
    let params: Vec<_> = args.encode_utf16().chain([0]).collect();
    let _com = ComApartment::enter().map_err(|err| err.to_string())?;
    let mut request = SHELLEXECUTEINFOW {
        cbSize: std::mem::size_of::<SHELLEXECUTEINFOW>() as u32,
        fMask: SEE_MASK_FLAG_NO_UI | SEE_MASK_NOASYNC | SEE_MASK_NOCLOSEPROCESS,
        lpVerb: verb.as_ptr(),
        lpFile: exe.as_ptr(),
        lpParameters: params.as_ptr(),
        lpDirectory: system_dir.as_ptr(),
        nShow: SW_HIDE,
        ..Default::default()
    };
    if unsafe { ShellExecuteExW(&mut request) } == 0 {
        let err = io::Error::last_os_error();
        return Err(if err.raw_os_error() == Some(ERROR_CANCELLED as i32) {
            "Se canceló la autorización de Windows. La entrada quedó sin cambios.".into()
        } else {
            format!("No se pudo solicitar autorización de administrador: {err}")
        });
    }
    if request.hProcess.is_null() {
        return Err("Windows no devolvió el resultado del cambio de inicio.".into());
    }
    let mut exit_code = 1;
    let wait = unsafe { WaitForSingleObject(request.hProcess, ELEVATED_TIMEOUT_MS) };
    let completed = if wait == WAIT_OBJECT_0 {
        unsafe { GetExitCodeProcess(request.hProcess, &mut exit_code) != 0 }
    } else {
        false
    };
    unsafe { CloseHandle(request.hProcess) };
    if wait == WAIT_TIMEOUT {
        return Err(
            "Se agotó el tiempo de espera para aplicar el cambio con permisos de administrador."
                .into(),
        );
    }
    if !completed || exit_code != 0 {
        return Err("Windows no pudo aplicar el cambio a la entrada compartida.".into());
    }
    Ok(())
}

pub fn delete_startup_item(id: &str) -> Result<(), String> {
    let _guard = STARTUP_CHANGES
        .lock()
        .map_err(|_| "No se pudo bloquear el cambio de inicio.")?;
    let entries = collect_startup_entries(false);
    let (_, loc) = entries
        .into_iter()
        .find(|(item, _)| item.id == id)
        .ok_or_else(|| format!("No se encontró la entrada de inicio: {id}"))?;

    match loc {
        StartupLocation::Registry {
            hive,
            subkey,
            approved_subkey,
            value_name,
        } => {
            let root = RegKey::predef(hive_from_str(hive));
            match root.open_subkey_with_flags(subkey, KEY_WRITE) {
                Ok(key) => {
                    key.delete_value(&value_name)
                        .map_err(|e| format!("No se pudo eliminar la entrada de inicio: {e}"))?;
                    if let Some(ak) = approved_subkey {
                        if let Ok(app_key) = root.open_subkey_with_flags(ak, KEY_WRITE) {
                            let _ = app_key.delete_value(&value_name);
                        }
                    }
                    Ok(())
                }
                Err(e) if hive == "HKLM" && e.kind() == io::ErrorKind::PermissionDenied => {
                    let key_arg = quote_windows_argument(&format!(r"HKLM\{subkey}"));
                    let val_arg = quote_windows_argument(&value_name);
                    run_elevated_reg(&format!("delete {key_arg} /v {val_arg} /f /reg:64"))
                }
                Err(e) => Err(format!("No se pudo abrir la clave del registro: {e}")),
            }
        }
        StartupLocation::Folder { path, .. } => trash::delete(path)
            .map_err(|e| format!("No se pudo enviar el archivo de inicio a la papelera: {e}")),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use windows_sys::Win32::Foundation::LocalFree;
    use windows_sys::Win32::UI::Shell::CommandLineToArgvW;

    #[test]
    fn approval_bytes_match_windows_enabled_and_disabled_states() {
        for enabled in [true, false] {
            let value = RegValue {
                bytes: approval_bytes(enabled).to_vec(),
                vtype: REG_BINARY,
            };
            assert_eq!(approval_enabled(&value), Some(enabled));
            assert_eq!(value.bytes[4..] == [0; 8], enabled);
        }
    }

    #[test]
    fn registry_value_names_survive_as_a_single_argument() {
        for name in [
            "Autodesk Access",
            r#"Name" /f"#,
            r#"Name\"suffix\"#,
            "Español",
        ] {
            let command = format!(
                "reg.exe add /v {} /t REG_BINARY",
                quote_windows_argument(name)
            );
            let command: Vec<_> = command.encode_utf16().chain([0]).collect();
            let mut count = 0;
            unsafe {
                let argv = CommandLineToArgvW(command.as_ptr(), &mut count);
                assert!(!argv.is_null());
                let actual: Vec<_> = std::slice::from_raw_parts(argv, count as usize)
                    .iter()
                    .map(|&arg| PCWSTR(arg).to_string().unwrap())
                    .collect();
                LocalFree(argv.cast());
                assert_eq!(actual, ["reg.exe", "add", "/v", name, "/t", "REG_BINARY"]);
            }
        }
    }
}
