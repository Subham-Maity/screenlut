<div align="center">

<img src="assets/icon.png" alt="ScreenLUT logo" width="80" />

# ScreenLUT

**Free, open-source app that gives every film on your PC a cinema look, in any player and any browser.**

Pick a colour filter, and the whole screen changes at once. Control your monitor and HDR from the same window.<br/>
Runs on Windows 10 and 11. No account, no subscription, no admin rights.

[![Release](https://img.shields.io/github/v/release/Subham-Maity/screenlut?label=release&color=e2b05e)](https://github.com/Subham-Maity/screenlut/releases)
[![CI](https://img.shields.io/github/actions/workflow/status/Subham-Maity/screenlut/ci.yml?label=build)](https://github.com/Subham-Maity/screenlut/actions)
[![License: MIT](https://img.shields.io/badge/license-MIT-blue.svg)](LICENSE)
![Platform](https://img.shields.io/badge/platform-Windows%2010%20%7C%2011-informational)

[**Download**](#download) ·
[**Quick start**](#quick-start) ·
[**Features**](#features) ·
[**Good to know**](#good-to-know) ·
[**FAQ**](#faq)

<img src="assets/screenshots/filters.png" alt="My setup: profiles at the left, ready filters in the middle, and a live preview of before and after at the right" width="880" />

</div>

## What is ScreenLUT?

Films get their mood from colour grading. Editors save such a look as a table of colours, a **LUT**. ScreenLUT puts one over your whole screen, so it works with every player, every website and every file, without changing the film.

It also talks to the monitor itself. Brightness, contrast, gamma, colours, black level and more are sliders in a window, not buttons behind the screen.

**Use it to:**

- Give a flat-looking film more depth, warmth or contrast with one click
- Save a whole setup for a film or a series as a **profile**, and bring it back with one click
- Grade colours like an editor, with wheels for shadows, midtones and highlights
- Watch at night with softer light and darker corners
- Use your own `.cube` LUTs on everything you watch
- Change brightness, gamma or low blue light of all monitors from one place
- Switch HDR on and have the right look and brightness follow by themselves

> **Small by design.** One file of about 14 MB, with all filters inside. In the tray it needs about 6 MB of RAM and no measurable processor time, with the window open about 110 MB. <sub>Memory measured on Windows 11 with the filter off, version 0.1.0.</sub>

## What happens when…

| You | ScreenLUT |
|---|---|
| click a filter | changes all screens at once, and mouse and keyboard work as before |
| click a profile, or press `Ctrl+Alt+P` | brings back its filter, monitor settings and auto mode together |
| press `Ctrl+Alt+F` | turns the filter on or off |
| press `Ctrl+Alt+Shift+Backspace` | removes the filter and puts your monitor settings back |
| switch HDR on | uses the filter and monitor values you chose for HDR, if auto mode is on |
| play protected video, such as many streaming apps | steps aside, so that you see the normal picture |
| start a program from your pause list | takes the filter away until you leave it |
| have a PC that is too slow for it | turns the filter off and offers a lighter one |

## Download

| File | For |
|---|---|
| **`ScreenLUT-windows-x64.msi`** (recommended) | installs for your user, with a start menu entry and a clean uninstall in the Windows settings |
| `ScreenLUT-windows-x64.exe` | runs without installing |
| `SHA256SUMS.txt` | checksums of both files |

**[Get the latest release →](https://github.com/Subham-Maity/screenlut/releases/latest)**

Windows may warn you the first time, because the files are not signed. Click **More info**, then **Run anyway**.

## Quick start

1. **Install and open it.** The window opens, and a small icon appears in the tray.
2. **Pick a filter** in the **Filter** tab. The screen changes at once, and the preview shows before and after.
3. **Make it yours** with the other steps and tabs. Every setting says what it does.
4. **Save it as a profile** with a name, for example of the film. **Make default** starts the app with it.
5. **Close the window.** The filter stays on, and the app keeps working in the tray.

Lost? `Ctrl+Alt+Shift+Backspace` always brings the normal picture back.

## Features

### One page for everything

- **Four tabs:** **Filter**, **Monitors**, **Auto mode**, and **All in one** with the three side by side.
- **Notes everywhere:** each tab and each setting tells you what it changes.

<div align="center">
<img src="assets/screenshots/all.png" alt="All in one: filter, monitors and auto mode side by side" width="760" />
</div>

### A profile for every film

- **Holds everything:** the filter with your changes, the settings of each monitor, and auto mode.
- **Per monitor:** the same look everywhere, a different one on each screen, or only one screen.
- **A default:** the profile that ScreenLUT starts with.
- **Quick to change:** from the list, the tray menu, or with `Ctrl+Alt+P`.

Profiles never switch HDR or change the volume.

### A filter for every mood

- **32 favourites of the developer** in the downloads of this page: "Subham's Fav 1" to "Subham's Fav 32". Use them, change them, and save your version.
- **Eight starter filters:** Teal and Amber, Warm Evening, Cool Night, Soft Fade, Deep Contrast, Fresh Day, Pale Steel, and Black and White.
- **Your own filters:** save a look with a name, and export or import it as a file.
- **Your own LUTs:** import `.cube` files from your editing program.

### Colour grading as in film editing

- **Colour wheels** for shadows, midtones, highlights and the whole picture.
- **Light and colour:** brightness, contrast, gamma, highlights, shadows, white and black level, saturation, warmth, tint, red, green and blue.
- **Single colours:** change shade, strength and light of six colours one by one.
- **Effects:** clarity, dark corners and film grain.
- **Live preview:** before and after on a sample, on your own picture, or on what a monitor shows right now.

<div align="center">
<img src="assets/screenshots/wheels.png" alt="Colour wheels for shadows, midtones, highlights and the whole picture" width="760" />
</div>

### Every setting your monitor gives away

- **Picture:** brightness, contrast, gamma, sharpness, backlight and picture modes.
- **Colour:** colour preset, saturation, hue, and red, green and blue.
- **Fine settings:** black level of each colour, and strength and shade of six colours one by one.
- **Screen:** the volume of the monitor.
- **More on Acer monitors:** black boost, low blue light, Over Drive, colour temperature, picture modes and the refresh rate display.
- **All monitors at once:** each one has its own card. Laptop screens get their brightness slider too.

The app asks each monitor what it supports and shows only that.

<div align="center">
<img src="assets/screenshots/monitors.png" alt="Monitors tab with HDR, picture and colour settings for each monitor" width="760" />
</div>

### HDR without the menus

- **One switch per monitor,** and a slider for how bright normal programs are while HDR is on.
- **The same filters in HDR:** highlights keep their brightness.
- **Auto mode:** one look and one set of monitor values for SDR, another one for HDR.

<div align="center">
<img src="assets/screenshots/auto.png" alt="Auto mode with one look for SDR and one for HDR" width="760" />
</div>

### Made to get out of the way

- **Panic hotkey:** works even when the filter or the window hangs.
- **A watchdog:** if the filter stops responding, it is removed in under a second.
- **Old values first:** each monitor setting is saved before ScreenLUT changes it for the first time. After a crash, the next start offers to put them back.
- **Nothing left behind:** uninstalling puts your monitor settings back.

### Shows what works on your PC

- **Check this PC** tells you in plain words what your graphics card, Windows and monitors can do, with a report to copy for a bug report.

<div align="center">
<img src="assets/screenshots/check.png" alt="Check this PC: a list of what works on this computer" width="760" />
</div>

## Screenshots

| Light and colour | Single colours |
|---|---|
| <img src="assets/screenshots/light-and-colour.png" alt="Sliders for light and colour" /> | <img src="assets/screenshots/single-colours.png" alt="Shade, strength and light of single colours" /> |
| **Hotkeys** | **App settings** |
| <img src="assets/screenshots/hotkeys.png" alt="Hotkeys page" /> | <img src="assets/screenshots/app.png" alt="App settings: start with Windows, updates and more" /> |
| **Light theme** | **First start** |
| <img src="assets/screenshots/light.png" alt="Filter tab in the light theme" /> | <img src="assets/screenshots/welcome.png" alt="Welcome window of the first start" /> |

<sub>Screenshots show sample data.</sub>

## Good to know

- **Online games:** turn the filter off in games with anti-cheat. ScreenLUT never touches other programs, but some anti-cheat tools don't like any window on top of a game. Add such games to the pause list.
- **Protected video:** many streaming apps don't allow their picture to be captured. ScreenLUT can't filter it and doesn't try to get around the protection.
- **A small delay:** a filtered picture arrives a little later than the original. You won't see it in a film, but you may feel it in a fast game.
- **Monitors differ:** brightness and the other monitor settings need **DDC/CI**. Look for it in the menu of your monitor. Many TVs, docks and adapters don't pass it on.
- **Tested on:** one Windows 11 PC with an NVIDIA card, an Acer and a BenQ monitor. Reports from other PCs are very welcome.

## FAQ

<details>
<summary><strong>Is it free?</strong></summary>

Yes. It is open source under the MIT License, with no paid plan and no account.
</details>

<details>
<summary><strong>Does it work with Netflix and other streaming services?</strong></summary>

If the service protects its picture, no. Windows gives other programs a black picture then. ScreenLUT notices that and steps aside. Services and videos without that protection work.
</details>

<details>
<summary><strong>Does it change my films or my files?</strong></summary>

No. It only changes what you see. Screenshots and recordings show the normal picture too.
</details>

<details>
<summary><strong>A setting of my monitor is missing. Why?</strong></summary>

Every maker decides what a PC may control. ScreenLUT shows each setting it knows that your monitor answers to. Makers hide some settings behind numbers of their own, and so far only those of Acer are known. [Open an issue](https://github.com/Subham-Maity/screenlut/issues) if you know more about yours.
</details>

<details>
<summary><strong>A setting jumps back or is greyed out by the monitor. What can I do?</strong></summary>

Many monitors lock settings in HDR or in some picture modes. Switch to the **User** mode of the monitor, or turn HDR off. Close the program of the monitor maker too, because two programs can get in each other's way.
</details>

<details>
<summary><strong>How do I get my old monitor settings back?</strong></summary>

Press `Ctrl+Alt+Shift+Backspace`, or click **Reset everything** in **My setup**. Give the monitor a few seconds.
</details>

<details>
<summary><strong>Does it need a strong graphics card?</strong></summary>

No, but the card has to work for every new picture. If it can't keep up, ScreenLUT turns the filter off and offers the **basic look**, which costs nearly nothing and has fewer effects.
</details>

<details>
<summary><strong>Does it send my data anywhere?</strong></summary>

No. There is no telemetry. It only contacts GitHub when you ask it to look for an update.
</details>

<details>
<summary><strong>Why can't I export "Subham's Fav" filters?</strong></summary>

They are the developer's own work and come with the app, so there is no export button for them. You can change them and save the result in a profile. They are not in this repository, so a version you build yourself has only the starter filters.
</details>

<details>
<summary><strong>Can I add a filter to the app?</strong></summary>

Yes, the starter filters are small readable files in [`filters/starter`](filters/starter). See [contributing](CONTRIBUTING.md).
</details>

## Documentation

| Guide | What it covers |
|---|---|
| [Architecture](docs/ARCHITECTURE.md) | How the filter, HDR, monitors and safety work, building from source |
| [Contributing](CONTRIBUTING.md) | Reporting problems, adding filters, sending changes |
| [Security](SECURITY.md) | What the app can and can't do, reporting a problem |
| [Third-party work](THIRD-PARTY.md) | Projects that ScreenLUT builds on |

## Contributing

Bug reports, ideas and pull requests are welcome. [Open an issue](https://github.com/Subham-Maity/screenlut/issues), best with the report of **Check this PC**. If ScreenLUT makes your film nights better, a star helps other people find it.

ScreenLUT is written in Rust with [egui](https://github.com/emilk/egui) and Direct3D 11. To build it yourself, see [building from source](docs/ARCHITECTURE.md#building-from-source).

## License

[MIT](LICENSE) © [Subham Maity](https://github.com/Subham-Maity)

The "Subham's Fav" filters in the downloads are not part of this repository and not under the MIT License.
