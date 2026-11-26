use clap::{Parser, Subcommand};
use mycleaner::engine::{
    cleaner, deep_clean, disk_analyzer, health_check, self_update, startup, updater,
};
use mycleaner::format_bytes;
use mycleaner::state::AppState;

#[derive(Parser)]
#[command(
    name = "mycleaner-cli",
    version,
    about = "MyCleaner CLI — Lightning-fast, zero-ad Windows system cleaner & optimizer"
)]
struct Cli {
    #[command(subcommand)]
    command: Commands,
}

#[derive(Subcommand)]
enum Commands {
    /// Run a read-only dry-run Custom Clean scan
    Scan {
        /// Output full JSON report
        #[arg(long)]
        json: bool,
    },
    /// Run a read-only dry-run Deep Clean discovery scan
    DeepScan {
        /// Output full JSON report
        #[arg(long)]
        json: bool,
    },
    /// Run headless cleaning
    Clean {
        /// Cleaning mode: health-check or custom-clean
        #[arg(long, default_value = "health-check", value_parser = ["health-check", "custom-clean"])]
        mode: String,
        /// Suppress stdout summary
        #[arg(long)]
        quiet: bool,
    },
    /// Find duplicate files using 3-stage BLAKE3 hashing
    Duplicates {
        /// Root folder to scan
        path: String,
        /// Minimum file size in MB
        #[arg(long, default_value_t = 1)]
        min_mb: u64,
    },
    /// List Windows startup entries
    Startup,
    /// Check outdated apps via winget
    Updates,
    /// Check if a newer release of MyCleaner is available on GitHub
    CheckUpdate,
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let cli = Cli::parse();
    let state = AppState::try_load()?;

    match cli.command {
        Commands::Scan { json } => {
            let exclusions = state.try_snapshot()?.exclusions;
            let report = cleaner::analyze_rules(None, &exclusions);
            state.record_scan()?;
            if json {
                println!("{}", serde_json::to_string_pretty(&report).unwrap());
            } else {
                println!(
                    "MyCleaner Dry-Run Scan ({} ms): {} files, {} reclaimable",
                    report.elapsed_ms,
                    report.total_files,
                    format_bytes(report.total_bytes)
                );
                for r in &report.rules {
                    if r.file_count > 0 || !r.running_processes.is_empty() {
                        println!(
                            "  - [{}] {} / {}: {} files ({})",
                            r.category,
                            r.group,
                            r.name,
                            r.file_count,
                            format_bytes(r.total_bytes)
                        );
                    }
                }
            }
        }
        Commands::DeepScan { json } => {
            let snap = state.try_snapshot()?;
            let (report, _) = deep_clean::scan_deep_clean(&snap.exclusions, &snap.workspace_roots);
            state.record_scan()?;
            if json {
                println!("{}", serde_json::to_string_pretty(&report).unwrap());
            } else {
                println!(
                    "MyCleaner Deep Scan ({} ms): {} items, {} files, {} reclaimable ({} recommended)",
                    report.elapsed_ms,
                    report.total_items,
                    report.total_files,
                    format_bytes(report.total_bytes),
                    format_bytes(report.recommended_bytes)
                );
                for item in &report.items {
                    println!(
                        "  - [{}] {} ({}) -> {} [{}]",
                        item.phase_label,
                        item.name,
                        format_bytes(item.total_bytes),
                        item.path,
                        item.safety_label
                    );
                }
            }
        }
        Commands::Clean { mode, quiet } => {
            let exclusions = state.try_snapshot()?.exclusions;
            if mode == "health-check" {
                let res = health_check::fix_health_check(&exclusions);
                state.record_clean(
                    "health-check",
                    res.bytes_freed,
                    res.files_deleted,
                    res.elapsed_ms,
                )?;
                if !quiet {
                    println!(
                        "Health Check Clean ({} ms): freed {} ({} files deleted, {} skipped)",
                        res.elapsed_ms,
                        format_bytes(res.bytes_freed),
                        res.files_deleted,
                        res.files_skipped
                    );
                }
            } else {
                let ids = cleaner::default_rule_ids();
                let res = cleaner::clean_rules(ids, &exclusions);
                state.record_clean(
                    "custom-clean",
                    res.bytes_freed,
                    res.files_deleted,
                    res.elapsed_ms,
                )?;
                if !quiet {
                    println!(
                        "Custom Clean ({} ms): freed {} ({} files deleted, {} skipped)",
                        res.elapsed_ms,
                        format_bytes(res.bytes_freed),
                        res.files_deleted,
                        res.files_skipped
                    );
                }
            }
        }
        Commands::Duplicates { path, min_mb } => {
            let min_bytes = min_mb
                .checked_mul(1024 * 1024)
                .ok_or("El tamaño mínimo es demasiado grande")?;
            match disk_analyzer::find_duplicates(&path, min_bytes, true) {
                Ok(rep) => {
                    println!(
                        "Duplicate Scan ({} ms): {} groups, {} extra files, {} wasted",
                        rep.elapsed_ms,
                        rep.groups.len(),
                        rep.total_duplicate_files,
                        format_bytes(rep.total_wasted_bytes)
                    );
                    for g in rep.groups.iter().take(20) {
                        println!(
                            "  [{} | {} copies] {}",
                            format_bytes(g.size),
                            g.files.len(),
                            g.files.join(" | ")
                        );
                    }
                }
                Err(e) => {
                    eprintln!("Error: {e}");
                    std::process::exit(1);
                }
            }
        }
        Commands::Startup => {
            let items = startup::list_startup_items();
            println!("Startup Items ({}):", items.len());
            for item in items {
                println!(
                    "  [{}] {} ({}) - {}",
                    if item.enabled { "ON " } else { "OFF" },
                    item.name,
                    item.source,
                    item.executable
                );
            }
        }
        Commands::Updates => {
            let ignored = state.try_snapshot()?.ignored_updates;
            let rep = updater::scan_updates(&ignored);
            if let Some(note) = &rep.note {
                eprintln!("{note}");
            }
            if rep.winget_available && (rep.note.is_none() || !rep.apps.is_empty()) {
                println!(
                    "Aplicaciones con actualización disponible ({}):",
                    rep.apps.len()
                );
                for app in rep.apps {
                    println!(
                        "  {} ({}) : {} -> {}",
                        app.name, app.id, app.current_version, app.available_version
                    );
                }
            }
            if !rep.winget_available || rep.note.is_some() {
                std::process::exit(1);
            }
        }
        Commands::CheckUpdate => match self_update::check_for_update() {
            Ok(info) => {
                println!("{}", info.message);
                if info.update_available {
                    println!("Descarga: {}", info.release_url);
                }
            }
            Err(e) => {
                eprintln!("Error al comprobar actualizaciones: {e}");
                std::process::exit(1);
            }
        },
    }
    Ok(())
}
