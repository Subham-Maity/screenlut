This version fixes the grey screen after switching HDR, the dark flash of the filter, and the stop of the film when you pick another filter.

## What was fixed

| Problem | Cause | Now |
|---|---|---|
| After switching HDR on, a grey picture covered the screen and stayed | Windows gave only black pictures of the screen, and ScreenLUT put them over everything | The filter goes away before HDR is switched and comes back after about 6 seconds. Black pictures of a screen that isn't black are noticed, and the capture starts again |
| The graphics driver restarted when HDR went off | On the test PC it happened while the filter was running, and not without it | The filter is closed first, also when HDR is turned off as Windows shuts down |
| The filter hung after a change of the display | It opened the capture again every few milliseconds, without end | It waits until the display is quiet, then starts again |
| A short dark flash when the filter started, or when a player went to full screen | The first picture that Windows gives is empty, and it was shown | It is never shown |
| The film stopped for a moment when you picked another filter | The film waited while the new filter was calculated | The film goes on, and the new filter appears when it is ready |
| The monitor could be dark for a long time after switching HDR | Not proven. ScreenLUT asked the monitor for its settings in the same moment | It asks nothing until some seconds after the switch |

**Please switch HDR inside ScreenLUT** (**3. Screen**, **HDR**) while a filter is on. With the Windows settings or `Win+Alt+B`, ScreenLUT can't close the filter in time. Turn the filter off first in that case.

## How to update

From 0.3.0: **Settings**, **Check now**, then **Install and restart**. From an older version: choose **Exit** in the tray menu of ScreenLUT, then run the new installer. Your settings, profiles and filters stay.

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

- Turn the filter off in online games with anti-cheat.
- Protected video, such as in many streaming apps, can't be filtered. ScreenLUT steps aside there.
- If a screen stays black, press `Ctrl+Alt+Shift+Backspace`, then `Win+Ctrl+Shift+B`, and please [tell us](https://github.com/Subham-Maity/screenlut/issues).
- Monitor settings need DDC/CI. Many TVs, docks and adapters don't pass it on.
- Tested on one Windows 11 PC with an NVIDIA card, an Acer and a BenQ monitor. Not tested yet: **Light** on a laptop without a graphics card, AMD and Intel graphics, and Windows 10.
