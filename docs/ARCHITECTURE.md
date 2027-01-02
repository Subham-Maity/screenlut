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
4. **Show.** A window on top of everything shows the result. Mouse and keyboard go through it, and it is left out of every capture, so it doesn't film itself. Menus and tooltips open above it, so Windows reports every new window and the filter goes above it at once (`src/filter/above.rs`).

Each monitor has its own thread and its own Direct3D device. On laptops with two graphics cards it is the card that the monitor is connected to.

There are three qualities:

- **Full** is the one above.
- **Light** uses a simple shader without clarity and grain, and waits a moment between pictures. It is chosen when the graphics share their memory with the processor.
- **Basic** uses the colour matrix of the Windows magnifier. It captures nothing and is the same on every monitor.

## Safety

- The filter reports every 150 ms. After 2 seconds of silence `core` ends it, and the normal picture is back.
- When the size, place or HDR state of a display changes, the filter on it is taken away at once and made again after 1.5 quiet seconds. A capture that ends right after it was opened is not opened again and again.
- The first picture after opening a capture is empty and never shown. If the capture stays completely black, it is compared with the screen, and opened again when only the capture is black (`src/filter/blind.rs`).
- If the graphics driver resets, the filter is started again once and then stays off.
- If the graphics card is busy most of the time, or too few pictures for a film arrive, clarity is left out, then the quality goes down to Light and at last to Basic.
- A large black area in the capture can mean protected video. Films have black bars and dark scenes too, so the overlay only hides for a look when the area stands still for a while, at most a few times, and never over a known video player.
- While the screens are off, asleep or being changed, there is no filter and no monitor is asked for anything. The filter returns 4 seconds after the screens are on, the monitors 5 seconds later (`src/core/power.rs`). A switch of HDR counts as such a change: the filter goes first, then HDR is switched.
- The panic hotkey is handled by `core`. It doesn't wait for the filter, the window or a monitor.

## Monitors

HDR and SDR brightness go through the display configuration of Windows. Brightness, contrast and colours go through DDC/CI, and through WMI for a laptop screen. One thread per monitor, because an answer can take long. Reading everything takes ten seconds and more, so what the user wants always goes first and stops the reading (`src/display/queue.rs`).

Before the first change of a value, the old one is written to `originals.json`. A write is checked by reading the value back. The list of features a monitor claims to have is never read, because that call can crash Windows with some monitors. Each feature is asked for on its own instead, and only what answers sensibly is shown. All of them are in `src/display/feature.rs`.

Some makers put several settings behind one number: one register selects, another one holds the value. The selection is read back before every access, so that a second program can't make a value land in the wrong setting.

One setting can move others. Low blue light, for example, also changes the colour temperature and the brightness of some monitors. Before such a change all of them are saved, and a restore checks all of them again. A monitor that falls silent for a while gets 20 seconds to come back.

`live_changes_go_in_and_come_back` in `src/display/ddc.rs` tries this on the connected monitors. It is not part of the normal tests, because it writes to them.

## Profiles

A profile holds the look, the looks of single monitors, the look for HDR and the monitor values. "Monitor default" is built in and empty. It is a copy, so changes in the window stay apart until they are saved.

An own filter keeps its settings in its file. A look that uses it holds the same settings, so the running filter never has to read the file again. Saving a filter writes the file and every look that uses it (`Settings::sync`), so a filter is the same in all profiles. Changes on top of a filter of the app are saved as an own filter, which holds the ID of that filter and the changes. An exported file leaves out the ID of a filter from a pack (`Library::to_share`).

A release build can hold a pack with more filters. `build.rs` locks the list and every table with XChaCha20-Poly1305 and a new key per build (`src/presets/seal.rs`), and the program opens one table at a time. The key has to be in the program too, so this slows copying down and can't rule it out. Looks from before version 0.4 are turned into own filters once (`src/upgrade.rs`).

Values that were saved in SDR are not written in HDR, and the other way round, because many monitors keep two sets. HDR itself and the volume are never part of a profile.

## Updates

`src/update.rs` reads the newest release from the GitHub API, loads the file that fits the installation, and compares it with `SHA256SUMS.txt`. Then a copy of the program waits until the old one has ended, runs the installer or replaces the file, and starts the new one. Without a click or the daily check nothing goes online.

## Folders

| Folder | What is in it |
|---|---|
| `src/core` | Tray, hotkeys, watchdog, sleep and wake |
| `src/filter` | Capture, shaders, overlay, protected video, timing |
| `src/display` | HDR, DDC/CI, laptop screen, restore |
| `src/color` | Tables, filter recipes, changes, colour wheels, previews |
| `src/profile.rs` | Profiles: filter and monitors together |
| `src/update.rs`, `src/net.rs` | Updates from GitHub |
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
