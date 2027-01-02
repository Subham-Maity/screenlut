//! Reads files from the internet with the means of Windows. Only the update uses this, and only
//! after the user asked for it.

use windows::core::{w, Result, HSTRING};
use windows::Win32::Foundation::{E_FAIL, E_INVALIDARG};
use windows::Win32::Networking::WinHttp::*;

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

/// The whole answer, at most `most` bytes. `progress` hears how many have arrived.
pub fn get(url: &str, most: usize, mut progress: impl FnMut(usize)) -> Result<Vec<u8>> {
    let (host, path) = (url.strip_prefix("https://"))
        .and_then(|rest| rest.split_once('/'))
        .ok_or(E_INVALIDARG)?;
    unsafe {
        let session = Handle::new(WinHttpOpen(
            w!("ScreenLUT"),
            WINHTTP_ACCESS_TYPE_AUTOMATIC_PROXY,
            None,
            None,
            0,
        ))?;
        WinHttpSetTimeouts(session.0, 8000, 8000, 8000, 15_000)?;
        let server = Handle::new(WinHttpConnect(session.0, &HSTRING::from(host), 443, 0))?;
        let request = Handle::new(WinHttpOpenRequest(
            server.0,
            w!("GET"),
            &HSTRING::from(format!("/{path}")),
            None,
            None,
            std::ptr::null(),
            WINHTTP_FLAG_SECURE,
        ))?;
        WinHttpSendRequest(request.0, None, None, 0, 0, 0)?;
        WinHttpReceiveResponse(request.0, std::ptr::null_mut())?;
        let (mut status, mut size) = (0u32, 4u32);
        WinHttpQueryHeaders(
            request.0,
            WINHTTP_QUERY_STATUS_CODE | WINHTTP_QUERY_FLAG_NUMBER,
            None,
            Some((&raw mut status).cast()),
            &mut size,
            std::ptr::null_mut(),
        )?;
        if status != 200 {
            return Err(E_FAIL.into());
        }
        let mut out = Vec::new();
        let mut part = vec![0u8; 64 * 1024];
        loop {
            let mut count = 0;
            WinHttpReadData(
                request.0,
                part.as_mut_ptr().cast(),
                part.len() as u32,
                &mut count,
            )?;
            if count == 0 {
                return Ok(out);
            }
            out.extend_from_slice(&part[..count as usize]);
            if out.len() > most {
                return Err(E_FAIL.into());
            }
            progress(out.len());
        }
    }
}
