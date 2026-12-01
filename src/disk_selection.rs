use crate::engine::{
    cleaner,
    disk_analyzer::{delete_files, DeleteFilesReport, DiskAnalyzeReport, DuplicateReport},
};
use std::collections::{HashMap, HashSet};
use std::fs::{self, File};
use std::os::windows::fs::{MetadataExt, OpenOptionsExt};
use std::os::windows::io::AsRawHandle;
use std::path::Path;
use std::time::SystemTime;
use windows_sys::Win32::Storage::FileSystem::{
    GetFileInformationByHandle, BY_HANDLE_FILE_INFORMATION, FILE_ATTRIBUTE_REPARSE_POINT,
    FILE_FLAG_OPEN_REPARSE_POINT, FILE_SHARE_READ,
};

#[derive(PartialEq, Eq)]
struct Stamp {
    size: u64,
    modified: SystemTime,
    created: Option<SystemTime>,
}

impl Stamp {
    fn read(path: &str) -> Option<Self> {
        if !disk_location(path) {
            return None;
        }
        let meta = fs::symlink_metadata(path).ok()?;
        if !meta.is_file() {
            return None;
        }
        Some(Self {
            size: meta.len(),
            modified: meta.modified().ok()?,
            created: meta.created().ok(),
        })
    }
}

#[derive(Default)]
pub(crate) struct DiskSelection {
    files: HashMap<String, (Stamp, Option<String>)>,
    groups: HashMap<String, Vec<String>>,
}

impl DiskSelection {
    fn remember(&mut self, path: &str, size: u64, group: Option<&str>) {
        if let Some(stamp) = Stamp::read(path).filter(|s| s.size == size) {
            self.files
                .insert(path.to_owned(), (stamp, group.map(str::to_owned)));
        }
    }

    pub fn analyzed(report: &DiskAnalyzeReport) -> Self {
        let mut selection = Self::default();
        for file in &report.largest_files {
            selection.remember(&file.path, file.size, None);
        }
        selection
    }

    pub fn duplicates(report: &DuplicateReport) -> Self {
        let mut selection = Self::default();
        for group in &report.groups {
            for path in &group.files {
                selection.remember(path, group.size, Some(&group.hash));
            }
            selection
                .groups
                .insert(group.hash.clone(), group.files.clone());
        }
        selection
    }

    pub fn delete(
        &self,
        paths: &[String],
        recycle: bool,
        exclusions: &[String],
    ) -> Result<DeleteFilesReport, String> {
        let selected: HashSet<&String> = paths.iter().collect();
        if paths.is_empty() || selected.len() != paths.len() {
            return Err("Selecciona uno o más archivos distintos del análisis actual.".into());
        }
        let mut checked_groups = HashSet::new();
        let mut keepers = Vec::new();
        for path in paths {
            if cleaner::is_excluded(Path::new(path), exclusions) {
                return Err(format!("La ruta está protegida por una exclusión: {path}"));
            }
            let (stamp, group) = self
                .files
                .get(path)
                .ok_or("La selección ya no pertenece al análisis actual.")?;
            if Stamp::read(path).as_ref() != Some(stamp) {
                return Err(format!("El archivo cambió. Vuelve a analizar: {path}"));
            }
            if let Some(hash) = group {
                verified_copy(path, hash).ok_or("Una copia cambió. Vuelve a buscar duplicados.")?;
                if checked_groups.insert(hash) {
                    let survivor = self.groups[hash]
                        .iter()
                        .filter(|p| !selected.contains(p))
                        .find_map(|p| verified_copy(p, hash))
                        .ok_or("Debes conservar al menos una copia idéntica por grupo.")?;
                    keepers.push(survivor);
                }
            }
        }
        Ok(delete_files(paths, recycle))
    }
}

fn verified_copy(path: &str, hash: &str) -> Option<File> {
    if !disk_location(path) {
        return None;
    }
    let mut file = File::options()
        .read(true)
        .share_mode(FILE_SHARE_READ)
        .custom_flags(FILE_FLAG_OPEN_REPARSE_POINT)
        .open(path)
        .ok()?;
    let meta = file.metadata().ok()?;
    if !meta.is_file() || meta.file_attributes() & FILE_ATTRIBUTE_REPARSE_POINT != 0 {
        return None;
    }
    let mut info: BY_HANDLE_FILE_INFORMATION = unsafe { std::mem::zeroed() };
    if unsafe { GetFileInformationByHandle(file.as_raw_handle(), &mut info) } == 0
        || info.nNumberOfLinks != 1
    {
        return None;
    }
    let mut hasher = blake3::Hasher::new();
    hasher.update_reader(&mut file).ok()?;
    (hasher.finalize().to_hex().as_str() == hash).then_some(file)
}

fn disk_location(path: &str) -> bool {
    crate::engine::disk_analyzer::regular_location(Path::new(path))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn rejects_unscanned_paths_and_groups_without_a_surviving_copy() {
        let root = std::env::temp_dir().join(format!("MyCleaner-selection-{}", std::process::id()));
        fs::create_dir(&root).unwrap();
        let paths: Vec<_> = ["a", "b"]
            .map(|n| root.join(n).to_string_lossy().into_owned())
            .into();
        let hash = blake3::hash(b"data").to_hex().to_string();
        let mut selection = DiskSelection::default();
        for p in &paths {
            fs::write(p, b"data").unwrap();
            selection.remember(p, 4, Some(&hash));
        }
        selection.groups.insert(hash, paths.clone());
        assert!(selection.delete(&paths, false, &[]).is_err());
        assert!(selection.delete(&["unknown".into()], false, &[]).is_err());
        fs::write(&paths[1], b"edit").unwrap();
        assert!(selection.delete(&paths[..1], false, &[]).is_err());
        for p in paths {
            fs::remove_file(p).unwrap();
        }
        fs::remove_dir(root).unwrap();
    }
}
