use crate::disk_selection::DiskSelection;
use crate::engine::{
    cleaner, deep_clean, disk_analyzer, health_check, performance, registry, scheduler,
    self_update, startup, uninstaller, updater,
};
use crate::session::{guard, WindowSession};
use crate::state::AppState;
use axum::extract::{Extension, State};
use std::net::SocketAddr;
use std::sync::Arc;
use tokio::sync::Mutex;

type ScanSelection = Arc<Mutex<DiskSelection>>;
type DeepSelection = Arc<Mutex<deep_clean::DeepCleanSession>>;
type ShutdownHook = Arc<dyn Fn() + Send + Sync>;
type ApiError = (StatusCode, Json<ErrorResp>);
type ApiResult<T> = Result<Json<T>, ApiError>;

fn internal(e: impl std::fmt::Display) -> ApiError {
    err_resp(StatusCode::INTERNAL_SERVER_ERROR, e.to_string())
}

fn history_error(e: std::io::Error) -> ApiError {
    internal(format!(
        "La limpieza terminó, pero no se pudo guardar su historial: {e}"
    ))
}

use axum::http::{header, StatusCode};
use axum::response::{Html, IntoResponse, Json};
use axum::routing::{get, post};
use axum::Router;
use serde::{Deserialize, Serialize};
use sysinfo::System;

#[derive(Serialize)]
struct ErrorResp {
    error: String,
}

fn err_resp(status: StatusCode, msg: impl Into<String>) -> (StatusCode, Json<ErrorResp>) {
    (status, Json(ErrorResp { error: msg.into() }))
}

#[derive(Serialize)]
struct SystemInfoResp {
    hostname: String,
    os_name: String,
    cpu_count: usize,
    total_memory_bytes: u64,
    used_memory_bytes: u64,
    version: &'static str,
}

async fn get_index() -> Html<&'static str> {
    Html(include_str!("../ui/index.html"))
}

async fn get_styles() -> impl IntoResponse {
    (
        [(header::CONTENT_TYPE, "text/css; charset=utf-8")],
        include_str!("../ui/styles.css"),
    )
}

async fn get_app_js() -> impl IntoResponse {
    (
        [(
            header::CONTENT_TYPE,
            "application/javascript; charset=utf-8",
        )],
        include_str!("../ui/app.js"),
    )
}

async fn get_favicon() -> impl IntoResponse {
    (
        [(header::CONTENT_TYPE, "image/svg+xml; charset=utf-8")],
        include_str!("../assets/mycleaner.svg"),
    )
}

async fn system_info() -> ApiResult<SystemInfoResp> {
    let info = tokio::task::spawn_blocking(|| {
        let mut sys = System::new();
        sys.refresh_memory();
        sys.refresh_cpu_all();
        SystemInfoResp {
            hostname: System::host_name().unwrap_or_else(|| "Windows PC".to_string()),
            os_name: System::long_os_version().unwrap_or_else(|| "Windows".to_string()),
            cpu_count: sys.cpus().len(),
            total_memory_bytes: sys.total_memory(),
            used_memory_bytes: sys.used_memory(),
            version: env!("CARGO_PKG_VERSION"),
        }
    })
    .await
    .map_err(internal)?;
    Ok(Json(info))
}

async fn get_state(State(state): State<AppState>) -> ApiResult<crate::state::PersistentState> {
    let snap = tokio::task::spawn_blocking(move || state.try_snapshot())
        .await
        .map_err(internal)?
        .map_err(internal)?;
    Ok(Json(snap))
}

#[derive(Deserialize)]
struct ThemeReq {
    theme: String,
}

async fn set_theme(
    State(state): State<AppState>,
    Json(req): Json<ThemeReq>,
) -> ApiResult<serde_json::Value> {
    if !matches!(req.theme.as_str(), "light" | "dark") {
        return Err(err_resp(StatusCode::BAD_REQUEST, "Tema desconocido."));
    }
    let t = req.theme;
    let out = t.clone();
    tokio::task::spawn_blocking(move || state.try_update(|s| s.theme = t))
        .await
        .map_err(internal)?
        .map_err(internal)?;
    Ok(Json(serde_json::json!({ "ok": true, "theme": out })))
}

