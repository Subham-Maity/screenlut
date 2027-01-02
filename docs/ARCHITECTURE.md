# Architecture

One program, started in three roles:

| Role | Job | Runs |
|---|---|---|
| `core` | Tray, hotkeys, monitors, settings, and the watchdog over the other two | always |
| `filter` | Captures the screens, filters them, shows the result | while the filter is on |
| `ui` | The window | while it is open |

They talk in JSON lines over the input and output of the child process. If `core` ends for any reason, Windows ends the other two with it, so a filter can't stay on without somebody watching it.

## The filter

1. **Capture.** Desktop Duplication gives a copy of each monitor on the graphics card. Where it doesn't work, Windows Graphics Capture is used.
2. **Colour.** A pixel shader looks every pixel up in a table of 33 x 33 x 33 colours, with tetrahedral interpolation.
3. **HDR.** The brightness of a pixel is compressed into the SDR range with one factor for all three channels, looked up, and expanded again. So one table works for both, and highlights keep their brightness.
4. **Show.** A window on top of everything shows the result. Mouse and keyboard go through it, and it is left out of every capture, so it doesn't film itself.

Each monitor has its own thread and its own Direct3D device. On laptops with two graphics cards it is the card that the monitor is connected to.

The **basic look** uses the colour matrix of the Windows magnifier instead.

## Safety

- The filter reports every 150 ms. After 600 ms of silence `core` ends it, and the normal picture is back.
- If the graphics driver resets, the filter is started again once and then stays off.
- If too many pictures come late for 2 seconds, clarity is left out. If that isn't enough, the filter turns itself off and offers the basic look.
- A picture that is black in the capture means protected video. The overlay hides itself and looks again now and then.
- The panic hotkey is handled by `core`. It doesn't wait for the filter, the window or a monitor.

## Monitors

HDR and SDR brightness go through the display configuration of Windows. Brightness, contrast and colours go through DDC/CI, and through WMI for a laptop screen. One thread per monitor, because an answer can take long.

Before the first change of a value, the old one is written to `originals.json`. A write is checked by reading the value back. The list of features a monitor claims to have is never read, because that call can crash Windows with some monitors. Each feature is asked for on its own instead, and only what answers sensibly is shown. All of them are in `src/display/feature.rs`.

Some makers put several settings behind one number: one register selects, another one holds the value. The selection is read back before every access, so that a second program can't make a value land in the wrong setting.

One setting can move others. Low blue light, for example, also changes the colour temperature and the brightness of some monitors. Before such a change all of them are saved, and a restore checks all of them again. A monitor that falls silent for a while gets 20 seconds to come back.

`live_changes_go_in_and_come_back` in `src/display/ddc.rs` tries this on the connected monitors. It is not part of the normal tests, because it writes to them.

## Profiles

A profile holds the look, the looks of single monitors, auto mode and the monitor values. It is a copy, so changes in the window stay apart until they are saved. Values that were saved in SDR are not written in HDR, and the other way round, because many monitors keep two sets. HDR itself and the volume are never part of a profile.

## Folders

| Folder | What is in it |
|---|---|
| `src/core` | Tray, hotkeys, watchdog, auto mode |
| `src/filter` | Capture, shaders, overlay, protected video, timing |
| `src/display` | HDR, DDC/CI, laptop screen, restore |
| `src/color` | Tables, filter recipes, changes, colour wheels, previews |
| `src/profile.rs` | Profiles: filter, monitors and auto mode together |
| `src/presets` | Starter filters, own presets, import and export |
| `src/ui` | The window |
| `src/shaders` | HLSL |
| `filters/starter` | The starter filters as readable recipes |

## Building from source

You need Windows 10 or 11, [Rust](https://rustup.rs) and the Visual Studio C++ build tools.

```
cargo run
cargo test
```

`tools/release.ps1` builds the program and the installer. It also needs Python and the WiX Toolset 3.14.

## Filters that are not in this repository

The releases contain filters of the author. They are added when the program is built: `SCREENLUT_PACK` names a file with them, and `build.rs` puts it into the program. Without it the app works the same and shows only the starter filters and your own. The app has no button to export them, but that is not a safe: somebody with the right knowledge can read them or copy the look from the screen.
