//! New versions: finding one, loading it, and putting it in the place of this one.
//!
//! A program can't replace its own file while it runs. So a copy of it waits until the app has
//! ended, starts the installer or changes the file, and then starts the new version.

use crate::{files, net};
use std::os::windows::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::Duration;
use windows::core::{w, PCWSTR};
use windows::Win32::Foundation::{CloseHandle, WAIT_OBJECT_0};
use windows::Win32::Security::Cryptography::{BCryptHash, BCRYPT_SHA256_ALG_HANDLE};
use windows::Win32::System::Registry::{RegGetValueW, HKEY_CURRENT_USER, RRF_RT_REG_SZ};
use windows::Win32::System::Threading::{OpenProcess, WaitForSingleObject, PROCESS_SYNCHRONIZE};

const LATEST: &str = "https://api.github.com/repos/Subham-Maity/screenlut/releases/latest";
const FILES: &str = "https://github.com/Subham-Maity/screenlut/releases/download";
const SUMS: &str = "SHA256SUMS.txt";
const HELPER: &str = "ScreenLUT-helper.exe";
const MOST_TEXT: usize = 2 * 1024 * 1024;
const MOST_PROGRAM: usize = 80 * 1024 * 1024;

const OFFLINE: &str = "GitHub didn't answer. Try again later.";

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Release {
    tag: String,
    /// The file that fits this PC, and its size
    file: String,
    size: usize,
}

impl Release {
    pub fn version(&self) -> &str {
        self.tag.trim_start_matches('v')
    }

    pub fn megabytes(&self) -> f32 {
        self.size as f32 / 1_000_000.0
    }
}

/// `None` when this is the newest version.
pub fn find() -> Result<Option<Release>, String> {
    let text = net::get(LATEST, MOST_TEXT, |_| {}).map_err(|_| OFFLINE)?;
    let kind = if is_installed() { ".msi" } else { ".exe" };
    let release = read(&text, kind).ok_or("The answer of GitHub makes no sense.")?;
    Ok(Some(release).filter(|r| is_newer(&r.tag, env!("CARGO_PKG_VERSION"))))
}

fn read(text: &[u8], kind: &str) -> Option<Release> {
    let answer: serde_json::Value = serde_json::from_slice(text).ok()?;
    let tag = answer.get("tag_name")?.as_str()?;
    let asset = (answer.get("assets")?.as_array()?.iter())
        .find(|a| a["name"].as_str().is_some_and(|n| n.ends_with(kind)))?;
    let file = asset["name"].as_str()?;
    (is_plain(tag) && is_plain(file)).then(|| Release {
        tag: tag.into(),
        file: file.into(),
        size: asset["size"].as_u64().unwrap_or(0) as usize,
    })
}

/// Both become a part of an address and of a path.
fn is_plain(name: &str) -> bool {
    let good = |c: char| c.is_ascii_alphanumeric() || "._-".contains(c);
    !name.is_empty() && !name.starts_with('.') && name.chars().all(good)
}

fn is_newer(tag: &str, now: &str) -> bool {
    let numbers = |v: &str| -> Vec<u32> {
        v.trim_start_matches('v')
            .split(['.', '-'])
            .map_while(|n| n.parse().ok())
            .collect()
    };
    numbers(tag) > numbers(now)
}

fn folder() -> PathBuf {
    std::env::temp_dir().join("ScreenLUT-update")
}

/// Loads the file and compares it with the checksum of the release. `progress` is from 0 to 1.
pub fn download(release: &Release, mut progress: impl FnMut(f32)) -> Result<PathBuf, String> {
    let address = |file: &str| format!("{FILES}/{}/{file}", release.tag);
    let sums = net::get(&address(SUMS), MOST_TEXT, |_| {}).map_err(|_| OFFLINE)?;
    let wanted = sum_of(&String::from_utf8_lossy(&sums), &release.file)
        .ok_or("This version has no checksum, so it isn't installed.")?;
    let whole = release.size.max(1) as f32;
    let data = net::get(&address(&release.file), MOST_PROGRAM, |count| {
        progress((count as f32 / whole).min(1.0))
    })
    .map_err(|_| "The download stopped. Try again.")?;
    if sha256(&data) != wanted {
        return Err("The file doesn't match its checksum, so it isn't installed.".into());
    }
    let folder = folder();
    let _ = std::fs::remove_dir_all(&folder);
    let path = folder.join(&release.file);
    files::write_atomic(&path, &data).map_err(|e| format!("The file can't be saved: {e}"))?;
    Ok(path)
}