#[derive(Deserialize)]
struct ExclusionsReq {
    exclusions: Vec<String>,
}

async fn set_exclusions(
    State(state): State<AppState>,
    Json(req): Json<ExclusionsReq>,
) -> ApiResult<serde_json::Value> {
    let cleaned: Vec<String> = req
        .exclusions
        .into_iter()
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
        .collect();
    let out = cleaned.clone();
    tokio::task::spawn_blocking(move || state.try_update(|s| s.exclusions = cleaned))
        .await
        .map_err(internal)?
        .map_err(internal)?;
    Ok(Json(serde_json::json!({ "ok": true, "exclusions": out })))
}

#[derive(Deserialize)]
struct WorkspacesReq {
    workspace_roots: Vec<String>,
}

async fn set_workspaces(
    State(state): State<AppState>,
    Json(req): Json<WorkspacesReq>,
) -> ApiResult<serde_json::Value> {
    let cleaned: Vec<String> = req
        .workspace_roots
        .into_iter()
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
        .collect();
    let out = cleaned.clone();
    tokio::task::spawn_blocking(move || state.try_update(|s| s.workspace_roots = cleaned))
        .await
        .map_err(internal)?
        .map_err(internal)?;
    Ok(Json(
        serde_json::json!({ "ok": true, "workspace_roots": out }),
    ))
}

#[derive(Deserialize)]
struct AutoUpdateReq {
    enabled: bool,
}

async fn set_auto_update(
    State(state): State<AppState>,
    Json(req): Json<AutoUpdateReq>,
) -> ApiResult<serde_json::Value> {
    let enabled = req.enabled;
    tokio::task::spawn_blocking(move || state.try_update(|s| s.auto_check_updates = enabled))
        .await
        .map_err(internal)?
        .map_err(internal)?;
    Ok(Json(
        serde_json::json!({ "ok": true, "auto_check_updates": enabled }),
    ))
}

async fn app_update_check() -> ApiResult<self_update::AppUpdateInfo> {
    let res = tokio::task::spawn_blocking(self_update::check_for_update)
        .await
        .map_err(internal)?;
    match res {
        Ok(info) => Ok(Json(info)),
        Err(e) => Err(err_resp(StatusCode::BAD_GATEWAY, e)),
    }
}

async fn app_update_install(
    Extension(shutdown): Extension<ShutdownHook>,
) -> ApiResult<self_update::AppUpdateInstallResult> {
    let res = tokio::task::spawn_blocking(self_update::download_and_launch_update)
        .await
        .map_err(internal)?;
    match res {
        Ok(report) => {
            tokio::spawn(async move {
                tokio::time::sleep(std::time::Duration::from_millis(600)).await;
                shutdown();
            });
            Ok(Json(report))
        }
        Err(e) => Err(err_resp(StatusCode::BAD_REQUEST, e)),
    }
}

#[derive(Deserialize)]
struct OpenReleaseReq {
    url: Option<String>,
}

async fn app_update_open_release(Json(req): Json<OpenReleaseReq>) -> ApiResult<serde_json::Value> {
    let res =
        tokio::task::spawn_blocking(move || self_update::open_release_page(req.url.as_deref()))
            .await
            .map_err(internal)?;
    match res {
        Ok(()) => Ok(Json(serde_json::json!({ "ok": true }))),
        Err(e) => Err(internal(e)),
    }
}

async fn health_check_scan(
    State(state): State<AppState>,
) -> ApiResult<health_check::HealthCheckSummary> {
    let res = tokio::task::spawn_blocking(move || {
        let exclusions = state.try_snapshot().map_err(internal)?.exclusions;
        let res = health_check::scan_health_check(&exclusions);
        state.record_scan().map_err(internal)?;
        Ok::<_, ApiError>(res)
    })
    .await
    .map_err(internal)??;
    Ok(Json(res))
}

