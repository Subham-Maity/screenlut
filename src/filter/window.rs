//! Which program is in one place of the screen? Only that decides how the filter looks for
//! protected video. Nothing of this is kept or written down.

use std::hash::{DefaultHasher, Hash, Hasher};
use windows::core::PWSTR;
use windows::Win32::Foundation::{CloseHandle, HWND, POINT};
use windows::Win32::System::Threading::*;
use windows::Win32::UI::WindowsAndMessaging::*;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    /// Plays files and never protected video. Its black parts belong to the film.
    Player,
    /// Browsers and apps of the store, which show protected video
    Streams,
    Other,
}

#[derive(Debug, Clone, Copy)]
pub struct Front {
    /// Another film in the same browser has another title, and so another number. Other programs
    /// keep one number for all their windows.
    pub number: u64,
    /// It asks Windows to keep it out of captures
    pub closed: bool,
    pub kind: Kind,
}

const PLAYERS: &[&str] = &[
    "vlc",
    "mpc-hc",
    "mpc-hc64",
    "mpc-be",
    "mpc-be64",
    "mpv",
    "mpvnet",
    "potplayer",
    "potplayermini",
    "potplayermini64",
    "kmplayer",
    "kmplayer64",
    "gom",
    "smplayer",
    "wmplayer",
    "microsoft.media.player",
    "video.ui",
    "kodi",
    "stremio",
    "stremio-shell-ng",
    "plex",
    "jellyfinmediaplayer",
    "screenbox",
];

const STREAMS: &[&str] = &[
    "chrome",
    "msedge",
    "msedgewebview2",
    "firefox",
    "brave",
    "opera",
    "opera_gx",
    "vivaldi",
    "arc",
    "zen",
    "applicationframehost",
    "wwahost",
    "netflix",
    "primevideo",
    "disneyplus",
    "appletv",
    "itunes",
];

pub fn kind_of(program: &str) -> Kind {
    let name = program.to_lowercase();
    let name = name.strip_suffix(".exe").unwrap_or(&name);
    if PLAYERS.contains(&name) {
        Kind::Player
    } else if STREAMS.contains(&name) {
        Kind::Streams
    } else {
        Kind::Other
    }
}

/// The window at a point of the desktop. Our own overlay doesn't count: clicks go through it.
pub fn at(x: i32, y: i32) -> Front {
    unsafe {
        let window = GetAncestor(WindowFromPoint(POINT { x, y }), GA_ROOT);
        let mut affinity = 0;
        let _ = GetWindowDisplayAffinity(window, &mut affinity);
        let mut title = [0u16; 256];
        let length = GetWindowTextW(window, &mut title) as usize;
        let program = program_of(window).unwrap_or_default();
        Front {
            number: number(window.0 as usize, &program, &title[..length]),
            closed: affinity != 0,
            kind: kind_of(&program),
        }
    }
}

/// What is looked at once. Every look can be seen, so an editor must not get a new one with every
/// file and word in its title.
fn number(window: usize, program: &str, title: &[u16]) -> u64 {
    let mut number = DefaultHasher::new();
    match kind_of(program) {
        Kind::Streams => (window, title).hash(&mut number),
        _ if program.is_empty() => window.hash(&mut number),
        _ => program.hash(&mut number),
    }
    number.finish()
}

/// The file name of the program behind a window, such as `vlc.exe`.
pub fn program_of(window: HWND) -> Option<String> {
    unsafe {
        let mut id = 0;
        GetWindowThreadProcessId(window, Some(&mut id));
        let process = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, id).ok()?;
        let mut path = [0u16; 1024];
        let mut length = path.len() as u32;
        let result = QueryFullProcessImageNameW(
            process,
            PROCESS_NAME_WIN32,
            PWSTR(path.as_mut_ptr()),
            &mut length,
        );
        let _ = CloseHandle(process);
        result.ok()?;
        let path = String::from_utf16_lossy(&path[..length as usize]);
        path.rsplit('\\').next().map(str::to_string)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn programs_are_told_apart() {
        assert_eq!(kind_of("VLC.exe"), Kind::Player);
        assert_eq!(kind_of("msedge.exe"), Kind::Streams);
        assert_eq!(kind_of("notepad.exe"), Kind::Other);
        assert_eq!(kind_of(""), Kind::Other);
    }

    #[test]
    fn a_new_title_is_only_new_where_films_are_shown() {
        let (one, two) = (&[1u16][..], &[2u16][..]);
        assert_eq!(number(1, "code.exe", one), number(2, "code.exe", two));
        assert_ne!(number(1, "code.exe", one), number(1, "telegram.exe", one));
        assert_ne!(number(1, "msedge.exe", one), number(1, "msedge.exe", two));
        assert_ne!(number(1, "", one), number(2, "", one));
    }
}