fn sum_of(list: &str, file: &str) -> Option<String> {
    list.lines().find_map(|line| {
        let (sum, name) = line.trim().split_once(char::is_whitespace)?;
        let same = name.trim().trim_start_matches('*') == file && sum.len() == 64;
        same.then(|| sum.to_lowercase())
    })
}

fn sha256(data: &[u8]) -> String {
    let mut out = [0u8; 32];
    let result = unsafe { BCryptHash(BCRYPT_SHA256_ALG_HANDLE, None, data, &mut out) };
    if result.is_err() {
        return String::new();
    }
    out.iter().map(|b| format!("{b:02x}")).collect()
}

/// The installer notes where it put the program.
fn is_installed() -> bool {
    let noted = text_of(w!("folder")).unwrap_or_default();
    let here = std::env::current_exe().unwrap_or_default();
    let here = here.parent().map(|p| p.display().to_string());
    let plain = |p: &str| p.trim_end_matches('\\').to_lowercase();
    !noted.is_empty() && here.is_some_and(|h| plain(&h) == plain(&noted))
}

fn text_of(name: PCWSTR) -> Option<String> {
    let mut text = [0u16; 1024];
    let mut size = size_of_val(&text) as u32;
    let result = unsafe {
        RegGetValueW(
            HKEY_CURRENT_USER,
            w!("Software\\ScreenLUT"),
            name,
            RRF_RT_REG_SZ,
            None,
            Some(text.as_mut_ptr().cast()),
            Some(&mut size),
        )
    };
    let length = (size as usize / 2).saturating_sub(1);
    result
        .is_ok()
        .then(|| String::from_utf16_lossy(&text[..length]))
}

/// Starts the copy that waits for our end. The app has to end right after this.
pub fn hand_over(file: &Path) -> Result<(), String> {
    if file.parent() != Some(&folder()) || !file.exists() {
        return Err("The new version is gone. Download it again.".into());
    }
    let start = || -> std::io::Result<()> {
        let now = std::env::current_exe()?;
        let helper = folder().join(HELPER);
        std::fs::copy(&now, &helper)?;
        Command::new(helper)
            .arg("--finish-update")
            .arg(std::process::id().to_string())
            .args([file, &now])
            .spawn()?;
        Ok(())
    };
    start().map_err(|e| format!("The update can't start: {e}"))
}

/// The work of the copy: `--finish-update <process> <new file> <program>`.
pub fn finish(args: &[String]) -> i32 {
    let Some([process, file, program]) = args.get(1..4) else {
        return 1;
    };
    let (file, program) = (Path::new(file), Path::new(program));
    let well = wait_for_end(process.parse().unwrap_or(0))
        && match file.extension().and_then(|e| e.to_str()) {
            Some("msi") => install(file, program),
            _ => replace(file, program).is_ok(),
        };
    let how = if well { "ok" } else { "failed" };
    let started = Command::new(program).args(["--updated", how]).spawn();
    started.is_err() as i32
}

fn wait_for_end(process: u32) -> bool {
    unsafe {
        // It can already be gone
        let Ok(handle) = OpenProcess(PROCESS_SYNCHRONIZE, false, process) else {
            return true;
        };
        let ended = WaitForSingleObject(handle, 30_000) == WAIT_OBJECT_0;
        let _ = CloseHandle(handle);
        ended
    }
}

