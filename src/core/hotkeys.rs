//! Hotkeys that work in every program.

use crate::state::{Action, Hotkeys};
use windows::Win32::Foundation::HWND;
use windows::Win32::UI::Input::KeyboardAndMouse::*;

/// Names of keys that are not letters, digits or F keys.
const NAMED: &[(&str, VIRTUAL_KEY)] = &[
    ("Backspace", VK_BACK),
    ("Tab", VK_TAB),
    ("Enter", VK_RETURN),
    ("Space", VK_SPACE),
    ("Insert", VK_INSERT),
    ("Delete", VK_DELETE),
    ("Home", VK_HOME),
    ("End", VK_END),
    ("PageUp", VK_PRIOR),
    ("PageDown", VK_NEXT),
    ("Left", VK_LEFT),
    ("Right", VK_RIGHT),
    ("Up", VK_UP),
    ("Down", VK_DOWN),
];

/// "Ctrl+Alt+F" as modifiers and key. At least Ctrl, Alt or Win has to be part of it, unless it
/// is an F key: a plain letter would be missing everywhere else.
pub fn parse(text: &str) -> Option<(HOT_KEY_MODIFIERS, u32)> {
    let mut modifiers = HOT_KEY_MODIFIERS(0);
    let mut key = None;
    for part in text.split('+').map(str::trim) {
        match part {
            "Ctrl" => modifiers |= MOD_CONTROL,
            "Alt" => modifiers |= MOD_ALT,
            "Shift" => modifiers |= MOD_SHIFT,
            "Win" => modifiers |= MOD_WIN,
            _ if key.is_some() => return None,
            _ => key = Some(key_code(part)?),
        }
    }
    let key = key?;
    let is_f_key = (VK_F1.0 as u32..=VK_F24.0 as u32).contains(&key);
    let strong = modifiers & (MOD_CONTROL | MOD_ALT | MOD_WIN) != HOT_KEY_MODIFIERS(0);
    (strong || is_f_key).then_some((modifiers, key))
}

fn key_code(name: &str) -> Option<u32> {
    if let [c] = name.as_bytes() {
        if c.is_ascii_uppercase() || c.is_ascii_digit() {
            return Some(*c as u32);
        }
    }
    if let Some(n) = name.strip_prefix('F').and_then(|n| n.parse::<u32>().ok()) {
        return (1..=24).contains(&n).then(|| VK_F1.0 as u32 + n - 1);
    }
    NAMED
        .iter()
        .find(|(n, _)| *n == name)
        .map(|(_, key)| key.0 as u32)
}

/// Registers all hotkeys and gives back the ones that another program already has.
pub fn register(window: HWND, hotkeys: &Hotkeys) -> Vec<Action> {
    unregister(window);
    let mut taken = Vec::new();
    for (id, action) in Action::ALL.into_iter().enumerate() {
        let text = hotkeys.get(action);
        if text.is_empty() {
            continue;
        }
        let done = parse(text).is_some_and(|(modifiers, key)| unsafe {
            RegisterHotKey(Some(window), id as i32, modifiers | MOD_NOREPEAT, key).is_ok()
        });
        if !done {
            taken.push(action);
        }
    }
    taken
}

pub fn unregister(window: HWND) {
    for id in 0..Action::ALL.len() {
        unsafe {
            let _ = UnregisterHotKey(Some(window), id as i32);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hotkeys_are_read() {
        let keys = Hotkeys::default();
        assert!(Action::ALL.iter().all(|a| parse(keys.get(*a)).is_some()));
        assert_eq!(
            parse("Ctrl+Alt+F"),
            Some((MOD_CONTROL | MOD_ALT, b'F' as u32))
        );
        assert_eq!(parse("F9"), Some((HOT_KEY_MODIFIERS(0), VK_F9.0 as u32)));
        for bad in [
            "",
            "F",
            "Shift+A",
            "Ctrl",
            "Ctrl+A+B",
            "Ctrl+Hello",
            "Ctrl+F25",
        ] {
            assert!(parse(bad).is_none(), "{bad}");
        }
    }
}
