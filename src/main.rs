#![windows_subsystem = "windows"]
//! Picks the role of this process. Without arguments it is `core`, which opens the window.

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let after = |name: &str| {
        let at = args.iter().position(|a| a == name)?;
        args.get(at + 1).cloned()
    };
    let has = |name: &str| args.iter().any(|a| a == name);
    keep_last_words();

    let page = after("--page");
    let code = match after("--role").as_deref() {
        Some("filter") => screenlut::filter::run(),
        Some("ui") => screenlut::ui::run(page, false),
        // The window alone with made-up values, for pictures of the pages
        _ if has("--demo") => screenlut::ui::run(page, true),
        _ if has("--goodbye") => screenlut::core::goodbye(),
        // A copy of the old version, which puts the new one in its place
        _ if has("--finish-update") => screenlut::update::finish(&args),
        _ => screenlut::core::run(has("--tray"), page, after("--updated")),
    };
    std::process::exit(code);
}

/// Nobody sees the output of a program without a console, so a crash leaves a note in a file.
fn keep_last_words() {
    std::panic::set_hook(Box::new(|info| {
        let place = info
            .location()
            .map(|l| format!("{}:{}", l.file(), l.line()))
            .unwrap_or_default();
        let text = info
            .payload()
            .downcast_ref::<&str>()
            .map(|s| s.to_string())
            .or_else(|| info.payload().downcast_ref::<String>().cloned())
            .unwrap_or_default();
        let note = format!(
            "ScreenLUT {} stopped at {place}: {text}\n",
            env!("CARGO_PKG_VERSION")
        );
        let _ = screenlut::files::write_atomic(
            &screenlut::files::home().join("crash.txt"),
            note.as_bytes(),
        );
    }));
}