fn install(file: &Path, program: &Path) -> bool {
    const NEEDS_RESTART: i32 = 3010;
    let folder = program.parent().unwrap_or(Path::new(""));
    let code = Command::new("msiexec.exe")
        .raw_arg(format!(
            "/i \"{}\" /passive /norestart INSTALLFOLDER=\"{}\"",
            file.display(),
            folder.display()
        ))
        .status()
        .ok()
        .and_then(|status| status.code());
    matches!(code, Some(0 | NEEDS_RESTART))
}

/// The old file stays next to the new one until the new one is complete.
fn replace(file: &Path, program: &Path) -> std::io::Result<()> {
    let old = program.with_extension("old");
    let _ = std::fs::remove_file(&old);
    let mut moved = std::fs::rename(program, &old);
    for _ in 0..20 {
        if moved.is_ok() {
            break;
        }
        // A virus scanner can hold the file for a moment
        std::thread::sleep(Duration::from_millis(250));
        moved = std::fs::rename(program, &old);
    }
    moved?;
    if let Err(e) = std::fs::copy(file, program) {
        let _ = std::fs::remove_file(program);
        std::fs::rename(&old, program)?;
        return Err(e);
    }
    Ok(())
}

/// Removes what an update leaves behind. The copy that did it can still be there for a moment, and
/// then the next start removes it.
pub fn clean_up() {
    let _ = std::fs::remove_dir_all(folder());
    if let Ok(program) = std::env::current_exe() {
        let _ = std::fs::remove_file(program.with_extension("old"));
    }
}

/// For the question once a day.
pub fn today() -> u64 {
    let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH);
    now.unwrap_or_default().as_secs() / 86_400
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn versions_are_compared_as_numbers() {
        assert!(is_newer("v0.10.0", "0.9.9"));
        assert!(!is_newer("v0.1.0", "0.1.0"));
        assert!(!is_newer("nonsense", "0.1.0"));
    }

    #[test]
    fn a_release_is_read_and_strange_names_are_refused() {
        let answer = |tag: &str| {
            format!(
                r#"{{"tag_name":"{tag}","assets":[{{"name":"A-x64.exe","size":5}},
                {{"name":"A-x64.msi","size":7}},{{"name":"SHA256SUMS.txt","size":1}}]}}"#
            )
        };
        let release = read(answer("v9.1.0").as_bytes(), ".msi").unwrap();
        assert_eq!((release.version(), release.size), ("9.1.0", 7));
        assert_eq!(release.file, "A-x64.msi");
        assert!(read(answer("../evil").as_bytes(), ".exe").is_none());
        assert!(read(b"{}", ".exe").is_none());
    }

    #[test]
    fn checksums_are_found_and_right() {
        let empty = "e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855";
        assert_eq!(sha256(b""), empty);
        let list = format!("{}  other.exe\n{}  A.exe\n", "0".repeat(64), empty);
        assert_eq!(sum_of(&list, "A.exe").as_deref(), Some(empty));
        assert!(sum_of(&list, "B.exe").is_none());
    }

    /// `cargo test real_release -- --ignored`
    #[test]
    #[ignore = "goes online"]
    fn a_real_release_is_found_loaded_and_checked() {
        let text = net::get(LATEST, MOST_TEXT, |_| {}).unwrap();
        for kind in [".exe", ".msi"] {
            let release = read(&text, kind).unwrap();
            let mut last = 0.0;
            let path = download(&release, |part| last = part).unwrap();
            let size = std::fs::metadata(&path).unwrap().len() as usize;
            assert_eq!((size, last), (release.size, 1.0));
        }
        let _ = std::fs::remove_dir_all(folder());
    }

    #[test]
    fn a_portable_program_is_replaced() {
        let folder = files::scratch("update");
        let (new, program) = (folder.join("new.exe"), folder.join("app.exe"));
        std::fs::write(&new, "new").unwrap();
        std::fs::write(&program, "old").unwrap();
        replace(&new, &program).unwrap();
        assert_eq!(std::fs::read(&program).unwrap(), b"new");
        // Without a new file the old one has to stay
        assert!(replace(&folder.join("gone.exe"), &program).is_err());
        assert_eq!(std::fs::read(&program).unwrap(), b"new");
    }
}
