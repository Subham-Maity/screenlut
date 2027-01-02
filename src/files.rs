//! Where the app keeps its files, and how it writes them without ever leaving half a file.

use serde::de::DeserializeOwned;
use serde::Serialize;
use std::fs;
use std::io::{self, Write};
use std::path::{Path, PathBuf};

/// The folder for settings. `SCREENLUT_HOME` replaces it for tests and pictures of the pages.
pub fn home() -> PathBuf {
    if let Some(path) = std::env::var_os("SCREENLUT_HOME") {
        return PathBuf::from(path);
    }
    // A test never touches the files of the user
    if cfg!(test) {
        return std::env::temp_dir().join(format!("screenlut-test-{}", std::process::id()));
    }
    std::env::var_os("APPDATA")
        .map(PathBuf::from)
        .unwrap_or_else(std::env::temp_dir)
        .join("ScreenLUT")
}

pub fn presets() -> PathBuf {
    home().join("presets")
}

/// Written to a second file first, which then takes the place of the old one.
pub fn write_atomic(path: &Path, data: &[u8]) -> io::Result<()> {
    if let Some(folder) = path.parent() {
        fs::create_dir_all(folder)?;
    }
    let mut name = path.file_name().unwrap_or_default().to_os_string();
    name.push(format!(".{}.tmp", std::process::id()));
    let temporary = path.with_file_name(name);
    let result = (|| {
        let mut file = fs::File::create(&temporary)?;
        file.write_all(data)?;
        file.sync_all()?;
        drop(file);
        // A virus scanner can hold the old file for a moment
        for _ in 0..5 {
            if fs::rename(&temporary, path).is_ok() {
                return Ok(());
            }
            std::thread::sleep(std::time::Duration::from_millis(40));
        }
        fs::rename(&temporary, path)
    })();
    if result.is_err() {
        let _ = fs::remove_file(&temporary);
    }
    result
}

pub fn save<T: Serialize>(path: &Path, value: &T) -> io::Result<()> {
    write_atomic(path, &serde_json::to_vec_pretty(value)?)
}

/// `None` when the file is missing or can't be read. A broken file is kept next to the new one.
pub fn load<T: DeserializeOwned>(path: &Path) -> Option<T> {
    let text = fs::read(path).ok()?;
    match serde_json::from_slice(&text) {
        Ok(value) => Some(value),
        Err(_) => {
            let _ = fs::rename(path, path.with_extension("broken.json"));
            None
        }
    }
}

/// Reads a file the user picked, unless it is larger than it can reasonably be.
pub fn read_limited(path: &Path, most: u64) -> Result<Vec<u8>, String> {
    let size = fs::metadata(path)
        .map_err(|e| format!("The file can't be read: {e}"))?
        .len();
    if size > most {
        return Err(format!(
            "The file is larger than {} MB.",
            most / 1024 / 1024
        ));
    }
    fs::read(path).map_err(|e| format!("The file can't be read: {e}"))
}

#[cfg(test)]
pub(crate) fn scratch(name: &str) -> PathBuf {
    let path = std::env::temp_dir().join(format!("screenlut-test-{}-{name}", std::process::id()));
    let _ = fs::remove_dir_all(&path);
    fs::create_dir_all(&path).unwrap();
    path
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_broken_file_is_kept_aside() {
        let folder = scratch("files");
        let path = folder.join("settings.json");
        save(&path, &vec![1, 2, 3]).unwrap();
        assert_eq!(load::<Vec<i32>>(&path), Some(vec![1, 2, 3]));
        fs::write(&path, "{ half").unwrap();
        assert_eq!(load::<Vec<i32>>(&path), None);
        assert!(folder.join("settings.broken.json").exists());
        assert!(!path.exists());
    }
}
