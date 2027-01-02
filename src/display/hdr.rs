//! HDR on and off, and the brightness of SDR programs while it is on.
//!
//! Part of the method comes from gtrak/game_mode_switcher (MIT), see THIRD-PARTY.md.

use super::targets::{header, Target};
use std::time::{Duration, Instant};
use windows::Win32::Devices::Display::*;

// Newer than the headers of this crate
const GET_COLOR_2: i32 = 15;
const SET_HDR: i32 = 16;
/// Not documented by Microsoft. Several free tools use it. When it fails, the slider is hidden.
const SET_WHITE: i32 = 0xFFFF_FFEE_u32 as i32;

/// The filter was closed a moment ago, and the graphics driver has to be done with it. Switching
/// HDR off while it was running reset the driver.
const AFTER_FILTER: Duration = Duration::from_millis(1000);

pub const WHITE_RANGE: (i32, i32) = (80, 480);

#[repr(C)]
#[derive(Default)]
struct Color2 {
    header: DISPLAYCONFIG_DEVICE_INFO_HEADER,
    bits: u32,
    encoding: i32,
    bits_per_channel: u32,
    /// 0 SDR, 1 SDR with managed colours, 2 HDR
    mode: u32,
}

#[repr(C)]
struct Switch {
    header: DISPLAYCONFIG_DEVICE_INFO_HEADER,
    on: u32,
}

#[repr(C)]
struct White {
    header: DISPLAYCONFIG_DEVICE_INFO_HEADER,
    level: u32,
    last: u8,
}

const _: () =
    assert!(size_of::<Color2>() == 36 && size_of::<Switch>() == 24 && size_of::<White>() == 28);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct State {
    pub supported: bool,
    pub on: bool,
    /// Windows knows the newer calls, which can't be mixed up with managed SDR colours
    newer: bool,
}

pub fn state(t: &Target) -> Option<State> {
    unsafe {
        let mut new = Color2 {
            header: header(GET_COLOR_2, size_of::<Color2>(), t.adapter, t.id),
            ..Default::default()
        };
        if DisplayConfigGetDeviceInfo(&mut new.header) == 0 {
            return Some(State {
                supported: new.bits & (1 << 4) != 0,
                on: new.mode == 2,
                newer: true,
            });
        }
        let mut old = DISPLAYCONFIG_GET_ADVANCED_COLOR_INFO {
            header: header(
                DISPLAYCONFIG_DEVICE_INFO_GET_ADVANCED_COLOR_INFO.0,
                size_of::<DISPLAYCONFIG_GET_ADVANCED_COLOR_INFO>(),
                t.adapter,
                t.id,
            ),
            ..Default::default()
        };
        (DisplayConfigGetDeviceInfo(&mut old.header) == 0).then(|| older_state(old.Anonymous.value))
    }
}

/// Before Windows 11 24H2 one bit means both HDR and managed SDR colours. A second bit tells
/// them apart.
fn older_state(bits: u32) -> State {
    let (supported, on, managed) = (bits & 1 != 0, bits & 2 != 0, bits & 4 != 0);
    State {
        supported: supported && !managed,
        on: on && !managed,
        newer: false,
    }
}

/// Switches and waits until Windows reports the new state.
pub fn set(t: &Target, on: bool) -> Result<(), String> {
    let now = state(t).ok_or("Windows doesn't tell whether HDR is on.")?;
    if now.on == on {
        return Ok(());
    }
    if on && !now.supported {
        return Err("This monitor doesn't support HDR.".into());
    }
    let kind = if now.newer {
        SET_HDR
    } else {
        DISPLAYCONFIG_DEVICE_INFO_SET_ADVANCED_COLOR_STATE.0
    };
    let request = Switch {
        header: header(kind, size_of::<Switch>(), t.adapter, t.id),
        on: on as u32,
    };
    std::thread::sleep(AFTER_FILTER);
    let code = unsafe { DisplayConfigSetDeviceInfo(&request.header) };
    if code != 0 {
        return Err(format!("Windows refused to change HDR (error {code})."));
    }
    let start = Instant::now();
    while start.elapsed() < Duration::from_secs(3) {
        if state(t).is_some_and(|s| s.on == on) {
            return Ok(());
        }
        std::thread::sleep(Duration::from_millis(50));
    }
    Err("HDR didn't change. Try the switch in the Windows settings.".into())
}

pub fn white_nits(t: &Target) -> Option<f32> {
    let mut level = DISPLAYCONFIG_SDR_WHITE_LEVEL {
        header: header(
            DISPLAYCONFIG_DEVICE_INFO_GET_SDR_WHITE_LEVEL.0,
            size_of::<DISPLAYCONFIG_SDR_WHITE_LEVEL>(),
            t.adapter,
            t.id,
        ),
        ..Default::default()
    };
    let ok = unsafe { DisplayConfigGetDeviceInfo(&mut level.header) } == 0;
    (ok && level.SDRWhiteLevel > 0).then_some(level.SDRWhiteLevel as f32 * 80.0 / 1000.0)
}

pub fn set_white_nits(t: &Target, nits: i32) -> Result<(), String> {
    let nits = nits.clamp(WHITE_RANGE.0, WHITE_RANGE.1);
    let request = White {
        header: header(SET_WHITE, size_of::<White>(), t.adapter, t.id),
        level: (nits * 1000 / 80) as u32,
        last: 1,
    };
    let code = unsafe { DisplayConfigSetDeviceInfo(&request.header) };
    if code == 0 {
        Ok(())
    } else {
        Err(format!(
            "Windows refused to change the SDR brightness (error {code})."
        ))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn managed_sdr_colours_are_not_hdr() {
        assert!(older_state(0b011).on);
        assert!(!older_state(0b111).on);
        assert!(!older_state(0b001).on);
        assert!(older_state(0b001).supported);
        assert!(!older_state(0b000).supported);
    }
}
