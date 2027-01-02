This version fixes sudden changes of brightness, contrast and colours, also while you only type or work.

## What was fixed

| Problem | Cause | Now |
|---|---|---|
| Colours jumped for a moment at menus, tooltips and suggestions | They opened above the filter and were seen without it, 0.26 seconds in the middle on the test PC and up to half a second | Windows reports every new window, and the filter goes above it in a few milliseconds |
| Brightness, contrast and gamma of the monitor changed 7 to 20 seconds after you picked a profile, one after another | ScreenLUT first read every setting of the monitor, which takes long | Your choice goes first. On two test monitors the values were in after 0.9 to 1.7 seconds |
| A reset right after a profile could leave values of the profile behind | The reset didn't know yet what the profile was going to change | The reset always wins |
| The whole picture could lose its filter for about 0.2 seconds over dark programs | ScreenLUT looked for protected video again whenever the title of the window changed, for example with every file in an editor | One look for each program. Browsers and streaming apps are still checked as before |
| Clarity and grain could disappear on fast monitors | At 180 Hz, a few left out pictures counted as a slow PC | The quality only changes when it could be seen |

**Please switch HDR inside ScreenLUT** (**3. Screen**, **HDR**) while a filter is on. With the Windows settings or `Win+Alt+B`, ScreenLUT can't close the filter in time. Turn the filter off first in that case.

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