async fn health_check_fix(
    State(state): State<AppState>,
) -> ApiResult<health_check::HealthCheckFixReport> {
    let res = tokio::task::spawn_blocking(move || {
        let exclusions = state.try_snapshot().map_err(internal)?.exclusions;
        let res = health_check::fix_health_check(&exclusions);
        state
            .record_clean(
                "health-check",
                res.bytes_freed,
                res.files_deleted,
                res.elapsed_ms,
            )
            .map_err(history_error)?;
        Ok::<_, ApiError>(res)
    })
    .await
    .map_err(internal)??;
    Ok(Json(res))
}

async fn cleaner_rules() -> ApiResult<Vec<cleaner::CleanRuleInfo>> {
    let rules = tokio::task::spawn_blocking(cleaner::list_rules)
        .await
        .map_err(internal)?;
    Ok(Json(rules))
}

#[derive(Deserialize)]
struct RuleIdsReq {
    rule_ids: Option<Vec<String>>,
}

async fn cleaner_analyze(
    State(state): State<AppState>,
    Json(req): Json<RuleIdsReq>,
) -> ApiResult<cleaner::AnalyzeReport> {
    let res = tokio::task::spawn_blocking(move || {
        let exclusions = state.try_snapshot().map_err(internal)?.exclusions;
        let res = cleaner::analyze_rules(req.rule_ids, &exclusions);
        state.record_scan().map_err(internal)?;
        Ok::<_, ApiError>(res)
    })
    .await
    .map_err(internal)??;
    Ok(Json(res))
}

async fn cleaner_clean(
    State(state): State<AppState>,
    Json(req): Json<RuleIdsReq>,
) -> ApiResult<cleaner::CleanReport> {
    let ids = req.rule_ids.unwrap_or_else(cleaner::default_rule_ids);
    let res = tokio::task::spawn_blocking(move || {
        let exclusions = state.try_snapshot().map_err(internal)?.exclusions;
        let res = cleaner::clean_rules(ids, &exclusions);
        state
            .record_clean(
                "custom-clean",
                res.bytes_freed,
                res.files_deleted,
                res.elapsed_ms,
            )
            .map_err(history_error)?;
        Ok::<_, ApiError>(res)
    })
    .await
    .map_err(internal)??;
    Ok(Json(res))
}

#[derive(Deserialize)]
struct CloseProcsReq {
    names: Vec<String>,
}

async fn cleaner_close_procs(Json(req): Json<CloseProcsReq>) -> ApiResult<serde_json::Value> {
    let closed = tokio::task::spawn_blocking(move || cleaner::close_processes(&req.names))
        .await
        .map_err(internal)?;
    Ok(Json(serde_json::json!({ "closed": closed })))
}

async fn deep_clean_scan(
    State(state): State<AppState>,
    Extension(deep_selection): Extension<DeepSelection>,
) -> ApiResult<deep_clean::DeepCleanReport> {
    let mut previous = deep_selection.lock_owned().await;
    let report = tokio::task::spawn_blocking(move || {
        let snap = state.try_snapshot().map_err(internal)?;
        let (report, session) =
            deep_clean::scan_deep_clean(&snap.exclusions, &snap.workspace_roots);
        *previous = session;
        state.record_scan().map_err(internal)?;
        Ok::<_, ApiError>(report)
    })
    .await
    .map_err(internal)??;
    Ok(Json(report))
}

#[derive(Deserialize)]
struct DeepCleanReq {
    item_ids: Vec<String>,
}

async fn deep_clean_run(
    State(state): State<AppState>,
    Extension(deep_selection): Extension<DeepSelection>,
    Json(req): Json<DeepCleanReq>,
) -> ApiResult<deep_clean::DeepCleanResult> {
    let mut scan = deep_selection.lock_owned().await;
    let res = tokio::task::spawn_blocking(move || {
        let exclusions = state.try_snapshot().map_err(internal)?.exclusions;
        let report = scan
            .clean(&req.item_ids, &exclusions)
            .map_err(|e| err_resp(StatusCode::BAD_REQUEST, e))?;
        *scan = deep_clean::DeepCleanSession::default();
        state
            .record_clean(
                "deep-clean",
                report.bytes_freed,
                report.files_deleted,
                report.elapsed_ms,
            )
            .map_err(history_error)?;
        Ok::<_, ApiError>(report)
    })
    .await
    .map_err(internal)??;
    Ok(Json(res))
}

