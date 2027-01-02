You can change every filter now, also the ones that come with ScreenLUT.

## What is new

| Before | Now |
|---|---|
| Filters of the app were locked | Light, colour, wheels, single colours and effects work on top of every filter. At 0 a filter looks as it was made |
| You had to make your own version first | Just move a slider. **Save as my filter** keeps your version under **My filters**, and the original stays as it is |
| Changes on top of a filter of the app could get lost | ScreenLUT asks before, and saving a profile saves them as your filter too |
| An exported filter named the "Subham's Fav" below it | The file holds only your own settings. Filters made from scratch are exported completely |
| The "Subham's Fav" filters were readable inside the program | They are encrypted, each one separately, with a new key for every version |

Encryption makes copying these filters hard, not impossible: the program has to open them to use them.

**Your filters and profiles stay as they are.**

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
