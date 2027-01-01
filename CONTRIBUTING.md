# Contributing

Bug reports, ideas and pull requests are welcome.

## A bug report

Open **Check this PC** in the app, click **Copy report** and paste it into the issue. It contains the version of Windows, the graphics card, the monitor models and how fast the filter runs. No names or files.

## A change to the code

```
git config core.hooksPath .githooks
cargo fmt
cargo clippy --all-targets -- -D warnings
cargo test
cargo run -- --demo --page filters
```

- `--demo` opens the window with made-up values and touches nothing.
- The hooks need Python. They stop a commit that contains look-up tables, photo presets or paths of your own PC.
- Commit messages follow [Conventional Commits](https://www.conventionalcommits.org): `fix(display): keep the old value when a write fails`.
- Small modules with one job each, and short comments in simple English.

## Rules that stay

- No administrator rights, no drivers, and nothing loaded into other programs.
- Never write to a monitor without a saved copy of the old value.
- Never try to get around protected video.
- No code from GPL projects, because this project is under the MIT License.