async fn perf_scan(State(state): State<AppState>) -> ApiResult<performance::PerformanceScanReport> {
    let st = state.clone();
    let res = tokio::task::spawn_blocking(move || performance::scan_performance(&st))
        .await
        .map_err(internal)?;
    res.map(Json).map_err(internal)
}

#[derive(Deserialize)]
struct IdReq {
    id: String,
}

async fn perf_sleep(
    State(state): State<AppState>,
    Json(req): Json<IdReq>,
) -> ApiResult<serde_json::Value> {
    let st = state.clone();
    let res = tokio::task::spawn_blocking(move || performance::sleep_app(&req.id, &st))
        .await
        .map_err(internal)?;
    match res {
        Ok(msg) => Ok(Json(serde_json::json!({ "ok": true, "message": msg }))),
        Err(e) => Err(err_resp(StatusCode::BAD_REQUEST, e)),
    }
}

async fn perf_wake(
    State(state): State<AppState>,
    Json(req): Json<IdReq>,
) -> ApiResult<serde_json::Value> {
    let st = state.clone();
    let res = tokio::task::spawn_blocking(move || performance::wake_app(&req.id, &st))
        .await
        .map_err(internal)?;
    match res {
        Ok(msg) => Ok(Json(serde_json::json!({ "ok": true, "message": msg }))),
        Err(e) => Err(err_resp(StatusCode::BAD_REQUEST, e)),
    }
}

async fn perf_revert_all(State(state): State<AppState>) -> ApiResult<serde_json::Value> {
    let st = state.clone();
    let res = tokio::task::spawn_blocking(move || performance::revert_all(&st))
        .await
        .map_err(internal)?;
    match res {
        Ok(count) => Ok(Json(serde_json::json!({ "ok": true, "restored": count }))),
        Err(e) => Err(err_resp(StatusCode::BAD_REQUEST, e)),
    }
}

async fn startup_list() -> ApiResult<Vec<startup::StartupItem>> {
    let items = tokio::task::spawn_blocking(startup::list_startup_items)
        .await
        .map_err(internal)?;
    Ok(Json(items))
}

#[derive(Deserialize)]
struct StartupToggleReq {
    id: String,
    enable: bool,
}

async fn startup_toggle(Json(req): Json<StartupToggleReq>) -> ApiResult<serde_json::Value> {
    let res =
        tokio::task::spawn_blocking(move || startup::toggle_startup_item(&req.id, req.enable))
            .await
            .map_err(internal)?;
    match res {
        Ok(_) => Ok(Json(serde_json::json!({ "ok": true }))),
        Err(e) => Err(err_resp(StatusCode::BAD_REQUEST, e)),
    }
}

async fn startup_delete(Json(req): Json<IdReq>) -> ApiResult<serde_json::Value> {
    let res = tokio::task::spawn_blocking(move || startup::delete_startup_item(&req.id))
        .await
        .map_err(internal)?;
    match res {
        Ok(_) => Ok(Json(serde_json::json!({ "ok": true }))),
        Err(e) => Err(err_resp(StatusCode::BAD_REQUEST, e)),
    }
}

async fn updater_scan(State(state): State<AppState>) -> ApiResult<updater::UpdateScanReport> {
    let res = tokio::task::spawn_blocking(move || {
        let ignored = state.try_snapshot().map_err(internal)?.ignored_updates;
        Ok::<_, ApiError>(updater::scan_updates(&ignored))
    })
    .await
    .map_err(internal)??;
    Ok(Json(res))
}

#[derive(Deserialize)]
struct IdsReq {
    ids: Vec<String>,
}

