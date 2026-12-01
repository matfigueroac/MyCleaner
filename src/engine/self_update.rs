use crate::state::AppState;
use semver::Version;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::ffi::c_void;
use std::fs::{self, File};
use std::io::Write;
use std::os::windows::ffi::OsStrExt;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::Mutex;
use windows_sys::Win32::Networking::WinHttp::{
    WinHttpCloseHandle, WinHttpConnect, WinHttpOpen, WinHttpOpenRequest, WinHttpQueryDataAvailable,
    WinHttpQueryHeaders, WinHttpReadData, WinHttpReceiveResponse, WinHttpSendRequest,
    WinHttpSetOption, WinHttpSetTimeouts, WINHTTP_ACCESS_TYPE_AUTOMATIC_PROXY, WINHTTP_FLAG_SECURE,
    WINHTTP_OPTION_REDIRECT_POLICY, WINHTTP_OPTION_REDIRECT_POLICY_NEVER,
    WINHTTP_QUERY_FLAG_NUMBER, WINHTTP_QUERY_LOCATION, WINHTTP_QUERY_STATUS_CODE,
};

pub const GITHUB_REPO: &str = "matfigueroac/MyCleaner";
pub const RELEASES_PAGE_URL: &str = "https://github.com/matfigueroac/MyCleaner/releases";
const LATEST_MANIFEST_URL: &str =
    "https://github.com/matfigueroac/MyCleaner/releases/latest/download/latest.json";
const GITHUB_API_LATEST_URL: &str =
    "https://api.github.com/repos/matfigueroac/MyCleaner/releases/latest";
