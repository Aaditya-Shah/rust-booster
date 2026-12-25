# Contributing to Rust Booster

Thanks for helping! Bug reports, ideas and pull requests are all welcome.

## Reporting a bug

Open an issue with the **Bug report** template. Include your OS and version, the Rust Booster version (on the About page), and what you expected to happen. The Activity page has an **Export** button that helps a lot.

## Making a change

1. Fork the repo and create a branch.
2. `cargo run -- --demo` starts the app with made-up data, which is handy for UI work.
3. Run `cargo fmt` and `cargo clippy` before you commit.
4. Open a pull request describing what changed and how you tested it, on which OS.

## Guidelines

- Every change the app makes to a system must be logged and undoable.
- Anything that needs admin or root must ask in the app first.
- Never close or touch system processes.
- Keep OS-specific code in `src/platform/` and degrade gracefully where a feature doesn't exist.
- Screenshots in issues and pull requests should use `--demo` so no real device details are shown.

## Project layout

| Path | What's there |
|---|---|
| `src/app.rs` | App shell, navigation, background jobs, dialogs |
| `src/pages/` | One file per group of pages |
| `src/boost.rs` | The boost engine |
| `src/tweaks.rs` | Tweaks and their undo data |
| `src/platform/` | Windows, Linux and macOS backends |
| `src/monitor.rs` | Background system sampler |
| `docs/` | The website (GitHub Pages) |
