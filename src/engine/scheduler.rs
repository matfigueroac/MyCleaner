use serde::{Deserialize, Serialize};
use std::os::windows::process::CommandExt;
use std::process::Command;

fn decode_windows_console(bytes: &[u8]) -> String {
    if bytes.is_empty() {
        return String::new();
    }
    if let Ok(utf8) = std::str::from_utf8(bytes) {
        return utf8.to_string();
    }
    use windows_sys::Win32::Globalization::{MultiByteToWideChar, CP_OEMCP};
    let len = unsafe {
        MultiByteToWideChar(
            CP_OEMCP,
            0,
            bytes.as_ptr(),
            bytes.len() as i32,
            std::ptr::null_mut(),
            0,
        )
    };
    if len <= 0 {
        return String::from_utf8_lossy(bytes).into_owned();
    }
    let mut wide = vec![0u16; len as usize];
    let written = unsafe {
        MultiByteToWideChar(
            CP_OEMCP,
            0,
            bytes.as_ptr(),
            bytes.len() as i32,
            wide.as_mut_ptr(),
            len,
        )
    };
    if written <= 0 {
        return String::from_utf8_lossy(bytes).into_owned();
    }
    String::from_utf16_lossy(&wide[..written as usize])
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ScheduledTaskInfo {
    pub name: String,
    pub next_run: String,
    pub status: String,
    pub schedule_type: String,
    pub task_to_run: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CreateScheduleRequest {
    pub name: String,
    pub frequency: String,   // "DAILY" | "WEEKLY" | "ONSTART" | "ONLOGON"
    pub time: String,        // "HH:MM"
    pub day: Option<String>, // "MON".."SUN"
    pub clean_mode: String,  // "health-check" | "custom-clean"
}

fn parse_csv_row(line: &str) -> Vec<String> {
    let mut cols = Vec::new();
    let mut cur = String::new();
    let mut in_quotes = false;
    let mut chars = line.chars().peekable();

    while let Some(c) = chars.next() {
        if c == '"' {
            if in_quotes && chars.peek() == Some(&'"') {
                cur.push('"');
                chars.next();
            } else {
                in_quotes = !in_quotes;
            }
        } else if c == ',' && !in_quotes {
            cols.push(cur.clone());
            cur.clear();
        } else {
            cur.push(c);
        }
    }
    cols.push(cur);
    cols
}

pub fn list_schedules() -> Result<Vec<ScheduledTaskInfo>, String> {
    let output = Command::new("schtasks")
        .creation_flags(0x08000000)
        .args(["/query", "/fo", "CSV", "/v"])
        .output();

    let out = output.map_err(|e| format!("No se pudo consultar el programador de Windows: {e}"))?;
    if !out.status.success() {
        return Err(format!(
            "El programador de Windows devolvió {}: {}",
            out.status,
            decode_windows_console(&out.stderr).trim()
        ));
    }
    let text = decode_windows_console(&out.stdout);
    let mut lines = text.lines();
    let Some(header_line) = lines.next() else {
        return Ok(Vec::new());
    };
    let headers = parse_csv_row(header_line);
    let idx = |name: &str| headers.iter().position(|h| h.eq_ignore_ascii_case(name));

    let i_name = idx("TaskName").unwrap_or(1);
    let i_next = idx("Next Run Time").unwrap_or(2);
    let i_status = idx("Status").unwrap_or(3);
    let i_run = idx("Task To Run").unwrap_or(8);
    let i_type = idx("Schedule Type").unwrap_or(18);

    let mut tasks = Vec::new();
    for line in lines {
        if line.trim().is_empty() {
            continue;
        }
        let cols = parse_csv_row(line);
        let raw_name = cols.get(i_name).cloned().unwrap_or_default();
        let short_name = raw_name.trim_start_matches('\\').to_string();
        if !short_name.starts_with("MyCleaner_") {
            continue;
        }
        if tasks
            .iter()
            .any(|t: &ScheduledTaskInfo| t.name == short_name)
        {
            continue;
        }
        tasks.push(ScheduledTaskInfo {
            name: short_name,
            next_run: cols.get(i_next).cloned().unwrap_or_default(),
            status: cols.get(i_status).cloned().unwrap_or_default(),
            schedule_type: cols.get(i_type).cloned().unwrap_or_default(),
            task_to_run: cols.get(i_run).cloned().unwrap_or_default(),
        });
    }
    Ok(tasks)
}

fn task_name(name: &str) -> Result<String, String> {
    let short = name
        .trim()
        .strip_prefix("MyCleaner_")
        .unwrap_or(name.trim());
    if short.is_empty()
        || short.len() > 90
        || !short
            .chars()
            .all(|c| c.is_alphanumeric() || matches!(c, ' ' | '_' | '-'))
    {
        return Err(
            "Escribe un nombre de hasta 90 caracteres, con letras, números, espacios o guiones."
                .into(),
        );
    }
    Ok(format!("MyCleaner_{short}"))
}

pub fn create_schedule(req: &CreateScheduleRequest) -> Result<String, String> {
    let current_exe =
        std::env::current_exe().map_err(|e| format!("No se pudo localizar MyCleaner: {e}"))?;
    let exe = current_exe
        .parent()
        .map(|p| p.join("mycleaner.exe"))
        .filter(|p| p.exists())
        .unwrap_or(current_exe);
    let task_name = task_name(&req.name)?;
    let mode = match req.clean_mode.as_str() {
        m @ ("custom-clean" | "health-check") => m,
        _ => return Err("Elige un modo de limpieza válido.".into()),
    };
    let task_cmd = format!("\"{}\" clean --mode {} --quiet", exe.display(), mode);

    let mut args = vec![
        "/create".into(),
        "/tn".into(),
        task_name.clone(),
        "/tr".into(),
        task_cmd,
    ];
    args.extend(trigger_arguments(req)?);
    let out = Command::new("schtasks")
        .creation_flags(0x08000000)
        .args(&args)
        .output()
        .map_err(|e| format!("No se pudo ejecutar el programador: {e}"))?;
    if out.status.success() {
        Ok(task_name)
    } else {
        let err = decode_windows_console(&out.stderr);
        let stdout = decode_windows_console(&out.stdout);
        Err(format!(
            "No se pudo crear la tarea: {} {}",
            stdout.trim(),
            err.trim()
        ))
    }
}

fn trigger_arguments(req: &CreateScheduleRequest) -> Result<Vec<String>, String> {
    let frequency = req.frequency.to_uppercase();
    let freq = match frequency.as_str() {
        "DAILY" => "DAILY",
        "WEEKLY" | "BIWEEKLY" => "WEEKLY",
        "ONSTART" => "ONSTART",
        "ONLOGON" => "ONLOGON",
        _ => return Err("La frecuencia de programación no es válida.".into()),
    };

    let mut args = vec!["/sc".to_string(), freq.to_string()];

    if freq == "DAILY" || freq == "WEEKLY" {
        if req.time.len() != 5 || chrono::NaiveTime::parse_from_str(&req.time, "%H:%M").is_err() {
            return Err("Indica la hora en formato HH:MM.".into());
        }
        args.push("/st".to_string());
        args.push(req.time.clone());
    }
    if freq == "WEEKLY" {
        if frequency == "BIWEEKLY" {
            args.extend(["/mo".to_string(), "2".to_string()]);
        }
        let day = req.day.as_deref().unwrap_or("MON").to_ascii_uppercase();
        if !["MON", "TUE", "WED", "THU", "FRI", "SAT", "SUN"].contains(&day.as_str()) {
            return Err("Elige un día de la semana válido.".into());
        }
        args.extend(["/d".to_string(), day]);
    }

    Ok(args)
}

pub fn delete_schedule(name: &str) -> Result<(), String> {
    if task_name(name)?.as_str() != name {
        return Err("La tarea no pertenece a MyCleaner.".to_string());
    }
    let out = Command::new("schtasks")
        .creation_flags(0x08000000)
        .args(["/delete", "/tn", name, "/f"])
        .output()
        .map_err(|e| format!("No se pudo ejecutar el programador: {e}"))?;
    if out.status.success() {
        Ok(())
    } else {
        let err = decode_windows_console(&out.stderr);
        Err(format!("No se pudo quitar la tarea: {}", err.trim()))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn biweekly_trigger_keeps_the_selected_day_and_time() {
        let req = CreateScheduleRequest {
            name: "Prueba".into(),
            frequency: "BIWEEKLY".into(),
            time: "11:40".into(),
            day: Some("FRI".into()),
            clean_mode: "health-check".into(),
        };
        assert_eq!(
            trigger_arguments(&req).unwrap(),
            ["/sc", "WEEKLY", "/st", "11:40", "/mo", "2", "/d", "FRI"]
        );
        assert!(trigger_arguments(&CreateScheduleRequest {
            time: "29:70".into(),
            ..req
        })
        .is_err());
    }
    #[test]
    fn task_names_do_not_collapse_distinct_inputs() {
        assert_eq!(task_name("Semanal 1").unwrap(), "MyCleaner_Semanal 1");
        assert!(task_name("Semanal/1").is_err());
        assert!(task_name(r"MyCleaner_a\b").is_err());
        assert!(task_name("MyCleaner_").is_err());
    }
}
