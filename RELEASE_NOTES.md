This version has a new layout: everything is on one page, and a filter and a monitor can't be mixed up any more.

## What is new

| Before | Now |
|---|---|
| Five tabs, and "All in one" was the last one | One page with three columns: **Filters**, **Filter settings** and **Monitor settings** |
| Brightness and contrast were in two places, and nothing said which was which | **Filter settings** change the colours of the filter. **Monitor settings** are inside the screen itself, like its own buttons |
| A saved filter showed all sliders at 0, and later changes only went into the profile | Click a filter, and its own settings open next to it. **Save filter** keeps them, and every profile with that filter gets them too |
| A filter of the app could be changed, but the change belonged to nothing | It is locked and says so. **Make my own version** gives you a copy where you can change everything |
| No way to begin with nothing | **New filter** begins with the normal picture |
| Clicking another filter lost your changes | ScreenLUT asks whether to save them |
| A menu called "More" | **Rename** and **Delete** are next to the profile. The profile for the start is under **Settings** |

The HDR switch is in **Monitor settings**. Another filter for HDR moved to **Settings**.

**Your profiles look the same as before.** Changes that were only inside a profile become a filter under **My filters**, with the name of that profile. Your old settings are kept once in `settings-before-0.4.json`.

**Please switch HDR inside ScreenLUT** while a filter is on. With the Windows settings or `Win+Alt+B`, turn the filter off first.

## How to update

From 0.3.0 or newer: **Settings**, **Check now**, then **Install and restart**. From an older version: choose **Exit** in the tray menu of ScreenLUT, then run the new installer. Your settings, profiles and filters stay.

## Download

| File | For |
|---|---|
| **`ScreenLUT-windows-x64.msi`** (recommended) | installs for your user and appears in the Windows settings under installed apps |
| `ScreenLUT-windows-x64.exe` | runs without installing |
| `SHA256SUMS.txt` | checksums |

For Windows 10 and 11, 64-bit.

**The files are not signed yet.** Windows may show "Windows protected your PC". Click **More info**, then **Run anyway**. To check a download first, compare the result of this command with `SHA256SUMS.txt`:

```powershell
Get-FileHash .\ScreenLUT-windows-x64.msi
```

## Good to know

- The Start menu, the search and some notifications of Windows are always above every program, so they are shown without the filter.
- Turn the filter off in online games with anti-cheat.
- Protected video, such as in many streaming apps, can't be filtered. ScreenLUT steps aside there.
- If a screen stays black, press `Ctrl+Alt+Shift+Backspace`, then `Win+Ctrl+Shift+B`, and please [tell us](https://github.com/Subham-Maity/screenlut/issues).
- Monitor settings need DDC/CI. Many TVs, docks and adapters don't pass it on.
- Tested on one Windows 11 PC with an NVIDIA card, an Acer and a BenQ monitor. Not tested yet: **Light** on a laptop without a graphics card, AMD and Intel graphics, and Windows 10.
