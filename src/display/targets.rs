//! The list of connected monitors, from the display configuration of Windows.

use windows::core::BOOL;
use windows::Win32::Devices::Display::*;
use windows::Win32::Foundation::{ERROR_INSUFFICIENT_BUFFER, ERROR_SUCCESS, LPARAM, LUID, RECT};
use windows::Win32::Graphics::Gdi::*;

#[derive(Debug, Clone)]
pub struct Target {
    pub key: String,
    pub name: String,
    pub display: String,
    pub adapter: LUID,
    pub id: u32,
    pub laptop: bool,
    pub x: i32,
    pub y: i32,
    pub width: u32,
    pub height: u32,
    pub refresh: f32,
}

fn text(wide: &[u16]) -> String {
    let end = wide.iter().position(|c| *c == 0).unwrap_or(wide.len());
    String::from_utf16_lossy(&wide[..end])
}

pub fn header(kind: i32, size: usize, adapter: LUID, id: u32) -> DISPLAYCONFIG_DEVICE_INFO_HEADER {
    DISPLAYCONFIG_DEVICE_INFO_HEADER {
        r#type: DISPLAYCONFIG_DEVICE_INFO_TYPE(kind),
        size: size as u32,
        adapterId: adapter,
        id,
    }
}

fn paths() -> Option<(Vec<DISPLAYCONFIG_PATH_INFO>, Vec<DISPLAYCONFIG_MODE_INFO>)> {
    // The number can change between the two calls, so it is tried again
    for _ in 0..4 {
        let (mut path_count, mut mode_count) = (0, 0);
        unsafe {
            if GetDisplayConfigBufferSizes(QDC_ONLY_ACTIVE_PATHS, &mut path_count, &mut mode_count)
                != ERROR_SUCCESS
            {
                return None;
            }
            let mut paths = vec![DISPLAYCONFIG_PATH_INFO::default(); path_count as usize];
            let mut modes = vec![DISPLAYCONFIG_MODE_INFO::default(); mode_count as usize];
            let result = QueryDisplayConfig(
                QDC_ONLY_ACTIVE_PATHS,
                &mut path_count,
                paths.as_mut_ptr(),
                &mut mode_count,
                modes.as_mut_ptr(),
                None,
            );
            if result == ERROR_SUCCESS {
                paths.truncate(path_count as usize);
                modes.truncate(mode_count as usize);
                return Some((paths, modes));
            }
            if result != ERROR_INSUFFICIENT_BUFFER {
                return None;
            }
        }
    }
    None
}

/// Every monitor in use, the main one first.
pub fn list() -> Vec<Target> {
    let Some((paths, modes)) = paths() else {
        return Vec::new();
    };
    let mut out: Vec<Target> = paths.iter().filter_map(|p| describe(p, &modes)).collect();
    out.sort_by_key(|t| ((t.x, t.y) != (0, 0), t.x, t.y));
    out
}

fn describe(path: &DISPLAYCONFIG_PATH_INFO, modes: &[DISPLAYCONFIG_MODE_INFO]) -> Option<Target> {
    let (source, target) = (&path.sourceInfo, &path.targetInfo);
    unsafe {
        let mut name = DISPLAYCONFIG_TARGET_DEVICE_NAME {
            header: header(
                DISPLAYCONFIG_DEVICE_INFO_GET_TARGET_NAME.0,
                size_of::<DISPLAYCONFIG_TARGET_DEVICE_NAME>(),
                target.adapterId,
                target.id,
            ),
            ..Default::default()
        };
        if DisplayConfigGetDeviceInfo(&mut name.header) != 0 {
            return None;
        }
        let mut display = DISPLAYCONFIG_SOURCE_DEVICE_NAME {
            header: header(
                DISPLAYCONFIG_DEVICE_INFO_GET_SOURCE_NAME.0,
                size_of::<DISPLAYCONFIG_SOURCE_DEVICE_NAME>(),
                source.adapterId,
                source.id,
            ),
            ..Default::default()
        };
        if DisplayConfigGetDeviceInfo(&mut display.header) != 0 {
            return None;
        }
        let mode = modes.get(source.Anonymous.modeInfoIdx as usize)?;
        if mode.infoType != DISPLAYCONFIG_MODE_INFO_TYPE_SOURCE {
            return None;
        }
        let mode = mode.Anonymous.sourceMode;
        let laptop = [
            DISPLAYCONFIG_OUTPUT_TECHNOLOGY_INTERNAL,
            DISPLAYCONFIG_OUTPUT_TECHNOLOGY_LVDS,
            DISPLAYCONFIG_OUTPUT_TECHNOLOGY_DISPLAYPORT_EMBEDDED,
            DISPLAYCONFIG_OUTPUT_TECHNOLOGY_UDI_EMBEDDED,
        ]
        .contains(&target.outputTechnology);
        let friendly = text(&name.monitorFriendlyDeviceName);
        let rate = target.refreshRate;
        Some(Target {
            key: text(&name.monitorDevicePath),
            name: match friendly.trim() {
                "" if laptop => "Built-in screen".into(),
                "" => "Monitor".into(),
                known => known.into(),
            },
            display: text(&display.viewGdiDeviceName),
            adapter: target.adapterId,
            id: target.id,
            laptop,
            x: mode.position.x,
            y: mode.position.y,
            width: mode.width,
            height: mode.height,
            refresh: rate.Numerator as f32 / rate.Denominator.max(1) as f32,
        })
    }
}

/// The handle Windows uses for a display at this moment.
pub fn handle_of(display: &str) -> Option<HMONITOR> {
    struct Search<'a> {
        display: &'a str,
        found: Option<HMONITOR>,
    }
    unsafe extern "system" fn each(
        monitor: HMONITOR,
        _: HDC,
        _: *mut RECT,
        search: LPARAM,
    ) -> BOOL {
        let search = &mut *(search.0 as *mut Search);
        let mut info = MONITORINFOEXW::default();
        info.monitorInfo.cbSize = size_of::<MONITORINFOEXW>() as u32;
        if GetMonitorInfoW(monitor, (&raw mut info).cast()).as_bool()
            && text(&info.szDevice) == search.display
        {
            search.found = Some(monitor);
        }
        true.into()
    }
    let mut search = Search {
        display,
        found: None,
    };
    unsafe {
        let _ = EnumDisplayMonitors(None, None, Some(each), LPARAM(&raw mut search as isize));
    }
    search.found
}
