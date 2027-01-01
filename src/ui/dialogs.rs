//! The file dialogs of Windows.

use std::path::PathBuf;
use windows::core::{Result, HSTRING, PCWSTR};
use windows::Win32::System::Com::*;
use windows::Win32::UI::Shell::Common::COMDLG_FILTERSPEC;
use windows::Win32::UI::Shell::*;

fn show(dialog: &IFileDialog, kinds: &[(&str, &str)], title: &str) -> Result<PathBuf> {
    let words: Vec<(HSTRING, HSTRING)> = kinds
        .iter()
        .map(|(a, b)| (HSTRING::from(*a), HSTRING::from(*b)))
        .collect();
    let specs: Vec<COMDLG_FILTERSPEC> = words
        .iter()
        .map(|(name, spec)| COMDLG_FILTERSPEC {
            pszName: PCWSTR(name.as_ptr()),
            pszSpec: PCWSTR(spec.as_ptr()),
        })
        .collect();
    unsafe {
        dialog.SetFileTypes(&specs)?;
        dialog.SetTitle(&HSTRING::from(title))?;
        dialog.Show(None)?;
        let name = dialog.GetResult()?.GetDisplayName(SIGDN_FILESYSPATH)?;
        let path = PathBuf::from(name.to_string().unwrap_or_default());
        CoTaskMemFree(Some(name.as_ptr().cast()));
        Ok(path)
    }
}

/// `None` when the user changed their mind.
pub fn open() -> Option<PathBuf> {
    unsafe {
        let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
        let dialog: IFileOpenDialog =
            CoCreateInstance(&FileOpenDialog, None, CLSCTX_INPROC_SERVER).ok()?;
        let kinds = [("Presets and tables", "*.screenlut;*.cube")];
        show(&dialog.into(), &kinds, "Import a preset").ok()
    }
}

pub fn save(name: &str) -> Option<PathBuf> {
    unsafe {
        let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
        let dialog: IFileSaveDialog =
            CoCreateInstance(&FileSaveDialog, None, CLSCTX_INPROC_SERVER).ok()?;
        let plain: String = name
            .chars()
            .filter(|c| !"\\/:*?\"<>|".contains(*c))
            .collect();
        dialog.SetFileName(&HSTRING::from(plain)).ok()?;
        dialog
            .SetDefaultExtension(&HSTRING::from(crate::presets::user::EXTENSION))
            .ok()?;
        show(
            &dialog.into(),
            &[("ScreenLUT preset", "*.screenlut")],
            "Export the preset",
        )
        .ok()
    }
}
