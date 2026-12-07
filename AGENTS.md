# Aethergate

Aethergate (`ffxiv-native-launcher`) is an unofficial native Linux desktop front end for FINAL FANTASY XIV, built with Rust (2024 edition) and GPUI. It hands off login, MFA, patching, and game startup to the selected external launcher. Keep credentials and game installation state with that launcher. See [README.md](README.md) for player setup, Linux build dependencies, and packaging.

## Project map

| Path | Responsibility |
| --- | --- |
| `src/lib.rs`, `src/core.rs` | GPUI-independent library. `LauncherConfig` stores preferences, `build_command` resolves a route into a `CommandSpec`, and `CommandSpec::spawn` starts it. |
| `src/main.rs`, `src/cli.rs` | CLI parsing, GPUI bootstrap, launcher state, file chooser, and background jobs. GUI Play and headless `--launch` share `play_mode` and the core launch planner. |
| `src/ui.rs` | GPUI rendering and controls for Home and Config, including compact layouts and keyboard navigation. |
| `src/bulletin.rs` | Public English (NA) Lodestone headlines. Uses system `curl` with a timeout and response-size cap. Opens only validated Lodestone article links. |
| `tests/core_backend.rs`, `tests/cli.rs` | Route and config integration tests, plus display-free binary CLI checks. CLI and news unit tests live in their respective modules. |
| `assets/`, `docs/`, `packaging/` | Original SVG artwork and embedded PNGs, README screenshots, and the Linux desktop entry. The installed icon uses `assets/crystal.svg`. |

## Launch and settings behavior

- **Steam edition** starts the linked Steam library entry (`39210` full game, `312060` free trial). The default runner prefers Steam on `PATH` and falls back to a confirmed `com.valvesoftware.Steam` Flatpak installation. XIVLauncher.Core mode for Steam uses the same library entry. XLCore [XLM] is set in Steam's compatibility settings.
- **Windows edition, official engine** uses Wine for the selected `ffxivsetup*.exe` installer or the installed `ffxivboot.exe` / `ffxivboot64.exe`. Play can discover the boot executable in standard install directories. Installer and Play share the prefix selection order (explicit setting, `WINEPREFIX`, then `~/.wine`) and set the working directory to the executable's parent.
- **Windows edition, XIVLauncher.Core** looks for `xivlauncher-core`, then `xivlauncher`, then the installed `dev.goats.xivlauncher` Flatpak.
- Keep executable paths and arguments separate in `CommandSpec`. Custom `steam_command` and `wine_command` settings each identify one executable. Run blocking launch planning, child-process waits, and headline fetches off the GPUI thread.
- Config lives at `$XDG_CONFIG_HOME/ffxiv-native-launcher/config.toml` or `~/.config/ffxiv-native-launcher/config.toml`. Preserve deserialization of older TOML files. Use `LauncherConfig::try_load` to surface read and parse errors. Saves atomically replace valid settings and protect malformed files from overwrite.
- `--offline` opens the UI with news disabled. Feed failure leaves Play available. `--launch` uses the saved route without opening a window or fetching news, waits for the launcher process, and reports handoff failures.

## Build and verify

```sh
cargo fmt --all --check
cargo clippy --locked --all-targets -- -D warnings
cargo test --locked
cargo test --locked --no-default-features
```

- The default `gui` feature builds the GPUI-dependent binary. `--no-default-features` checks the core library and backend integration tests. See [vendor/README.md](vendor/README.md) for the local `xattr` workaround when updating GPUI or its dependencies.
- For route or settings regressions, use the existing `isolated` helper in `tests/core_backend.rs`. It runs each scenario in a child process with a temporary home, config directory, and `PATH` containing stub executables. The standard test suite runs without a display, game installation, or account.
- For UI smoke tests on Wayland or X11, use `cargo run --locked -- --offline`. Use a temporary `XDG_CONFIG_HOME` when exercising settings. Test Browse with a working desktop portal. The optional `cargo test --locked live_fetch -- --ignored` contacts the public news service.