async fn windows_update_settings() -> ApiResult<serde_json::Value> {
    let result = tokio::task::spawn_blocking(|| {
        use windows_sys::Win32::UI::{Shell::ShellExecuteW, WindowsAndMessaging::SW_SHOWNORMAL};
        let target: Vec<u16> = "ms-settings:windowsupdate"
            .encode_utf16()
            .chain(Some(0))
            .collect();
        unsafe {
            ShellExecuteW(
                std::ptr::null_mut(),
                std::ptr::null(),
                target.as_ptr(),
                std::ptr::null(),
                std::ptr::null(),
                SW_SHOWNORMAL,
            ) as isize
        }
    })
    .await
    .map_err(internal)?;
    if result <= 32 {
        return Err(internal(format!(
            "Windows no pudo abrir Configuración ({result})."
        )));
    }
    Ok(Json(serde_json::json!({"ok": true})))
}

async fn updater_upgrade(Json(req): Json<IdsReq>) -> ApiResult<Vec<updater::UpgradeItemResult>> {
    let res = tokio::task::spawn_blocking(move || updater::upgrade_apps(&req.ids))
        .await
        .map_err(internal)?;
    Ok(Json(res))
}

async fn updater_ignore(
    State(state): State<AppState>,
    Json(req): Json<IdReq>,
) -> ApiResult<serde_json::Value> {
    tokio::task::spawn_blocking(move || {
        state.try_update(|s| {
            if !s.ignored_updates.contains(&req.id) {
                s.ignored_updates.push(req.id);
            }
        })
    })
    .await
    .map_err(internal)?
    .map_err(internal)?;
    Ok(Json(serde_json::json!({ "ok": true })))
}

async fn updater_unignore(
    State(state): State<AppState>,
    Json(req): Json<IdReq>,
) -> ApiResult<serde_json::Value> {
    tokio::task::spawn_blocking(move || {
        state.try_update(|s| {
            s.ignored_updates.retain(|x| x != &req.id);
        })
    })
    .await
    .map_err(internal)?
    .map_err(internal)?;
    Ok(Json(serde_json::json!({ "ok": true })))
}

async fn uninstaller_list() -> ApiResult<Vec<uninstaller::InstalledApp>> {
    let apps = tokio::task::spawn_blocking(uninstaller::list_installed_apps)
        .await
        .map_err(internal)?;
    Ok(Json(apps))
}

#[derive(Deserialize)]
struct UninstallReq {
    id: String,
    silent: Option<bool>,
}

async fn uninstaller_run(Json(req): Json<UninstallReq>) -> ApiResult<serde_json::Value> {
    let silent = req.silent.unwrap_or(false);
    let res = tokio::task::spawn_blocking(move || uninstaller::uninstall_app(&req.id, silent))
        .await
        .map_err(internal)?;
    match res {
        Ok(msg) => Ok(Json(serde_json::json!({ "ok": true, "message": msg }))),
        Err(e) => Err(err_resp(StatusCode::BAD_REQUEST, e)),
    }
}

#[derive(Deserialize)]
struct LeftoversReq {
    install_location: String,
}

async fn uninstaller_leftovers(Json(req): Json<LeftoversReq>) -> ApiResult<Vec<String>> {
    Ok(Json(uninstaller::check_leftovers(&req.install_location)))
}

async fn disk_drives() -> ApiResult<Vec<disk_analyzer::DriveInfo>> {
    let drives = tokio::task::spawn_blocking(disk_analyzer::list_drives)
        .await
        .map_err(internal)?;
    Ok(Json(drives))
}

#[derive(Deserialize)]
struct DiskAnalyzeReq {
    root: String,
    max_depth: Option<usize>,
}

