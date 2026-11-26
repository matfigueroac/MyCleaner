use serde::{Deserialize, Serialize};
use std::collections::HashSet;
use std::os::windows::process::CommandExt;
use std::process::Command;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct OutdatedApp {
    pub name: String,
    pub id: String,
    pub current_version: String,
    pub available_version: String,
    pub source: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct UpdateScanReport {
    pub apps: Vec<OutdatedApp>,
    pub winget_available: bool,
    pub note: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct UpgradeItemResult {
    pub id: String,
    pub success: bool,
    pub message: String,
}

fn valid_package_id(id: &str) -> bool {
    !id.is_empty()
        && !id.starts_with('-')
        && !id.contains("...")
        && id
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b".-_+".contains(&b))
}

pub fn parse_winget_output(raw: &str, ignored_ids: &[String]) -> Vec<OutdatedApp> {
    let ignored: HashSet<String> = ignored_ids.iter().map(|s| s.to_lowercase()).collect();
    let mut out = Vec::new();
    let mut columns = Vec::new();
    let mut previous = "";
    let mut seen = HashSet::new();
    for line in raw.lines() {
        let line = line.rsplit('\r').next().unwrap_or_default();
        let trimmed = line.trim();
        if trimmed.len() >= 10 && trimmed.bytes().all(|b| b == b'-') {
            // WinGet localizes column names. The table retains its column order.
            columns.clear();
            let mut in_word = false;
            for (column, character) in previous.chars().enumerate() {
                if !character.is_whitespace() && !in_word {
                    columns.push(column);
                }
                in_word = !character.is_whitespace();
            }
            if !(4..=5).contains(&columns.len()) {
                columns.clear();
            }
        } else if !columns.is_empty() {
            if trimmed.is_empty() {
                columns.clear();
            } else {
                let row: Vec<char> = line.chars().collect();
                let field = |i: usize| -> String {
                    let start = columns.get(i).copied().unwrap_or(row.len()).min(row.len());
                    let end = columns
                        .get(i + 1)
                        .copied()
                        .unwrap_or(row.len())
                        .min(row.len());
                    row[start..end].iter().collect::<String>().trim().to_owned()
                };
                let name = field(0);
                let id = field(1);
                let current_version = field(2);
                let available_version = field(3);
                if !name.is_empty()
                    && valid_package_id(&id)
                    && !current_version.is_empty()
                    && !available_version.is_empty()
                    && !available_version.contains(char::is_whitespace)
                    && !ignored.contains(&id.to_lowercase())
                    && seen.insert(id.to_lowercase())
                {
                    out.push(OutdatedApp {
                        name,
                        id,
                        current_version,
                        available_version,
                        source: field(4),
                    });
                }
            }
        }
        previous = line;
    }
    out
}

pub fn scan_updates(ignored_ids: &[String]) -> UpdateScanReport {
    let output = Command::new("winget")
        .creation_flags(0x08000000)
        .args(["upgrade", "--include-unknown", "--disable-interactivity"])
        .output();

    match output {
        Ok(out) => {
            let stdout = String::from_utf8_lossy(&out.stdout).to_string();
            let apps = parse_winget_output(&stdout, ignored_ids);
            let note = if !out.status.success()
                && out.status.code().map(|c| c as u32) != Some(0x8A15002B)
            {
                let stderr = String::from_utf8_lossy(&out.stderr);
                let detail = stderr
                    .lines()
                    .chain(stdout.lines())
                    .map(str::trim)
                    .rfind(|s| !s.is_empty())
                    .unwrap_or("WinGet no entregó más información.");
                Some(format!(
                    "No se pudo completar la consulta de WinGet ({}). {detail}",
                    out.status
                ))
            } else {
                None
            };
            UpdateScanReport {
                apps,
                winget_available: true,
                note,
            }
        }
        Err(e) => UpdateScanReport {
            apps: Vec::new(),
            winget_available: false,
            note: Some(format!("WinGet no está disponible: {e}")),
        },
    }
}

pub fn upgrade_apps(ids: &[String]) -> Vec<UpgradeItemResult> {
    let mut results = Vec::new();
    for id in ids {
        if !valid_package_id(id) {
            results.push(UpgradeItemResult {
                id: id.clone(),
                success: false,
                message: "Identificador de paquete no válido.".into(),
            });
            continue;
        }
        let output = Command::new("winget")
            .creation_flags(0x08000000)
            .args([
                "upgrade",
                "--id",
                id,
                "--exact",
                "--silent",
                "--accept-package-agreements",
                "--accept-source-agreements",
                "--disable-interactivity",
            ])
            .output();

        match output {
            Ok(out) => {
                let ok = out.status.success();
                let msg = if ok {
                    "Actualización completada".to_string()
                } else {
                    let err = String::from_utf8_lossy(&out.stderr);
                    let std_out = String::from_utf8_lossy(&out.stdout);
                    let combined = format!("{std_out} {err}").trim().to_string();
                    if combined.is_empty() {
                        format!("WinGet terminó con {}", out.status)
                    } else {
                        combined
                            .lines()
                            .last()
                            .unwrap_or("No se pudo actualizar")
                            .to_string()
                    }
                };
                results.push(UpgradeItemResult {
                    id: id.clone(),
                    success: ok,
                    message: msg,
                });
            }
            Err(e) => results.push(UpgradeItemResult {
                id: id.clone(),
                success: false,
                message: format!("No se pudo ejecutar WinGet: {e}"),
            }),
        }
    }
    results
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_spanish_unicode_table_without_footer_rows() {
        let header = format!(
            "{:<20}{:<18}{:<11}{:<13}{}",
            "Nombre", "Id", "Versión", "Disponible", "Origen"
        );
        let row = format!(
            "{:<20}{:<18}{:<11}{:<13}{}",
            "Edición Ñandú", "Example.App", "1.0", "2.0", "winget"
        );
        let data = format!("{header}\n-----------------------------------------------------------------------\n{row}\n1 actualizaciones disponibles.\n");
        let apps = parse_winget_output(&data, &[]);
        assert_eq!(apps.len(), 1);
        assert_eq!(
            (&apps[0].name, &apps[0].id, &apps[0].available_version),
            (
                &"Edición Ñandú".into(),
                &"Example.App".into(),
                &"2.0".into()
            )
        );
    }

    #[test]
    fn test_parse_winget_output() {
        let sample = "\
Name                          Id                          Version      Available    Source
------------------------------------------------------------------------------------------
Mozilla Firefox (x64 en-US)   Mozilla.Firefox             131.0        132.0.1      winget
7-Zip 24.08 (x64)             7zip.7zip                   24.08        24.09        winget
Visual Studio Code            Microsoft.VisualStudioCode  1.94.0       1.95.2       winget
3 upgrades available.
";
        let ignored = vec!["7zip.7zip".to_string()];
        let parsed = parse_winget_output(sample, &ignored);
        assert_eq!(parsed.len(), 2);
        assert_eq!(parsed[0].id, "Mozilla.Firefox");
        assert_eq!(parsed[0].current_version, "131.0");
        assert_eq!(parsed[0].available_version, "132.0.1");
        assert_eq!(parsed[1].id, "Microsoft.VisualStudioCode");
    }
}
