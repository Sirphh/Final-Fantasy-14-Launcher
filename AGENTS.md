# Aethergate

Aethergate (`ffxiv-native-launcher`) is an unofficial FINAL FANTASY XIV launcher for Linux and Windows. The Rust 2024 workspace separates the backend from its two interfaces, GPUI and Qt Quick. See [README.md](README.md) for player setup and [the shared API guide](docs/shared-core.md) for event ownership and migration requirements.

## Project map

| Path | Responsibility |
| --- | --- |
| `crates/aethergate-core/src/lib.rs` | UI-independent API. `config.rs` stores preferences, `command.rs` plans commands, `launch.rs` supervises external launches and headless Play, and `interface.rs` switches between the two interfaces. |
| `crates/aethergate-core/src/` | Integrated sign-in and sign-out, Steam bridge, game observation, sessions, installation checks, setup, launcher updates, diagnostics, custom image decoding, and public Lodestone clients. |
| `apps/gpui/src/main.rs`, `apps/gpui/src/cli.rs` | CLI parsing, GPUI bootstrap, transient view state, file chooser and event consumption. |
| `apps/gpui/src/ui.rs`, `apps/gpui/src/ui/` | GPUI rendering, responsive layouts, controls and keyboard navigation. |
| `apps/qml/` | Experimental Qt Quick frontend with a CXX-Qt bridge. It is outside the default members and needs the Qt 6 SDK. See its [README](apps/qml/README.md). Keep UI dependencies out of the core and independent of GPUI. |
| `crates/aethergate-core/tests/`, `apps/gpui/tests/` | Backend integration tests and fixtures, and display-free binary CLI checks. |
| `assets/`, `docs/`, `packaging/` | Shared artwork, documentation, desktop and package metadata, release asset list, Windows resources and Linux companion patches. |

## Launch and settings behavior

- Keep saved credentials, keyring access and game installation state with the selected external launcher. Signing out and **Stay signed in** ask the companion to change them. On Linux, use the [existing companion protocol](docs/integrated-sign-in.md) for integrated prompts, MFA, patch progress and error events. Keep secrets out of logs, arguments, reports and settings.
- Native Windows launches Steam, the selected Square Enix executable or XIVLauncher directly. The Wine, Flatpak and XLM behavior below applies to Linux.
- **Steam edition** starts the linked Steam library entry (`39210` full game, `312060` free trial). The default runner prefers Steam on `PATH` and falls back to a confirmed `com.valvesoftware.Steam` Flatpak installation. XIVLauncher.Core mode for Steam uses the same library entry. XLCore [XLM] is set in Steam's compatibility settings.
- **Windows edition, official engine** uses Wine for the selected `ffxivsetup*.exe` installer or the installed `ffxivboot.exe` / `ffxivboot64.exe`. Play can discover the boot executable in standard install directories. Installer and Play share the prefix selection order (explicit setting, `WINEPREFIX`, then `~/.wine`) and set the working directory to the executable's parent.
- **Windows edition, XIVLauncher.Core** looks for `xivlauncher-core`, then `xivlauncher`, then the installed `dev.goats.xivlauncher` Flatpak.
- Keep executable paths and arguments separate in `CommandSpec`. Custom `steam_command` and `wine_command` settings each identify one executable. Run blocking launch planning, child-process waits, and headline fetches off the GPUI thread.
- Config lives at `$XDG_CONFIG_HOME/ffxiv-native-launcher/config.toml` or `~/.config/ffxiv-native-launcher/config.toml` on Linux and `%APPDATA%\ffxiv-native-launcher\config.toml` on Windows. Preserve deserialization of older TOML files. Use `LauncherConfig::try_load` to surface read and parse errors. Saves atomically replace valid settings and protect malformed files from overwrite.
- `--offline` opens the UI with public content requests and launcher update checks disabled. Feed failure leaves Play available. `--launch` uses the saved route without opening a window or fetching news, waits for the launcher process, and reports handoff failures.

## Packages and releases

- GPUI is the standard interface and Qt is experimental. They share one version, one GitHub release and one package per format. Players switch between them in Settings. See [docs/packaging.md](docs/packaging.md).
- `ffxiv-native-launcher` is the entry point for shortcuts, Steam and the command line. It starts `aethergate-qml` from the same folder and must keep working when Qt is missing or fails.
- Keep [packaging/release-assets.toml](packaging/release-assets.toml) and the updater's asset names in step. Never rename a published file, because installed launchers look for the exact name.
- Keep Qt out of the core and GPUI builds, and only recommend it in the DEB and RPM. Keep QML working on Qt 6.4.

## Build and verify

```sh
python3 .github/scripts/release.py check
python3 -B -m unittest discover -s .github/scripts
cargo build --locked -p aethergate-core
cargo build --locked -p ffxiv-native-launcher
cargo fmt --all --check
cargo clippy --locked --all-targets -- -D warnings
cargo test --locked
cargo test --locked --no-default-features
cargo test --locked -p ffxiv-native-launcher --features ui-tests
bash .github/scripts/check.sh qml   # needs the Qt 6 SDK
```

- The default `gui` feature builds the GPUI-dependent binary. `--no-default-features` checks the core library and backend integration tests. See [vendor/README.md](vendor/README.md) for the local `xattr` workaround when updating GPUI or its dependencies.
- For route or settings regressions, use the existing `isolated` helper in `crates/aethergate-core/tests/core_backend.rs`. It runs each scenario in a child process with a temporary home, config directory, and `PATH` containing stub executables. The standard test suite runs without a display, game installation, or account.
- For regressions in the standard interface, add a test to `apps/gpui/src/ui_test.rs`. With the `ui-tests` feature it draws the real window on GPUI's test platform, without a display. The Qt counterpart is `apps/qml/src/ui_test.rs`. Both use the stand-in companion `crates/aethergate-core/tests/companion.sh`.
- For UI smoke tests on Wayland or X11, use `cargo run --locked -- --offline`. Use a temporary `XDG_CONFIG_HOME` when exercising settings. Test Browse with a working desktop portal. The optional `cargo test --locked live_fetch -- --ignored` contacts the public news service.
