//! Looks for a new version, only when the user clicks the button. Nothing is downloaded: the page
//! with the new version opens in the browser.

use std::sync::mpsc::{channel, Receiver};
use windows::core::{w, Result, PCWSTR};
use windows::Win32::Networking::WinHttp::*;

const PAGE: &str = "https://github.com/Subham-Maity/screenlut/releases/latest";
const MOST: usize = 2 * 1024 * 1024;

#[derive(Default)]
pub enum Update {
    #[default]
    NotChecked,
    Checking(Receiver<Option<String>>),
    Newest,
    Available(String),
    Failed,
}

impl Update {
    pub fn check(&mut self, ctx: &eframe::egui::Context) {
        let (send, receive) = channel();
        let ctx = ctx.clone();
        std::thread::spawn(move || {
            let _ = send.send(latest());
            ctx.request_repaint();
        });
        *self = Update::Checking(receive);
    }

    pub fn poll(&mut self) {
        let Update::Checking(receive) = self else {
            return;
        };
        if let Ok(answer) = receive.try_recv() {
            *self = match answer {
                Some(tag) if is_newer(&tag, env!("CARGO_PKG_VERSION")) => Update::Available(tag),
                Some(_) => Update::Newest,
                None => Update::Failed,
            };
        }
    }
}

pub fn open_page() {
    open(PAGE);
}

/// Opens a web page or a folder with the program Windows uses for it.
pub fn open(what: &str) {
    use windows::Win32::UI::Shell::ShellExecuteW;
    use windows::Win32::UI::WindowsAndMessaging::SW_SHOWNORMAL;
    unsafe {
        ShellExecuteW(
            None,
            w!("open"),
            &windows::core::HSTRING::from(what),
            None,
            None,
            SW_SHOWNORMAL,
        );
    }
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

fn latest() -> Option<String> {
    let text = read(w!("/repos/Subham-Maity/screenlut/releases/latest")).ok()?;
    let answer: serde_json::Value = serde_json::from_slice(&text).ok()?;
    Some(answer.get("tag_name")?.as_str()?.to_string())
}

struct Handle(*mut std::ffi::c_void);

impl Handle {
    fn new(raw: *mut std::ffi::c_void) -> Result<Self> {
        if raw.is_null() {
            Err(windows::core::Error::from_thread())
        } else {
            Ok(Self(raw))
        }
    }
}

impl Drop for Handle {
    fn drop(&mut self) {
        unsafe {
            let _ = WinHttpCloseHandle(self.0);
        }
    }
}

fn read(path: PCWSTR) -> Result<Vec<u8>> {
    unsafe {
        let session = Handle::new(WinHttpOpen(
            w!("ScreenLUT"),
            WINHTTP_ACCESS_TYPE_AUTOMATIC_PROXY,
            None,
            None,
            0,
        ))?;
        WinHttpSetTimeouts(session.0, 5000, 5000, 5000, 5000)?;
        let server = Handle::new(WinHttpConnect(session.0, w!("api.github.com"), 443, 0))?;
        let request = Handle::new(WinHttpOpenRequest(
            server.0,
            w!("GET"),
            path,
            None,
            None,
            std::ptr::null(),
            WINHTTP_FLAG_SECURE,
        ))?;
        WinHttpSendRequest(request.0, None, None, 0, 0, 0)?;
        WinHttpReceiveResponse(request.0, std::ptr::null_mut())?;
        let mut out = Vec::new();
        let mut part = [0u8; 8192];
        while out.len() < MOST {
            let mut count = 0;
            WinHttpReadData(
                request.0,
                part.as_mut_ptr().cast(),
                part.len() as u32,
                &mut count,
            )?;
            if count == 0 {
                break;
            }
            out.extend_from_slice(&part[..count as usize]);
        }
        Ok(out)
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn versions_are_compared_as_numbers() {
        use super::is_newer;
        assert!(is_newer("v0.10.0", "0.9.9"));
        assert!(!is_newer("v0.1.0", "0.1.0"));
        assert!(!is_newer("nonsense", "0.1.0"));
    }
}
