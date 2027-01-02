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

<img src="assets/screenshots/filters.png" alt="Profiles at the left, then three columns: filters, the settings of the filter, and the settings of the monitor" width="880" />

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
| click a profile, or press `Ctrl+Alt+P` | brings back its filter and its monitor settings together |
| press `Ctrl+Alt+F` | turns the filter on or off |
| press `Ctrl+Alt+Shift+Backspace` | removes the filter and puts your monitor settings back |
| switch HDR on | uses the filter and monitor values you chose for HDR, if you set some |
| play protected video, such as many streaming apps | steps aside, so that you see the normal picture |
| start a program from your pause list | takes the filter away until you leave it |
| let the screens turn off, or the PC sleep | takes the filter away, and brings it back a few seconds after the screens are on again |
| have a PC without a graphics card of its own | uses a lighter quality by itself |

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
2. **Choose a screen** at the top, or all of them.
3. **Pick a filter.** The screen changes at once, and its settings open next to it. Change what you like, and **Save as my filter** keeps your version.
4. **Save a profile** with a name, for example of the film. Under **Settings**, the app can start with it.
5. **Close the window.** The filter stays on, and the app keeps working in the tray.

Lost? `Ctrl+Alt+Shift+Backspace` always brings the normal picture back.

## Features

### Everything on one page

- **First the screen:** a card for each connected monitor, and one for all of them. The chosen one is marked, so you always know what you change.
- **Filters:** click one, and it is on the screen.
- **Filter settings:** the colours of that filter, right next to it.
- **Monitor settings:** what is inside the screen itself, like its own buttons. So you always know which brightness is which.
- **Reset everything** is always at the top, and **Bring it back** undoes it.

<div align="center">
<img src="assets/screenshots/one-screen.png" alt="Changing only the second screen, with its own filter" width="760" />
</div>

### A profile for every film

- **Holds everything:** which filter is used on each screen, the settings inside the monitors, and another filter for HDR if you want one.
- **Monitor default** is always there: no filter, and every monitor with its own settings.
- **On one screen only:** choose a screen, then **Use a profile here**.
- **Quick to change:** from the list, the tray menu, or with `Ctrl+Alt+P`. The app can start with one of them.

Profiles never switch HDR or change the volume.

### A filter for every mood

- **32 favourites of the developer** in the downloads of this page: "Subham's Fav 1" to "Subham's Fav 32". Change everything on top of them and save your version. Their own recipes stay hidden.
- **Eight starter filters:** Teal and Amber, Warm Evening, Cool Night, Soft Fade, Deep Contrast, Fresh Day, Pale Steel, and Black and White.
- **Your own filters:** begin with a ready filter or with the normal picture. Each filter keeps its own settings, and a saved change reaches every profile that uses it. Export and import them as files. On top of a "Subham's Fav", the file holds only your own settings.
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
- **One monitor or all:** choose it at the top. Laptop screens get their brightness slider too.

The app asks each monitor what it supports and shows only that.

<div align="center">
<img src="assets/screenshots/built-in.png" alt="A filter of the app with its settings, and the monitor settings next to it" width="760" />
</div>

### HDR without the menus

- **One switch per monitor,** and a slider for how bright normal programs are while HDR is on.
- **The same filters in HDR:** highlights keep their brightness.
- **Another filter for HDR:** one filter and one set of monitor values for SDR, another one for HDR. You find it under **Settings**.

### Made to get out of the way

- **Panic hotkey:** works even when the filter or the window hangs.
- **A watchdog:** if the filter stops responding, it is removed after about two seconds.
- **Old values first:** each monitor setting is saved before ScreenLUT changes it for the first time. After a crash, the next start offers to put them back.
- **Nothing left behind:** uninstalling puts your monitor settings back.

### Runs on small laptops too

- **Full** has every effect and the shortest delay.
- **Light** has the same colours with much less work, for PCs whose graphics are part of the processor. Clarity and film grain are left out.
- **Basic** costs nearly nothing and only tints the picture, the same on all screens.
- **Automatic** picks between them. You can change it under **Settings**.

### Updates inside the app

- **Check now** under **Settings** looks for a new version, and **Install and restart** does the rest.
- **Only when you want it:** a daily look for updates is there too, and off until you turn it on.
- **Checked first:** a download is compared with its checksum before it is used.

### Shows what works on your PC

- **Check this PC** tells you in plain words what your graphics card, Windows and monitors can do, with a report to copy for a bug report.

<div align="center">
<img src="assets/screenshots/check.png" alt="Check this PC: a list of what works on this computer" width="760" />
</div>

## Screenshots

| Changing an own filter | Single colours |
|---|---|
| <img src="assets/screenshots/changed.png" alt="A changed filter with the buttons Save filter, Save as new and Undo" /> | <img src="assets/screenshots/single-colours.png" alt="Shade, strength and light of single colours" /> |
| **Monitor default** | **Settings** |
| <img src="assets/screenshots/monitor-default.png" alt="No filter, and every screen with its own settings" /> | <img src="assets/screenshots/settings.png" alt="Settings: start with Windows, quality, updates and more" /> |
| **Nothing is lost by accident** | **Small window** |
| <img src="assets/screenshots/question.png" alt="A question before unsaved changes of a filter would be lost" /> | <img src="assets/screenshots/narrow.png" alt="In a small window the three columns are tabs with the same names" /> |
| **Light theme** | **First start** |
| <img src="assets/screenshots/light.png" alt="Filters in the light theme" /> | <img src="assets/screenshots/welcome.png" alt="Welcome window of the first start" /> |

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
<summary><strong>How should I switch HDR while the filter is on?</strong></summary>

With the switch in ScreenLUT: **3. Screen**, **HDR**. It takes the filter away first and brings it back after about 6 seconds. If you switch HDR in the Windows settings or with `Win+Alt+B`, turn the filter off before. On the test PC the graphics driver restarted when HDR went off while the filter was running.
</details>

<details>
<summary><strong>How do I get my old monitor settings back?</strong></summary>

Press `Ctrl+Alt+Shift+Backspace`, or click **Reset everything** at the top of the window. Give the monitor a few seconds.
</details>

<details>
<summary><strong>Does it need a strong graphics card?</strong></summary>

No. PCs without a graphics card of their own get the **Light** quality, and if even that is too slow, ScreenLUT goes to **Basic** by itself. You can choose under **Settings**, **Quality**.
</details>

<details>
<summary><strong>A monitor stays black after sleep. What can I do?</strong></summary>

Press `Ctrl+Alt+Shift+Backspace` first. If it is still black, press `Win+Ctrl+Shift+B`, which restarts the graphics driver of Windows. Turning the monitor off and on helps too. Since version 0.3.0 ScreenLUT leaves the screens alone while they turn off and wake up. If it still happens, please [open an issue](https://github.com/Subham-Maity/screenlut/issues).
</details>

<details>
<summary><strong>How do I update?</strong></summary>

From version 0.3.0 on: **Settings**, **Check now**, **Install and restart**. From an older version: choose **Exit** in the tray menu, then run the new installer once. Your settings, profiles and filters stay.
</details>

<details>
<summary><strong>Does it send my data anywhere?</strong></summary>

No. There is no telemetry. It only contacts GitHub to look for an update, when you click or after you turned on the daily check.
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

The "Subham's Fav" filters in the downloads are not part of this repository and not under the MIT License. They are encrypted inside the program. That makes copying them hard, not impossible, because the program has to open them to use them.
