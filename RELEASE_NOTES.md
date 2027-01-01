The first release. ScreenLUT puts a cinema look over your whole screen while you watch a film, and controls your monitor and HDR from the same window.

## What is in it

**Filters**
- Eight starter filters, changed with one click, on all screens at once
- Strength and 16 more sliders: brightness, contrast, gamma, highlights, shadows, white and black level, saturation, warmth, tint, red, green, blue, clarity, dark corners and film grain
- Your own presets, with export and import, and import of `.cube` LUTs
- A live comparison of before and after
- A lighter "basic look" for PCs that can't run the full filter

**Monitors**
- Brightness, contrast, gamma, sharpness, backlight, colour presets, red, green, blue, saturation and hue
- Black level of each colour, strength and shade of six colours, and volume
- On Acer monitors also black boost, low blue light, Over Drive, colour temperature, picture modes and the refresh rate display
- HDR switch and SDR brightness
- The app shows only what your monitor supports

**Everyday use**
- Auto mode: one look and one set of monitor values for SDR, another one for HDR
- Tray icon, global hotkeys, start with Windows, dark and light theme
- A list of programs that pause the filter
- Optional: HDR off when the PC shuts down

**Safety**
- `Ctrl+Alt+Shift+Backspace` removes the filter and puts your monitor settings back, even if the filter hangs
- A filter that stops responding is removed by itself
- Old monitor values are saved before the first change, and offered again after a crash
- No admin rights, no drivers, no injection, no telemetry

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
- Monitor settings need DDC/CI. Many TVs, docks and adapters don't pass it on.
- Tested on one Windows 11 PC with an NVIDIA card, an Acer and a BenQ monitor. Not tested yet: AMD and Intel graphics, laptops with two graphics cards, and Windows 10. Please [report](https://github.com/Subham-Maity/screenlut/issues) what you see.
