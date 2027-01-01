//! Starting with Windows, for the current user only.

use windows::core::{w, HSTRING, PCWSTR};
use windows::Win32::Foundation::{ERROR_FILE_NOT_FOUND, ERROR_SUCCESS};
use windows::Win32::System::Registry::*;

const RUN: PCWSTR = w!("Software\\Microsoft\\Windows\\CurrentVersion\\Run");
const NAME: PCWSTR = w!("ScreenLUT");

/// Also corrects the path after the program was moved.
pub fn set(on: bool) -> bool {
    unsafe {
        if !on {
            let result = RegDeleteKeyValueW(HKEY_CURRENT_USER, RUN, NAME);
            return result == ERROR_SUCCESS || result == ERROR_FILE_NOT_FOUND;
        }
        let Ok(path) = std::env::current_exe() else {
            return false;
        };
        let command = HSTRING::from(format!("\"{}\" --tray", path.display()));
        let bytes = (command.len() + 1) * 2;
        RegSetKeyValueW(
            HKEY_CURRENT_USER,
            RUN,
            NAME,
            REG_SZ.0,
            Some(command.as_ptr().cast()),
            bytes as u32,
        ) == ERROR_SUCCESS
    }
}
