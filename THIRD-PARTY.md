# Third-party work

ScreenLUT is under the [MIT License](LICENSE). It uses the work of others:

## Method for HDR and SDR brightness

The way ScreenLUT switches HDR and sets the SDR brightness follows
[gtrak/game_mode_switcher](https://github.com/gtrak/game_mode_switcher), which is under the MIT License.
The code here is written new for this project. Thank you.

> Permission is hereby granted, free of charge, to any person obtaining a copy of this software and
> associated documentation files (the "Software"), to deal in the Software without restriction,
> including without limitation the rights to use, copy, modify, merge, publish, distribute,
> sublicense, and/or sell copies of the Software, and to permit persons to whom the Software is
> furnished to do so, subject to the following conditions:
>
> The above copyright notice and this permission notice shall be included in all copies or
> substantial portions of the Software.
>
> THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF ANY KIND, EXPRESS OR IMPLIED, INCLUDING BUT
> NOT LIMITED TO THE WARRANTIES OF MERCHANTABILITY, FITNESS FOR A PARTICULAR PURPOSE AND
> NONINFRINGEMENT. IN NO EVENT SHALL THE AUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY CLAIM,
> DAMAGES OR OTHER LIABILITY, WHETHER IN AN ACTION OF CONTRACT, TORT OR OTHERWISE, ARISING FROM, OUT
> OF OR IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER DEALINGS IN THE SOFTWARE.

## Settings of Acer monitors

Acer keeps settings such as Over Drive and low blue light behind numbers of its own. What those
numbers mean was learned from [acer-display-center](https://github.com/sidhantjohnaind/acer-display-center),
which is under the MIT License. None of its code is used here. Thank you.

## Rust packages

The window is made with [egui](https://github.com/emilk/egui), the tray icon with
[tray-icon](https://github.com/tauri-apps/tray-icon), and Windows is called through
[windows-rs](https://github.com/microsoft/windows-rs). `cargo tree` lists every package, and
[deny.toml](deny.toml) lists the licences that are allowed. The CI stops when a package has another one.

## Filters

The starter filters in [filters/starter](filters/starter) are made for this project and are under the
MIT License too. A release can also contain a `filters.slpack` file with filters of the author. That
file is not in this repository and is not under the MIT License.
