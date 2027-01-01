# Security

## Reporting a problem

[Open an issue](https://github.com/Subham-Maity/screenlut/issues). If the problem could harm users, leave out the details and only ask for a private contact.

## What the app does and doesn't do

- **No administrator rights.** It installs and runs for the current user only.
- **No drivers, and nothing is loaded into other programs.**
- **No telemetry.** The app only goes online when you click **Check now** under **App and updates**. It then asks GitHub for the number of the newest version. Nothing is downloaded by itself.
- **The picture of your screen never leaves the graphics card.** It is filtered and shown, and not saved or sent. To notice protected video, the app reads back a tiny 16 x 9 version of it.
- **Settings stay on your PC**, in `%APPDATA%\ScreenLUT`.
- **Imported presets are only numbers.** They are checked, limited in size, and can't run anything.

## Downloads

The files of a release are built from this repository by GitHub Actions. `SHA256SUMS.txt` has the checksums. The files are not signed with a paid certificate, so Windows may warn at the first start.