async fn disk_analyze(
    Extension(selection): Extension<ScanSelection>,
    Json(req): Json<DiskAnalyzeReq>,
) -> ApiResult<disk_analyzer::DiskAnalyzeReport> {
    let mut previous = selection.lock_owned().await;
    let res = tokio::task::spawn_blocking(move || {
        *previous = DiskSelection::default();
        let report = disk_analyzer::analyze_path(&req.root, req.max_depth)?;
        *previous = DiskSelection::analyzed(&report);
        Ok::<_, String>(report)
    })
    .await
    .map_err(internal)?;
    match res {
        Ok(rep) => Ok(Json(rep)),
        Err(e) => Err(err_resp(StatusCode::BAD_REQUEST, e)),
    }
}

#[derive(Deserialize)]
struct DuplicatesReq {
    root: String,
    min_size_bytes: Option<u64>,
    ignore_hidden: Option<bool>,
}

async fn disk_duplicates(
    Extension(selection): Extension<ScanSelection>,
    Json(req): Json<DuplicatesReq>,
) -> ApiResult<disk_analyzer::DuplicateReport> {
    let min_bytes = req.min_size_bytes.unwrap_or(1024);
    let ignore_hidden = req.ignore_hidden.unwrap_or(true);
    let mut previous = selection.lock_owned().await;
    let res = tokio::task::spawn_blocking(move || {
        *previous = DiskSelection::default();
        let report = disk_analyzer::find_duplicates(&req.root, min_bytes, ignore_hidden)?;
        *previous = DiskSelection::duplicates(&report);
        Ok::<_, String>(report)
    })
    .await
    .map_err(internal)?;
    match res {
        Ok(rep) => Ok(Json(rep)),
        Err(e) => Err(err_resp(StatusCode::BAD_REQUEST, e)),
    }
}

#[derive(Deserialize)]
struct DeleteFilesReq {
    paths: Vec<String>,
    use_recycle_bin: Option<bool>,
}

async fn disk_delete_files(
    State(state): State<AppState>,
    Extension(selection): Extension<ScanSelection>,
    Json(req): Json<DeleteFilesReq>,
) -> ApiResult<disk_analyzer::DeleteFilesReport> {
    let recycle = req.use_recycle_bin.unwrap_or(true);
    let mut scan = selection.lock_owned().await;
    let res = tokio::task::spawn_blocking(move || {
        let exclusions = state.try_snapshot().map_err(internal)?.exclusions;
        let report = scan
            .delete(&req.paths, recycle, &exclusions)
            .map_err(|e| err_resp(StatusCode::BAD_REQUEST, e))?;
        *scan = DiskSelection::default();
        if !recycle && report.deleted_count > 0 {
            state
                .record_clean(
                    "disk-analyzer",
                    report.bytes_freed,
                    report.deleted_count as u64,
                    0,
                )
                .map_err(history_error)?;
        }
        Ok::<_, ApiError>(report)
    })
    .await
    .map_err(internal)??;
    Ok(Json(res))
}

async fn registry_scan() -> ApiResult<Vec<registry::RegistryIssue>> {
    let issues = tokio::task::spawn_blocking(registry::scan_registry_issues)
        .await
        .map_err(internal)?;
    Ok(Json(issues))
}

#[derive(Deserialize)]
struct RegistryFixReq {
    issue_ids: Vec<String>,
}

async fn registry_fix(Json(req): Json<RegistryFixReq>) -> ApiResult<registry::RegistryFixReport> {
    let res = tokio::task::spawn_blocking(move || registry::fix_registry_issues(&req.issue_ids))
        .await
        .map_err(internal)?;
    match res {
        Ok(rep) => Ok(Json(rep)),
        Err(e) => Err(err_resp(StatusCode::BAD_REQUEST, e)),
    }
}

async fn schedules_list() -> ApiResult<Vec<scheduler::ScheduledTaskInfo>> {
    let list = tokio::task::spawn_blocking(scheduler::list_schedules)
        .await
        .map_err(internal)?;
    list.map(Json).map_err(internal)
}

async fn schedules_create(
    Json(req): Json<scheduler::CreateScheduleRequest>,
) -> ApiResult<serde_json::Value> {
    let res = tokio::task::spawn_blocking(move || scheduler::create_schedule(&req))
        .await
        .map_err(internal)?;
    match res {
        Ok(name) => Ok(Json(serde_json::json!({ "ok": true, "name": name }))),
        Err(e) => Err(err_resp(StatusCode::BAD_REQUEST, e)),
    }
}

