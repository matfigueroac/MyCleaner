use crate::engine::startup;
use crate::state::{AppState, SleptAppRecord};
use chrono::Utc;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::sync::Mutex;
use sysinfo::{ProcessesToUpdate, System};

static STARTUP_CHANGES: Mutex<()> = Mutex::new(());

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PerformanceApp {
    pub id: String,
    pub name: String,
    pub process_name: String,
    pub startup_id: Option<String>,
    pub memory_bytes: u64,
    pub cpu_percent: f32,
    pub running: bool,
    pub asleep: bool,
    pub can_toggle: bool,
    pub requires_admin: bool,
    pub missing: bool,
    pub other_active_entries: usize,
    pub impact_score: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PerformanceScanReport {
    pub apps: Vec<PerformanceApp>,
    pub total_background_ram: u64,
    pub asleep_count: usize,
    pub restorable_count: usize,
}

fn is_critical_system_process(name: &str) -> bool {
    let low = name.to_lowercase();
    matches!(
        low.as_str(),
        "system"
            | "system idle process"
            | "registry"
            | "smss.exe"
            | "csrss.exe"
            | "wininit.exe"
            | "services.exe"
            | "lsass.exe"
            | "svchost.exe"
            | "explorer.exe"
            | "dwm.exe"
            | "fontdrvhost.exe"
            | "sihost.exe"
            | "taskhostw.exe"
            | "ctfmon.exe"
            | "conhost.exe"
            | "audiodg.exe"
            | "spoolsv.exe"
            | "searchindexer.exe"
            | "msmpeng.exe"
            | "securityhealthservice.exe"
            | "mycleaner.exe"
    )
}

pub fn scan_performance(state: &AppState) -> Result<PerformanceScanReport, String> {
    let mut sys = System::new();
    sys.refresh_processes(ProcessesToUpdate::All, true);
    std::thread::sleep(sysinfo::MINIMUM_CPU_UPDATE_INTERVAL);
    sys.refresh_processes(ProcessesToUpdate::All, true);
    let cpu_count = std::thread::available_parallelism().map_or(1, |v| v.get()) as f32;

    let startups = startup::list_startup_items();
    let snap = state.try_snapshot().map_err(|e| e.to_string())?;

    let mut by_exe: HashMap<String, (u64, f32)> = HashMap::new();
    for proc_ in sys.processes().values() {
        let exe = proc_.name().to_string_lossy().to_string();
        if is_critical_system_process(&exe) {
            continue;
        }
        let key = exe.to_lowercase();
        let entry = by_exe.entry(key).or_insert((0, 0.0));
        entry.0 += proc_.memory();
        entry.1 += proc_.cpu_usage() / cpu_count;
    }

    let mut apps: Vec<PerformanceApp> = Vec::new();
    let mut seen_ids = std::collections::HashSet::new();
    let mut total_background_ram = 0;

    let mut active_by_exe: HashMap<String, usize> = HashMap::new();
    for st in startups
        .iter()
        .filter(|st| st.enabled && !st.executable.is_empty())
    {
        *active_by_exe
            .entry(st.executable.to_lowercase())
            .or_default() += 1;
    }
    for st in startups {
        let exe_low = st.executable.to_lowercase();
        if is_critical_system_process(&exe_low) || !st.can_toggle {
            continue;
        }
        let process = by_exe.get(&exe_low).copied();
        let (mem, cpu) = process.unwrap_or((0, 0.0));
        let managed = snap
            .slept_apps
            .iter()
            .any(|a| a.startup_id.as_deref() == Some(st.id.as_str()));
        let other_active_entries = active_by_exe
            .get(&exe_low)
            .copied()
            .unwrap_or(0)
            .saturating_sub(usize::from(st.enabled));

        let impact = if mem > 200 * 1024 * 1024 || st.impact == "High" {
            "High"
        } else if mem > 60 * 1024 * 1024 || st.impact == "Medium" {
            "Medium"
        } else {
            "Low"
        };

        if seen_ids.insert(exe_low) {
            total_background_ram += mem;
        }
        apps.push(PerformanceApp {
            id: st.id.clone(),
            name: st.name,
            process_name: st.executable,
            startup_id: Some(st.id),
            memory_bytes: mem,
            cpu_percent: cpu,
            running: process.is_some(),
            asleep: !st.enabled,
            can_toggle: st.enabled || managed,
            requires_admin: st.requires_admin,
            missing: false,
            other_active_entries,
            impact_score: impact.to_string(),
        });
    }

    let restorable_count = apps.iter().filter(|a| a.asleep && a.can_toggle).count();
    for slept in &snap.slept_apps {
        if !apps.iter().any(|a| a.startup_id == slept.startup_id) {
            apps.push(PerformanceApp {
                id: slept.id.clone(),
                name: slept.name.clone(),
                process_name: slept.process_name.clone().unwrap_or_default(),
                startup_id: slept.startup_id.clone(),
                memory_bytes: 0,
                cpu_percent: 0.0,
                running: false,
                asleep: false,
                can_toggle: false,
                requires_admin: false,
                missing: true,
                other_active_entries: 0,
                impact_score: "Medium".to_string(),
            });
        }
    }

    apps.sort_by_key(|a| std::cmp::Reverse(a.memory_bytes));
    let asleep_count = apps.iter().filter(|a| a.asleep).count();

    Ok(PerformanceScanReport {
        apps,
        total_background_ram,
        asleep_count,
        restorable_count,
    })
}

pub fn sleep_app(id: &str, state: &AppState) -> Result<String, String> {
    let _guard = STARTUP_CHANGES
        .lock()
        .map_err(|_| "No se pudo bloquear el cambio de inicio.")?;
    let target = startup::list_startup_items()
        .into_iter()
        .find(|a| a.id == id)
        .ok_or_else(|| format!("No se encontró la aplicación: {id}"))?;

    if !target.can_toggle || is_critical_system_process(&target.executable) {
        return Err("Esta entrada no admite pausa desde Rendimiento.".into());
    }
    if !target.enabled {
        return Err("El inicio de esta aplicación ya está desactivado.".into());
    }
    // Persist the restoration record before disabling the entry.
    state
        .try_update(|s| {
            if !s.slept_apps.iter().any(|a| a.id == target.id) {
                s.slept_apps.push(SleptAppRecord {
                    id: target.id.clone(),
                    name: target.name.clone(),
                    process_name: Some(target.executable.clone()),
                    startup_id: Some(target.id.clone()),
                    slept_at: Utc::now(),
                });
            }
        })
        .map_err(|e| format!("No se pudo guardar el estado: {e}"))?;
    if let Err(err) = startup::toggle_startup_item(&target.id, false) {
        state
            .try_update(|s| s.slept_apps.retain(|a| a.id != target.id))
            .map_err(|e| format!("{err}. No se pudo descartar el registro pendiente: {e}"))?;
        return Err(err);
    }

    Ok(format!("Inicio automático de {} pausado.", target.name))
}

pub fn wake_app(id: &str, state: &AppState) -> Result<String, String> {
    let _guard = STARTUP_CHANGES
        .lock()
        .map_err(|_| "No se pudo bloquear el cambio de inicio.")?;
    restore_app(id, state)
}

fn restore_app(id: &str, state: &AppState) -> Result<String, String> {
    let snap = state.try_snapshot().map_err(|e| e.to_string())?;
    let rec = snap.slept_apps.iter().find(|a| a.id == id).cloned();

    let rec = rec.ok_or("Esta entrada no fue pausada por MyCleaner.")?;
    let sid = rec
        .startup_id
        .as_deref()
        .ok_or("Entrada de inicio no disponible")?;
    let was_enabled = startup::list_startup_items()
        .iter()
        .find(|s| s.id == sid)
        .ok_or("La entrada de inicio ya no está disponible.")?
        .enabled;
    startup::toggle_startup_item(sid, true)?;

    if let Err(err) = state.try_update(|s| {
        s.slept_apps.retain(|a| a.id != id);
    }) {
        if !was_enabled {
            startup::toggle_startup_item(sid, false).map_err(|e| {
                format!("Error al guardar: {err}. Tampoco se pudo revertir el cambio: {e}")
            })?;
        }
        return Err(format!("No se pudo guardar el cambio: {err}"));
    }

    Ok("Inicio automático restaurado.".to_string())
}

pub fn revert_all(state: &AppState) -> Result<usize, String> {
    let _guard = STARTUP_CHANGES
        .lock()
        .map_err(|_| "No se pudo bloquear el cambio de inicio.")?;
    let snap = state.try_snapshot().map_err(|e| e.to_string())?;
    let startups = startup::list_startup_items();
    let mut restored = 0;
    for record in snap.slept_apps {
        if startups.iter().any(|entry| {
            !entry.enabled
                && entry.can_toggle
                && !is_critical_system_process(&entry.executable)
                && record.startup_id.as_deref() == Some(entry.id.as_str())
        }) {
            restore_app(&record.id, state)
                .map_err(|err| format!("Se restauraron {restored} entradas. {err}"))?;
            restored += 1;
        }
    }
    Ok(restored)
}
