Everything is on one page now, you can save whole setups as profiles, and 32 new filters are included.

## What is new

**One page with tabs**
- Filter, Monitors and Auto mode are tabs of one page, and **All in one** shows the three side by side
- Notes on every tab and every setting say what it changes

**Profiles**
- Save the filter, the settings of each monitor and auto mode under one name, for example for a film
- Choose a default profile that ScreenLUT starts with
- Change between profiles in the list, in the tray menu, or with `Ctrl+Alt+P`
- Give each monitor its own look, or filter only one of them

**32 new filters**
- Developer Subham's favourites: "Subham's Fav 1" to "Subham's Fav 32"
- Use them, change them, and save your version in a profile. The originals can't be exported

**Colour grading**
- Colour wheels for shadows, midtones, highlights and the whole picture
- Shade, strength and light of six single colours
- A live preview of before and after: on a sample, on your own picture, or on what a monitor shows right now

Your settings and filters from 0.1.0 stay. To update, choose **Exit** in the tray menu of ScreenLUT, then run the new installer.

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