#[derive(Deserialize)]
struct ScheduleDeleteReq {
    name: String,
}

async fn schedules_delete(Json(req): Json<ScheduleDeleteReq>) -> ApiResult<serde_json::Value> {
    let res = tokio::task::spawn_blocking(move || scheduler::delete_schedule(&req.name))
        .await
        .map_err(internal)?;
    match res {
        Ok(_) => Ok(Json(serde_json::json!({ "ok": true }))),
        Err(e) => Err(err_resp(StatusCode::BAD_REQUEST, e)),
    }
}

pub fn build_router(state: AppState, address: SocketAddr, key: String) -> Router {
    build_router_with_shutdown(state, address, key, Arc::new(|| {}))
}

pub fn build_router_with_shutdown(
    state: AppState,
    address: SocketAddr,
    key: String,
    shutdown: ShutdownHook,
) -> Router {
    Router::new()
        .route("/", get(get_index))
        .route("/styles.css", get(get_styles))
        .route("/app.js", get(get_app_js))
        .route("/favicon.svg", get(get_favicon))
        .route("/api/system-info", get(system_info))
        .route("/api/state", get(get_state))
        .route("/api/settings/theme", post(set_theme))
        .route("/api/settings/exclusions", post(set_exclusions))
        .route("/api/settings/workspaces", post(set_workspaces))
        .route("/api/settings/auto-update", post(set_auto_update))
        .route("/api/app-update/check", get(app_update_check))
        .route("/api/app-update/install", post(app_update_install))
        .route(
            "/api/app-update/open-release",
            post(app_update_open_release),
        )
        .route("/api/health-check/scan", get(health_check_scan))
        .route("/api/health-check/fix", post(health_check_fix))
        .route("/api/cleaner/rules", get(cleaner_rules))
        .route("/api/cleaner/analyze", post(cleaner_analyze))
        .route("/api/cleaner/clean", post(cleaner_clean))
        .route("/api/cleaner/close-processes", post(cleaner_close_procs))
        .route("/api/deep-clean/scan", get(deep_clean_scan))
        .route("/api/deep-clean/clean", post(deep_clean_run))
        .route("/api/performance/scan", get(perf_scan))
        .route("/api/performance/sleep", post(perf_sleep))
        .route("/api/performance/wake", post(perf_wake))
        .route("/api/performance/revert-all", post(perf_revert_all))
        .route("/api/startup/list", get(startup_list))
        .route("/api/startup/toggle", post(startup_toggle))
        .route("/api/startup/delete", post(startup_delete))
        .route("/api/updater/scan", get(updater_scan))
        .route("/api/updater/upgrade", post(updater_upgrade))
        .route(
            "/api/updater/windows-settings",
            post(windows_update_settings),
        )
        .route("/api/updater/ignore", post(updater_ignore))
        .route("/api/updater/unignore", post(updater_unignore))
        .route("/api/uninstaller/list", get(uninstaller_list))
        .route("/api/uninstaller/uninstall", post(uninstaller_run))
        .route("/api/uninstaller/leftovers", post(uninstaller_leftovers))
        .route("/api/disk/drives", get(disk_drives))
        .route("/api/disk/analyze", post(disk_analyze))
        .route("/api/disk/duplicates", post(disk_duplicates))
        .route("/api/disk/delete-files", post(disk_delete_files))
        .route("/api/registry/scan", get(registry_scan))
        .route("/api/registry/fix", post(registry_fix))
        .route("/api/schedules/list", get(schedules_list))
        .route("/api/schedules/create", post(schedules_create))
        .route("/api/schedules/delete", post(schedules_delete))
        .layer(Extension(ScanSelection::default()))
        .layer(Extension(DeepSelection::default()))
        .layer(Extension(shutdown))
        .layer(axum::middleware::from_fn_with_state(
            WindowSession::new(address, key),
            guard,
        ))
        .with_state(state)
}
