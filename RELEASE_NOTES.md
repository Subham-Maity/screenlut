This version fixes the flickering filter and the screens after sleep, and puts the window in a clear order. Updates now work inside the app.

## What was fixed

| Problem | Cause | Now |
|---|---|---|
| The filter went away for a moment and came back | Black bars and dark scenes looked like protected video, so ScreenLUT hid the filter for a moment to check | Black bars are recognised. The filter stays on over video players, and the check in browsers is rare |
| The filter started again when you picked a profile or plugged in a device | Every change restarted it | A running filter only changes its colours |
| A screen could stay black after the display was turned off or after sleep | The exact cause is not proven. ScreenLUT put the filter on and asked the monitors many questions in the moment they woke up | It leaves the screens alone while they are off and until a few seconds after they wake up |
| "Your monitor settings were not put back last time" at every start | One HDR value can't be written while HDR is off | It is only offered when it can be put back |
| Slow laptops without a graphics card | One quality for all PCs | New **Light** quality, chosen by itself |
| **Basic** tinted screens that should have no filter | It always covers all screens | It stays off when no screen should have a filter |

## What is new

**A clear order**
- Screen cards at the top: all screens, or only one. You always see which one you change
- Four steps below: **1. Filter**, **2. Fine-tune**, **3. Screen**, **4. HDR**, and **All in one** for the most used settings

**Profiles**
- **Monitor default** is always there: no filter, and every monitor with its own settings
- **Use a profile here** puts a profile on one screen only
- **Reset everything** is always at the top, **Reset this screen** is next to the chosen screen, and **Bring it back** undoes a reset

**Updates in the app**
- **Settings**, **Check now**, then **Install and restart**
- A daily check is possible. It is off until you turn it on

## How to update

From 0.2.0 or 0.1.0, one last time by hand: choose **Exit** in the tray menu of ScreenLUT, then run the new installer. Your settings, profiles and filters stay. Later versions can be installed inside the app.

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
