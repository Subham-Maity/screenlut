//! The process that is always there: tray, hotkeys, monitors, settings, and the watchdog over the
//! other two. Its main thread never waits for anything, so the panic hotkey always works.

mod actions;
mod app;
mod child;
mod foreground;
mod hotkeys;
mod power;
pub mod startup;
mod tray;
mod watchdog;

pub use hotkeys::parse as parse_hotkey;

use crate::display::manager::Report;
use crate::ipc::FromFilter;
use crate::state::FromUi;
use app::App;
use std::cell::RefCell;
use windows::core::{w, PCWSTR};
use windows::Win32::Foundation::*;
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::System::Threading::*;
use windows::Win32::UI::WindowsAndMessaging::*;

/// The names of our window and of the mark that a copy is running. A debug build with a settings
/// folder of its own runs next to the installed program.
fn names() -> (PCWSTR, PCWSTR) {
    if cfg!(debug_assertions) && std::env::var_os("SCREENLUT_HOME").is_some() {
        return (w!("ScreenLUT.Core.Test"), w!("Local\\ScreenLUT.Core.Test"));
    }
    (w!("ScreenLUT.Core"), w!("Local\\ScreenLUT.Core"))
}

/// Messages to our own window
const WAKE: u32 = WM_APP + 1;
const OPEN: u32 = WM_APP + 2;
const FRONT: u32 = WM_APP + 3;
const GOODBYE: u32 = WM_APP + 4;

/// Timers of our own window
const TICK: usize = 1;
const SETTLE: usize = 2;
const SAVE: usize = 3;
const UNINSTALL: usize = 4;
const LEAVE: usize = 5;
const AWAKE: usize = 6;
const CALM: usize = 7;

/// What other threads report.
pub enum Event {
    Filter(u64, FromFilter),
    FilterGone(u64),
    Ui(u64, FromUi),
    UiGone(u64),
    Display(Report),
}

thread_local! {
    static APP: RefCell<Option<App>> = const { RefCell::new(None) };
}

/// Runs `f` with the app, unless the app itself caused this message.
fn with_app(f: impl FnOnce(&mut App)) -> bool {
    APP.with(|app| match app.try_borrow_mut() {
        Ok(mut app) => app.as_mut().map(f).is_some(),
        Err(_) => false,
    })
}

unsafe extern "system" fn answer(window: HWND, message: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    match message {
        WAKE => {
            with_app(App::read_events);
        }
        OPEN => {
            with_app(|app| app.open_window(None));
        }
        FRONT => {
            with_app(App::front_changed);
        }
        GOODBYE => {
            with_app(App::goodbye);
        }
        WM_CLOSE => {
            with_app(App::leave);
        }
        WM_HOTKEY => {
            with_app(|app| app.hotkey(w.0));
        }
        WM_TIMER => {
            with_app(|app| app.timer(w.0));
        }
        // Resolution, HDR, a cable: wait until it is quiet, then look again
        WM_DISPLAYCHANGE | WM_DEVICECHANGE => {
            with_app(|app| app.displays_moved(message == WM_DISPLAYCHANGE));
        }
        WM_POWERBROADCAST => {
            if let Some(news) = power::read(w, l) {
                with_app(|app| app.power(news));
            }
            return LRESULT(1);
        }
        WM_QUERYENDSESSION => return LRESULT(1),
        WM_ENDSESSION => {
            // An installer that replaces the program asks in the same way, but Windows goes on
            let only_us = l.0 as u32 & ENDSESSION_CLOSEAPP != 0;
            if w.0 != 0 {
                with_app(if only_us {
                    App::leave
                } else {
                    App::windows_ends
                });
            }
        }
        _ => return DefWindowProcW(window, message, w, l),
    }
    LRESULT(0)
}

/// Another copy is already running: it opens its window and this one ends.
fn hand_over(tray_only: bool) -> bool {
    unsafe {
        let Ok(mutex) = CreateMutexW(None, true, names().1) else {
            return false;
        };
        if GetLastError() != ERROR_ALREADY_EXISTS {
            // Held until the process ends
            let _ = mutex;
            return false;
        }
        if let (Ok(window), false) = (FindWindowW(names().0, None), tray_only) {
            let mut id = 0;
            GetWindowThreadProcessId(window, Some(&mut id));
            let _ = AllowSetForegroundWindow(id);
            let _ = PostMessageW(Some(window), OPEN, WPARAM(0), LPARAM(0));
        }
        true
    }
}

/// For the uninstaller: everything back to how it was, then the end.
pub fn goodbye() -> i32 {
    let Ok(window) = (unsafe { FindWindowW(names().0, None) }) else {
        return start(Start::Goodbye);
    };
    unsafe {
        let mut id = 0;
        GetWindowThreadProcessId(window, Some(&mut id));
        let process = OpenProcess(PROCESS_SYNCHRONIZE, false, id);
        let _ = PostMessageW(Some(window), GOODBYE, WPARAM(0), LPARAM(0));
        if let Ok(process) = process {
            WaitForSingleObject(process, 30_000);
            let _ = CloseHandle(process);
        }
    }
    0
}

/// `page` opens the window there. Without `tray_only` the window opens in any case.
/// `updated` says how an update went.
pub fn run(tray_only: bool, page: Option<String>, updated: Option<String>) -> i32 {
    if hand_over(tray_only) {
        return 0;
    }
    start(match updated {
        Some(how) => Start::Updated(how == "ok"),
        None if tray_only => Start::Tray,
        None => Start::Window(page),
    })
}

enum Start {
    Tray,
    Window(Option<String>),
    Updated(bool),
    Goodbye,
}

fn start(how: Start) -> i32 {
    let window = unsafe {
        let Ok(instance) = GetModuleHandleW(None) else {
            return 1;
        };
        let class = WNDCLASSW {
            lpfnWndProc: Some(answer),
            hInstance: instance.into(),
            lpszClassName: names().0,
            ..Default::default()
        };
        RegisterClassW(&class);
        // A real window that is never shown: messages about displays and the end of Windows don't
        // reach message-only windows
        CreateWindowExW(
            WS_EX_TOOLWINDOW,
            names().0,
            w!("ScreenLUT"),
            WS_POPUP,
            0,
            0,
            0,
            0,
            None,
            None,
            Some(instance.into()),
            None,
        )
    };
    let Ok(window) = window else { return 1 };
    let _watch = power::Watch::new(window);
    let Ok(app) = App::new(window) else { return 1 };
    APP.set(Some(app));
    with_app(|app| {
        if let Start::Goodbye = how {
            // The list of monitors arrives in a moment
            app.timer_in(UNINSTALL, 1500);
            return;
        }
        app.start();
        match how {
            Start::Window(page) => app.open_window(page),
            Start::Updated(well) => app.after_update(well),
            Start::Tray | Start::Goodbye => {}
        }
    });

    let mut message = MSG::default();
    unsafe {
        while GetMessageW(&mut message, None, 0, 0).as_bool() {
            let _ = TranslateMessage(&message);
            DispatchMessageW(&message);
            with_app(App::read_tray);
        }
    }
    // Removes the tray icon before the process ends
    APP.set(None);
    0
}
