use crate::engine::{cleaner, registry, startup};
use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;
use std::time::Instant;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct HealthCheckSummary {
    pub score: u8,
    pub privacy_bytes: u64,
    pub privacy_files: u64,
    pub junk_bytes: u64,
    pub junk_files: u64,
    pub enabled_startup_count: usize,
    pub registry_issue_count: usize,
    pub running_browsers: Vec<String>,
    pub running_apps: Vec<String>,
    pub elapsed_ms: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct HealthCheckFixReport {
    pub bytes_freed: u64,
    pub files_deleted: u64,
    pub files_skipped: u64,
    pub skipped_rules: Vec<String>,
    pub elapsed_ms: u64,
}

pub fn scan_health_check(exclusions: &[String]) -> HealthCheckSummary {
    let start = Instant::now();
    let analyze = cleaner::analyze_rules(None, exclusions);

    let mut privacy_bytes = 0u64;
    let mut privacy_files = 0u64;
    let mut junk_bytes = 0u64;
    let mut junk_files = 0u64;
    let mut running_browsers = BTreeSet::new();

    for r in &analyze.rules {
        if r.category == "Browsers" {
            privacy_bytes += r.total_bytes;
            privacy_files += r.file_count;
            running_browsers.extend(r.running_processes.iter().cloned());
        } else {
            junk_bytes += r.total_bytes;
            junk_files += r.file_count;
        }
    }

    let startups = startup::list_startup_items();
    let enabled_startup_count = startups.iter().filter(|i| i.enabled).count();
    let reg_issues = registry::scan_registry_issues();
    let registry_issue_count = reg_issues.len();

    let total_mb = (privacy_bytes + junk_bytes) / (1024 * 1024);
    let mut penalty: i32 = 0;
    if total_mb > 1024 {
        penalty += 30;
    } else if total_mb > 256 {
        penalty += 20;
    } else if total_mb > 32 {
        penalty += 10;
    }
    if enabled_startup_count > 10 {
        penalty += 15;
    } else if enabled_startup_count > 5 {
        penalty += 8;
    }
    if registry_issue_count > 20 {
        penalty += 10;
    } else if registry_issue_count > 0 {
        penalty += 4;
    }

    let score = (100 - penalty).clamp(15, 100) as u8;

    HealthCheckSummary {
        score,
        privacy_bytes,
        privacy_files,
        junk_bytes,
        junk_files,
        enabled_startup_count,
        registry_issue_count,
        running_browsers: running_browsers.into_iter().collect(),
        running_apps: analyze.running_processes,
        elapsed_ms: start.elapsed().as_millis() as u64,
    }
}

pub fn fix_health_check(exclusions: &[String]) -> HealthCheckFixReport {
    let default_ids = cleaner::default_rule_ids();
    let report = cleaner::clean_rules(default_ids, exclusions);
    HealthCheckFixReport {
        bytes_freed: report.bytes_freed,
        files_deleted: report.files_deleted,
        files_skipped: report.files_skipped,
        skipped_rules: report
            .results
            .into_iter()
            .filter(|r| r.files_skipped > 0 || r.note.is_some())
            .map(|r| r.name)
            .collect(),
        elapsed_ms: report.elapsed_ms,
    }
}