const MAX_MANIFEST_BYTES: usize = 512 * 1024;
const MAX_INSTALLER_BYTES: u64 = 150 * 1024 * 1024;
const MAX_REDIRECTS: usize = 6;
static UPDATE_INSTALL_LOCK: Mutex<()> = Mutex::new(());

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AppUpdateInfo {
    pub current_version: String,
    pub latest_version: Option<String>,
    pub update_available: bool,
    pub release_url: String,
    pub installer_name: Option<String>,
    pub installer_url: Option<String>,
    pub sha256: Option<String>,
    pub release_notes: Option<String>,
    pub published_at: Option<String>,
    pub can_install_in_app: bool,
    pub message: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AppUpdateInstallResult {
    pub ok: bool,
    pub version: String,
    pub installer_path: String,
    pub message: String,
}

#[derive(Debug, Deserialize)]
struct LatestManifest {
    version: String,
    installer_name: String,
    installer_url: String,
    sha256: String,
    #[serde(default)]
    notes_url: Option<String>,
    #[serde(default)]
    release_notes: Option<String>,
    #[serde(default)]
    published_at: Option<String>,
}

#[derive(Debug, Deserialize)]
struct GitHubRelease {
    tag_name: String,
    html_url: String,
    #[serde(default)]
    body: Option<String>,
    #[serde(default)]
    published_at: Option<String>,
    #[serde(default)]
    assets: Vec<GitHubAsset>,
}

#[derive(Debug, Deserialize)]
struct GitHubAsset {
    name: String,
    browser_download_url: String,
}

struct WinHttpHandle(*mut c_void);

impl Drop for WinHttpHandle {
    fn drop(&mut self) {
        if !self.0.is_null() {
            unsafe {
                WinHttpCloseHandle(self.0);
            }
        }
    }
}

#[derive(Debug, PartialEq, Eq)]
struct ParsedHttpsUrl {
    host: String,
    port: u16,
    path_and_query: String,
}

fn wide_null(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(Some(0)).collect()
}

fn is_allowed_host(host: &str) -> bool {
    let h = host.to_ascii_lowercase();
    h == "github.com"
        || h == "api.github.com"
        || h == "objects.githubusercontent.com"
        || h == "release-assets.githubusercontent.com"
        || h == "raw.githubusercontent.com"
}

fn has_path_traversal(path_and_query: &str) -> bool {
    let path = path_and_query
        .split(['?', '#'])
        .next()
        .unwrap_or(path_and_query);
    let lower = path.to_ascii_lowercase();
    lower.contains("%2e%2e") || path.split(['/', '\\']).any(|seg| seg == ".." || seg == ".")
}

fn is_allowed_repo_url(url: &str) -> bool {
    let Ok(parsed) = parse_https_url(url) else {
        return false;
    };
    if has_path_traversal(&parsed.path_and_query) {
        return false;
    }
    let host = parsed.host.to_ascii_lowercase();
    if host == "github.com" {
        return parsed
            .path_and_query
            .to_ascii_lowercase()
            .starts_with(&format!("/{}/", GITHUB_REPO.to_ascii_lowercase()));
    }
    if host == "api.github.com" {
        return parsed
            .path_and_query
            .to_ascii_lowercase()
            .starts_with(&format!("/repos/{}/", GITHUB_REPO.to_ascii_lowercase()));
    }
    false
}

pub fn is_safe_release_page(url: &str) -> bool {
    let Ok(parsed) = parse_https_url(url) else {
        return false;
    };
    if has_path_traversal(&parsed.path_and_query) {
        return false;
    }
    parsed.host.eq_ignore_ascii_case("github.com")
        && parsed
            .path_and_query
            .to_ascii_lowercase()
            .starts_with(&format!("/{}/releases", GITHUB_REPO.to_ascii_lowercase()))
}

fn parse_https_url(url: &str) -> Result<ParsedHttpsUrl, String> {
    let trimmed = url.trim();
    if trimmed.len() < 8 || !trimmed[..8].eq_ignore_ascii_case("https://") {
        return Err("Solo se permiten enlaces HTTPS seguros.".to_string());
    }
    let rest = &trimmed[8..];
    let (authority, path_and_query) = match rest.find('/') {
        Some(idx) => (&rest[..idx], &rest[idx..]),
        None => (rest, "/"),
    };
    if authority.is_empty() || authority.contains('@') {
        return Err("La dirección del servidor no es válida.".into());
    }
    let (host, port) = match authority.rsplit_once(':') {
        Some((h, p)) if !h.is_empty() && !p.is_empty() => {
            let parsed_port = p
                .parse::<u16>()
                .map_err(|_| "El puerto HTTPS no es válido.".to_string())?;
            (h, parsed_port)
        }
        _ => (authority, 443),
    };
    if !is_allowed_host(host) {
        return Err(format!(
            "Servidor no autorizado para actualizaciones: {host}"
        ));
    }
    Ok(ParsedHttpsUrl {
        host: host.to_string(),
        port,
        path_and_query: path_and_query.to_string(),
    })
}

fn is_valid_sha256(hex: &str) -> bool {
    hex.len() == 64 && hex.bytes().all(|b| b.is_ascii_hexdigit())
}

fn is_safe_installer_name(name: &str) -> bool {
    let lower = name.to_ascii_lowercase();
    !name.is_empty()
        && !name.contains(['\\', '/', ':', '*', '?', '"', '<', '>', '|'])
        && !name.contains("..")
        && lower.starts_with("mycleaner-")
        && lower.ends_with(".exe")
}

fn parse_semver_tag(raw: &str) -> Option<Version> {
    let cleaned = raw.trim().trim_start_matches(['v', 'V']);
    Version::parse(cleaned).ok()
}

fn parse_sha256_for_asset(sums_text: &str, asset_name: &str) -> Option<String> {
    for line in sums_text.lines() {
        let trimmed = line.trim();
        if trimmed.is_empty() {
            continue;
        }
        let mut parts = trimmed.split_whitespace();
        let Some(hash) = parts.next() else {
            continue;
        };
        let Some(file) = parts.next() else {
            continue;
        };
        let clean_file = file.trim_start_matches('*');
        if clean_file.eq_ignore_ascii_case(asset_name) && is_valid_sha256(hash) {
            return Some(hash.to_ascii_lowercase());
        }
    }
    None
}

fn query_location_header(request: *mut c_void) -> Option<String> {
    let mut len: u32 = 0;
    unsafe {
        WinHttpQueryHeaders(
            request,
            WINHTTP_QUERY_LOCATION,
            std::ptr::null(),
            std::ptr::null_mut(),
            &mut len,
            std::ptr::null_mut(),
        );
    }
    if !(2..=16_384).contains(&len) {
        return None;
    }
    let mut buf = vec![0u16; (len as usize).div_ceil(2)];
    let ok = unsafe {
        WinHttpQueryHeaders(
            request,
            WINHTTP_QUERY_LOCATION,
            std::ptr::null(),
            buf.as_mut_ptr().cast(),
            &mut len,
            std::ptr::null_mut(),
        )
    };
    if ok == 0 {
        return None;
    }
    let chars = (len as usize) / 2;
    let slice = &buf[..chars.min(buf.len())];
    let trimmed = slice.iter().position(|&c| c == 0).unwrap_or(slice.len());
    Some(String::from_utf16_lossy(&slice[..trimmed]))
}

fn http_get_stream<F>(
    initial_url: &str,
    accept_header: &str,
    max_bytes: u64,
    mut on_chunk: F,
) -> Result<u64, String>
where
    F: FnMut(&[u8]) -> Result<(), String>,
{
    let user_agent = wide_null(&format!("MyCleaner/{}", env!("CARGO_PKG_VERSION")));
    let session = WinHttpHandle(unsafe {
        WinHttpOpen(
            user_agent.as_ptr(),
            WINHTTP_ACCESS_TYPE_AUTOMATIC_PROXY,
            std::ptr::null(),
            std::ptr::null(),
            0,
        )
    });
    if session.0.is_null() {
        return Err("No se pudo iniciar la conexión HTTPS de Windows.".into());
    }
    if unsafe { WinHttpSetTimeouts(session.0, 10_000, 10_000, 20_000, 45_000) } == 0 {
        return Err("No se pudieron configurar los tiempos de espera HTTPS.".into());
    }

    let mut current_url = initial_url.to_string();
    for _ in 0..=MAX_REDIRECTS {
        let parsed = parse_https_url(&current_url)?;
        let host_w = wide_null(&parsed.host);
        let connect =
            WinHttpHandle(unsafe { WinHttpConnect(session.0, host_w.as_ptr(), parsed.port, 0) });
        if connect.0.is_null() {
            return Err(format!("No se pudo conectar con {}.", parsed.host));
        }

        let verb = wide_null("GET");
        let path_w = wide_null(&parsed.path_and_query);
        let request = WinHttpHandle(unsafe {
            WinHttpOpenRequest(
                connect.0,
                verb.as_ptr(),
                path_w.as_ptr(),
                std::ptr::null(),
                std::ptr::null(),
                std::ptr::null(),
                WINHTTP_FLAG_SECURE,
            )
        });
        if request.0.is_null() {
            return Err("No se pudo preparar la consulta HTTPS.".into());
        }

        // Disable automatic redirects so every redirect hop is checked against the host allowlist.
        let policy: u32 = WINHTTP_OPTION_REDIRECT_POLICY_NEVER;
        if unsafe {
            WinHttpSetOption(
                request.0,
                WINHTTP_OPTION_REDIRECT_POLICY,
                (&raw const policy).cast(),
                std::mem::size_of::<u32>() as u32,
            )
        } == 0
        {
            return Err("No se pudo configurar la política segura de redirecciones HTTPS.".into());
        }

        let headers = wide_null(&format!(
            "Accept: {accept_header}\r\nX-GitHub-Api-Version: 2022-11-28\r\n"
        ));
        let sent = unsafe {
            WinHttpSendRequest(
                request.0,
                headers.as_ptr(),
                (headers.len() - 1) as u32,
                std::ptr::null(),
                0,
                0,
                0,
            )
        };
        if sent == 0 {
            return Err("No se pudo contactar con GitHub. Revisa tu conexión a internet.".into());
        }
        if unsafe { WinHttpReceiveResponse(request.0, std::ptr::null_mut()) } == 0 {
            return Err("GitHub no respondió a tiempo.".into());
        }

        let mut status: u32 = 0;
        let mut status_len = std::mem::size_of::<u32>() as u32;
        if unsafe {
            WinHttpQueryHeaders(
                request.0,
                WINHTTP_QUERY_STATUS_CODE | WINHTTP_QUERY_FLAG_NUMBER,
                std::ptr::null(),
                (&raw mut status).cast(),
                &mut status_len,
                std::ptr::null_mut(),
            )
        } == 0
        {
            return Err("No se pudo leer el estado de la respuesta HTTPS.".into());
        }

        if matches!(status, 301 | 302 | 303 | 307 | 308) {
            let next = query_location_header(request.0)
                .ok_or_else(|| "GitHub devolvió una redirección sin destino.".to_string())?;
            current_url = next;
            continue;
        }

        if status == 404 {
            return Err("404".into());
        }
        if status != 200 {
            return Err(format!("GitHub devolvió el código HTTP {status}."));
        }

        let mut total_read = 0u64;
        let mut buf = vec![0u8; 64 * 1024];
        loop {
            let mut available: u32 = 0;
            if unsafe { WinHttpQueryDataAvailable(request.0, &mut available) } == 0 {
                return Err("Se interrumpió la descarga desde GitHub.".into());
            }
            if available == 0 {
                break;
            }
            let to_read = (available as usize).min(buf.len()) as u32;
            let mut read_now: u32 = 0;
            if unsafe {
                WinHttpReadData(request.0, buf.as_mut_ptr().cast(), to_read, &mut read_now)
            } == 0
            {
                return Err("Error al leer datos desde GitHub.".into());
            }
            if read_now == 0 {
                break;
            }
            total_read = total_read.saturating_add(read_now as u64);
            if total_read > max_bytes {
                return Err("El archivo recibido excede el tamaño máximo permitido.".into());
            }
            on_chunk(&buf[..read_now as usize])?;
        }
        return Ok(total_read);
    }

    Err("Demasiadas redirecciones al consultar GitHub.".into())
}

fn http_get_bytes(url: &str, accept: &str, max_bytes: usize) -> Result<Vec<u8>, String> {
    let mut out = Vec::new();
    http_get_stream(url, accept, max_bytes as u64, |chunk| {
        out.extend_from_slice(chunk);
        Ok(())
    })?;
    Ok(out)
}

struct ReleaseCandidate {
    latest_raw: String,
    release_url: String,
    installer_name: Option<String>,
    installer_url: Option<String>,
    sha256: Option<String>,
    release_notes: Option<String>,
    published_at: Option<String>,
}

fn build_update_info(
    current: &Version,
    candidate: ReleaseCandidate,
) -> Result<AppUpdateInfo, String> {
    let ReleaseCandidate {
        latest_raw,
        release_url,
        installer_name,
        installer_url,
        sha256,
        release_notes,
        published_at,
    } = candidate;
    let latest = parse_semver_tag(&latest_raw)
        .ok_or_else(|| format!("La versión publicada en GitHub no es válida: {latest_raw}"))?;
    let update_available = latest > *current;
    let safe_url = if is_safe_release_page(&release_url) {
        release_url
    } else {
        RELEASES_PAGE_URL.to_string()
    };
    let valid_installer = installer_name
        .as_deref()
        .is_some_and(is_safe_installer_name)
        && installer_url.as_deref().is_some_and(is_allowed_repo_url)
        && sha256.as_deref().is_some_and(is_valid_sha256);

    let message = if update_available {
        if valid_installer {
            format!("Hay una nueva versión disponible: v{latest}.")
        } else {
            format!(
                "Hay una nueva versión disponible (v{latest}). Puedes descargarla desde GitHub."
            )
        }
    } else {
        format!("MyCleaner v{current} ya está actualizado.")
    };

    Ok(AppUpdateInfo {
        current_version: current.to_string(),
        latest_version: Some(latest.to_string()),
        update_available,
        release_url: safe_url,
        installer_name: valid_installer.then_some(installer_name).flatten(),
        installer_url: valid_installer.then_some(installer_url).flatten(),
        sha256: valid_installer
            .then_some(sha256.map(|h| h.to_ascii_lowercase()))
            .flatten(),
        release_notes,
        published_at,
        can_install_in_app: update_available && valid_installer,
        message,
    })
}

fn check_via_manifest(current: &Version) -> Result<AppUpdateInfo, String> {
    let raw = http_get_bytes(LATEST_MANIFEST_URL, "application/json", MAX_MANIFEST_BYTES)?;
    let manifest: LatestManifest = serde_json::from_slice(&raw).map_err(|_| {
        "El manifiesto latest.json de GitHub no tiene el formato esperado.".to_string()
    })?;
    let release_url = manifest.notes_url.unwrap_or_else(|| {
        format!(
            "{RELEASES_PAGE_URL}/tag/v{}",
            manifest.version.trim_start_matches(['v', 'V'])
        )
    });
    build_update_info(
        current,
        ReleaseCandidate {
            latest_raw: manifest.version,
            release_url,
            installer_name: Some(manifest.installer_name),
            installer_url: Some(manifest.installer_url),
            sha256: Some(manifest.sha256),
            release_notes: manifest.release_notes,
            published_at: manifest.published_at,
        },
    )
}

fn check_via_github_api(current: &Version) -> Result<AppUpdateInfo, String> {
    let raw = http_get_bytes(
        GITHUB_API_LATEST_URL,
        "application/vnd.github+json",
        MAX_MANIFEST_BYTES,
    )?;
    let release: GitHubRelease = serde_json::from_slice(&raw)
        .map_err(|_| "No se pudo interpretar la respuesta de GitHub Releases.".to_string())?;

    let installer = release.assets.iter().find(|a| {
        let lower = a.name.to_ascii_lowercase();
        lower.starts_with("mycleaner-") && lower.ends_with(".exe")
    });
    let sha256 = if let Some(inst) = installer {
        let sums = release
            .assets
            .iter()
            .find(|a| a.name.eq_ignore_ascii_case("SHA256SUMS.txt"));
        if let Some(sums_asset) = sums.filter(|a| is_allowed_repo_url(&a.browser_download_url)) {
            http_get_bytes(&sums_asset.browser_download_url, "text/plain", 64 * 1024)
                .ok()
                .and_then(|bytes| String::from_utf8(bytes).ok())
                .and_then(|text| parse_sha256_for_asset(&text, &inst.name))
        } else {
            None
        }
    } else {
        None
    };

    build_update_info(
        current,
        ReleaseCandidate {
            latest_raw: release.tag_name,
            release_url: release.html_url,
            installer_name: installer.map(|a| a.name.clone()),
            installer_url: installer.map(|a| a.browser_download_url.clone()),
            sha256,
            release_notes: release.body,
            published_at: release.published_at,
        },
    )
}

pub fn check_for_update() -> Result<AppUpdateInfo, String> {
    let current = parse_semver_tag(env!("CARGO_PKG_VERSION"))
        .ok_or_else(|| "La versión local de MyCleaner no es válida.".to_string())?;

    match check_via_manifest(&current) {
        Ok(info) => Ok(info),
        Err(manifest_err) => match check_via_github_api(&current) {
            Ok(info) => Ok(info),
            Err(api_err) if api_err == "404" && manifest_err == "404" => Ok(AppUpdateInfo {
                current_version: current.to_string(),
                latest_version: None,
                update_available: false,
                release_url: RELEASES_PAGE_URL.to_string(),
                installer_name: None,
                installer_url: None,
                sha256: None,
                release_notes: None,
                published_at: None,
                can_install_in_app: false,
                message: "Todavía no hay versiones publicadas en GitHub Releases.".into(),
            }),
            Err(api_err) => Err(if api_err == "404" {
                manifest_err
            } else {
                api_err
            }),
        },
    }
}

fn updates_dir() -> Result<PathBuf, String> {
    let dir = AppState::updates_dir();
    fs::create_dir_all(&dir)
        .map_err(|e| format!("No se pudo preparar la carpeta de actualizaciones: {e}"))?;
    Ok(dir)
}

fn cleanup_old_installers(dir: &Path) {
    if let Ok(entries) = fs::read_dir(dir) {
        for entry in entries.flatten() {
            let p = entry.path();
            if p.is_file() {
                let _ = fs::remove_file(p);
            }
        }
    }
}

pub fn download_and_launch_update() -> Result<AppUpdateInstallResult, String> {
    let _lock = UPDATE_INSTALL_LOCK
        .try_lock()
        .map_err(|_| "Ya hay una actualización en curso.".to_string())?;
    let info = check_for_update()?;
    if !info.update_available {
        return Err(info.message);
    }
    let version = info
        .latest_version
        .clone()
        .ok_or_else(|| "No se pudo determinar la versión a instalar.".to_string())?;
    let installer_name = info
        .installer_name
        .filter(|n| is_safe_installer_name(n))
        .ok_or_else(|| "Esta versión no incluye un instalador compatible.".to_string())?;
    let installer_url = info
        .installer_url
        .filter(|u| is_allowed_repo_url(u))
        .ok_or_else(|| "La URL del instalador no pertenece al repositorio oficial.".to_string())?;
    let expected_sha256 = info.sha256.filter(|h| is_valid_sha256(h)).ok_or_else(|| {
        "Falta el hash SHA-256 de verificación. Descarga la actualización manualmente desde GitHub."
            .to_string()
    })?;

    let dir = updates_dir()?;
    cleanup_old_installers(&dir);

    let part_path = dir.join(format!("{installer_name}.part"));
    let final_path = dir.join(&installer_name);
    let mut file = File::create(&part_path)
        .map_err(|e| format!("No se pudo crear el archivo temporal del instalador: {e}"))?;
    let mut hasher = Sha256::new();

    let download_res = http_get_stream(
        &installer_url,
        "application/octet-stream",
        MAX_INSTALLER_BYTES,
        |chunk| {
            hasher.update(chunk);
            file.write_all(chunk)
                .map_err(|e| format!("Error al guardar el instalador descargado: {e}"))
        },
    );

    if let Err(err) = download_res {
        drop(file);
        let _ = fs::remove_file(&part_path);
        return Err(err);
    }

    if let Err(err) = file.sync_all() {
        drop(file);
        let _ = fs::remove_file(&part_path);
        return Err(format!("No se pudo finalizar el archivo descargado: {err}"));
    }
    drop(file);

    let actual_sha256 = format!("{:x}", hasher.finalize());
    if !actual_sha256.eq_ignore_ascii_case(&expected_sha256) {
        let _ = fs::remove_file(&part_path);
        return Err(
            "La verificación SHA-256 del instalador falló. Se canceló la actualización por seguridad."
                .into(),
        );
    }

    if final_path.exists() {
        let _ = fs::remove_file(&final_path);
    }
    fs::rename(&part_path, &final_path)
        .map_err(|e| format!("No se pudo preparar el instalador verificado: {e}"))?;

    Command::new(&final_path)
        .args(["/S", "/LAUNCH"])
        .spawn()
        .map_err(|e| format!("No se pudo iniciar el instalador de actualización: {e}"))?;

    Ok(AppUpdateInstallResult {
        ok: true,
        version: version.clone(),
        installer_path: final_path.to_string_lossy().into_owned(),
        message: format!(
            "Actualización v{version} verificada (SHA-256). MyCleaner se cerrará brevemente para instalarla y volverá a abrirse."
        ),
    })
}

pub fn open_release_page(url: Option<&str>) -> Result<(), String> {
    use windows_sys::Win32::UI::{Shell::ShellExecuteW, WindowsAndMessaging::SW_SHOWNORMAL};
    let target_url = match url {
        Some(u) if is_safe_release_page(u) => u,
        _ => RELEASES_PAGE_URL,
    };
    let target: Vec<u16> = std::ffi::OsStr::new(target_url)
        .encode_wide()
        .chain(Some(0))
        .collect();
    let result = unsafe {
        ShellExecuteW(
            std::ptr::null_mut(),
            std::ptr::null(),
            target.as_ptr(),
            std::ptr::null(),
            std::ptr::null(),
            SW_SHOWNORMAL,
        ) as isize
    };
    if result <= 32 {
        return Err(format!("Windows no pudo abrir el navegador ({result})."));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn enforces_https_and_github_host_allowlist() {
        assert!(parse_https_url(LATEST_MANIFEST_URL).is_ok());
        assert!(parse_https_url("https://objects.githubusercontent.com/some/file.exe").is_ok());
        assert!(parse_https_url("http://github.com/matfigueroac/MyCleaner").is_err());
        assert!(parse_https_url("https://evil.example.com/MyCleaner.exe").is_err());
        assert!(is_allowed_repo_url(
            "https://github.com/matfigueroac/MyCleaner/releases/download/v0.3.0/MyCleaner-0.3.0-Setup-x64.exe"
        ));
        assert!(!is_allowed_repo_url(
            "https://github.com/otheruser/MyCleaner/releases/download/v0.3.0/MyCleaner-0.3.0-Setup-x64.exe"
        ));
        assert!(!is_allowed_repo_url(
            "https://github.com/matfigueroac/MyCleaner/../../otheruser/repo/releases/download/v0.3.0/x.exe"
        ));
        assert!(!is_safe_release_page(
            "https://github.com/matfigueroac/MyCleaner/releases/../../other/repo"
        ));
        assert!(parse_https_url("HTTPS://github.com/matfigueroac/MyCleaner").is_ok());
    }

    #[test]
    fn compares_semver_and_requires_valid_sha256_for_in_app_install() {
        let current = Version::new(0, 3, 0);
        let sha = "a".repeat(64);
        let newer = build_update_info(
            &current,
            ReleaseCandidate {
                latest_raw: "v0.4.0".into(),
                release_url: "https://github.com/matfigueroac/MyCleaner/releases/tag/v0.4.0".into(),
                installer_name: Some("MyCleaner-0.4.0-Setup-x64.exe".into()),
                installer_url: Some(
                    "https://github.com/matfigueroac/MyCleaner/releases/download/v0.4.0/MyCleaner-0.4.0-Setup-x64.exe"
                        .into(),
                ),
                sha256: Some(sha.clone()),
                release_notes: None,
                published_at: None,
            },
        )
        .unwrap();
        assert!(newer.update_available);
        assert!(newer.can_install_in_app);

        let no_hash = build_update_info(
            &current,
            ReleaseCandidate {
                latest_raw: "v0.4.0".into(),
                release_url: RELEASES_PAGE_URL.into(),
                installer_name: Some("MyCleaner-0.4.0-Setup-x64.exe".into()),
                installer_url: Some(
                    "https://github.com/matfigueroac/MyCleaner/releases/download/v0.4.0/MyCleaner-0.4.0-Setup-x64.exe"
                        .into(),
                ),
                sha256: None,
                release_notes: None,
                published_at: None,
            },
        )
        .unwrap();
        assert!(no_hash.update_available);
        assert!(!no_hash.can_install_in_app);

        let older = build_update_info(
            &current,
            ReleaseCandidate {
                latest_raw: "v0.2.1".into(),
                release_url: RELEASES_PAGE_URL.into(),
                installer_name: None,
                installer_url: None,
                sha256: Some(sha),
                release_notes: None,
                published_at: None,
            },
        )
        .unwrap();
        assert!(!older.update_available);
        assert!(!older.can_install_in_app);
    }

    #[test]
    fn parses_sha256sums_lines() {
        let hash = "0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef";
        let text = format!("{hash}  MyCleaner-0.3.1-Setup-x64.exe\n");
        assert_eq!(
            parse_sha256_for_asset(&text, "MyCleaner-0.3.1-Setup-x64.exe"),
            Some(hash.to_string())
        );
        assert_eq!(parse_sha256_for_asset(&text, "Other.exe"), None);
    }
}
