use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use std::fs::{self, File, OpenOptions};
use std::io::{self, Write};
use std::path::PathBuf;
use std::time::{SystemTime, UNIX_EPOCH};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SleptAppRecord {
    pub id: String,
    pub name: String,
    pub process_name: Option<String>,
    pub startup_id: Option<String>,
    pub slept_at: DateTime<Utc>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CleanHistoryEntry {
    pub timestamp: DateTime<Utc>,
    pub mode: String,
    pub bytes_freed: u64,
    pub files_deleted: u64,
    pub duration_ms: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(default)]
pub struct CleanStats {
    pub total_bytes_freed: u64,
    pub total_files_cleaned: u64,
    pub total_scans: u64,
    pub history: Vec<CleanHistoryEntry>,
}

fn default_true() -> bool {
    true
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct PersistentState {
    pub theme: String,
    pub exclusions: Vec<String>,
    pub workspace_roots: Vec<String>,
    #[serde(default = "default_true")]
    pub auto_check_updates: bool,
    pub ignored_updates: Vec<String>,
    pub slept_apps: Vec<SleptAppRecord>,
    pub stats: CleanStats,
}

impl Default for PersistentState {
    fn default() -> Self {
        Self {
            theme: "light".to_string(),
            exclusions: Vec::new(),
            workspace_roots: Vec::new(),
            auto_check_updates: true,
            ignored_updates: Vec::new(),
            slept_apps: Vec::new(),
            stats: CleanStats::default(),
        }
    }
}

#[derive(Clone)]
pub struct AppState {
    state_path: PathBuf,
}

impl AppState {
    pub fn load() -> Self {
        Self::try_load().expect("No se pudo leer el estado de MyCleaner")
    }

    pub fn try_load() -> io::Result<Self> {
        let state = Self {
            state_path: Self::resolve_state_path(),
        };
        state.try_snapshot()?;
        Ok(state)
    }

    pub fn try_load_or_recover() -> io::Result<(Self, bool)> {
        Self::try_load_or_recover_at(Self::resolve_state_path())
    }

    fn try_load_or_recover_at(state_path: PathBuf) -> io::Result<(Self, bool)> {
        let state = Self { state_path };
        match state.try_snapshot() {
            Ok(_) => Ok((state, false)),
            Err(e) if e.kind() == io::ErrorKind::InvalidData => {
                let recovered = state.recover_corrupt_state()?;
                Ok((state, recovered))
            }
            Err(e) => Err(e),
        }
    }

    fn recover_corrupt_state(&self) -> io::Result<bool> {
        let lock = self.open_lock()?;
        lock.lock()?;
        match self.read_state() {
            Ok(_) => Ok(false),
            Err(e) if e.kind() == io::ErrorKind::InvalidData => {
                let secs = SystemTime::now()
                    .duration_since(UNIX_EPOCH)
                    .unwrap_or_default()
                    .as_secs();
                let backup = self
                    .state_path
                    .with_extension(format!("corrupt.{secs}.json"));
                if fs::rename(&self.state_path, &backup).is_err() {
                    let _ = fs::remove_file(&self.state_path);
                }
                self.save_snapshot(&PersistentState::default())?;
                Ok(true)
            }
            Err(e) => Err(e),
        }
    }

    pub fn resolve_state_path() -> PathBuf {
        let base = dirs::data_local_dir()
            .or_else(dirs::config_dir)
            .unwrap_or_else(std::env::temp_dir);
        base.join("MyCleaner").join("state.json")
    }

    pub fn backups_dir() -> PathBuf {
        let base = dirs::data_local_dir()
            .or_else(dirs::config_dir)
            .unwrap_or_else(std::env::temp_dir);
        base.join("MyCleaner").join("backups")
    }

    pub fn updates_dir() -> PathBuf {
        let base = dirs::data_local_dir()
            .or_else(dirs::config_dir)
            .unwrap_or_else(std::env::temp_dir);
        base.join("MyCleaner").join("updates")
    }

    pub fn snapshot(&self) -> PersistentState {
        self.try_snapshot()
            .expect("No se pudo leer el estado de MyCleaner")
    }

    fn open_lock(&self) -> io::Result<File> {
        if let Some(parent) = self.state_path.parent() {
            fs::create_dir_all(parent)?;
        }
        OpenOptions::new()
            .create(true)
            .truncate(false)
            .read(true)
            .write(true)
            .open(self.state_path.with_extension("lock"))
    }

    fn read_state(&self) -> io::Result<PersistentState> {
        match fs::read(&self.state_path) {
            Ok(raw) => serde_json::from_slice(&raw)
                .map_err(|e| io::Error::new(io::ErrorKind::InvalidData, e)),
            Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(PersistentState::default()),
            Err(e) => Err(e),
        }
    }

    pub fn try_snapshot(&self) -> io::Result<PersistentState> {
        let lock = self.open_lock()?;
        lock.lock_shared()?;
        self.read_state()
    }

    pub fn update<F, R>(&self, f: F) -> R
    where
        F: FnOnce(&mut PersistentState) -> R,
    {
        self.try_update(f)
            .expect("No se pudo guardar el estado de MyCleaner")
    }

    pub fn try_update<F, R>(&self, f: F) -> io::Result<R>
    where
        F: FnOnce(&mut PersistentState) -> R,
    {
        // GUI, CLI and Task Scheduler can each have their own process.
        let lock = self.open_lock()?;
        lock.lock()?;
        let mut state = self.read_state()?;
        let result = f(&mut state);
        self.save_snapshot(&state)?;
        Ok(result)
    }

    pub fn record_scan(&self) -> io::Result<()> {
        self.try_update(|s| s.stats.total_scans = s.stats.total_scans.saturating_add(1))
    }

    pub fn record_clean(
        &self,
        mode: &str,
        bytes_freed: u64,
        files_deleted: u64,
        duration_ms: u64,
    ) -> io::Result<()> {
        self.try_update(|s| {
            s.stats.total_bytes_freed = s.stats.total_bytes_freed.saturating_add(bytes_freed);
            s.stats.total_files_cleaned = s.stats.total_files_cleaned.saturating_add(files_deleted);
            s.stats.history.insert(
                0,
                CleanHistoryEntry {
                    timestamp: Utc::now(),
                    mode: mode.to_string(),
                    bytes_freed,
                    files_deleted,
                    duration_ms,
                },
            );
            if s.stats.history.len() > 100 {
                s.stats.history.truncate(100);
            }
        })
    }

    fn save_snapshot(&self, snapshot: &PersistentState) -> std::io::Result<()> {
        let nonce = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap_or_default()
            .as_nanos();
        let temp = self
            .state_path
            .with_extension(format!("{}.{nonce}.tmp", std::process::id()));
        let mut file = File::create_new(&temp)?;
        let write = (|| {
            let data = serde_json::to_vec_pretty(snapshot).map_err(io::Error::other)?;
            file.write_all(&data)?;
            file.sync_all()?;
            drop(file);
            fs::rename(&temp, &self.state_path)
        })();
        if write.is_err() {
            let _ = fs::remove_file(temp);
        }
        write
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn updates_merge_across_instances_and_preserve_invalid_files() {
        let unique = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let dir = std::env::temp_dir().join(format!(
            "mycleaner_state_test_{}_{unique}",
            std::process::id()
        ));
        let state = AppState {
            state_path: dir.join("state.json"),
        };
        fs::create_dir(&dir).unwrap();
        fs::write(&state.state_path, r#"{"exclusions":["C:/keep"]}"#).unwrap();
        std::thread::scope(|threads| {
            for _ in 0..4 {
                let state = state.clone();
                threads.spawn(move || state.record_scan().unwrap());
            }
        });
        let snapshot = state.try_snapshot().unwrap();
        assert_eq!(snapshot.stats.total_scans, 4);
        assert_eq!(snapshot.exclusions, ["C:/keep"]);
        fs::write(&state.state_path, "broken").unwrap();
        assert!(state.try_snapshot().is_err());
        assert!(state.record_scan().is_err());
        assert_eq!(fs::read_to_string(&state.state_path).unwrap(), "broken");
        fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn try_load_or_recover_backs_up_corrupt_state_and_restores_default() {
        let unique = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let dir = std::env::temp_dir().join(format!(
            "mycleaner_recover_test_{}_{unique}",
            std::process::id()
        ));
        let state_path = dir.join("state.json");
        fs::create_dir(&dir).unwrap();
        fs::write(&state_path, "{corrupt json").unwrap();

        let (state, recovered) = AppState::try_load_or_recover_at(state_path.clone()).unwrap();
        assert!(recovered);
        assert!(state.try_snapshot().is_ok());

        let has_backup = fs::read_dir(&dir)
            .unwrap()
            .flatten()
            .any(|e| e.file_name().to_string_lossy().contains(".corrupt."));
        assert!(has_backup);

        fs::remove_dir_all(dir).unwrap();
    }
}
