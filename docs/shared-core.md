# Shared launcher backend

Aethergate is a Rust 2024 workspace. The only shipping application is [GPUI](../apps/gpui/). [Qt Quick](../apps/qml/) is reserved for a later implementation. Both frontends should link [aethergate-core](../crates/aethergate-core/) directly. The library has no windowing dependency, event loop, daemon, or frontend IPC protocol.

## Build boundaries

Run from the repository root with the [platform requirements](../README.md#requirements). The core needs Rust and a native build toolchain for its dependencies. Building it requires neither a display nor a UI SDK.

```sh
cargo build --locked -p aethergate-core
cargo test --locked -p aethergate-core
cargo tree --locked -p aethergate-core -e normal,build
cargo doc --locked -p aethergate-core --no-deps
cargo build --locked -p ffxiv-native-launcher
cargo run --locked -p ffxiv-native-launcher -- --offline
```

The default workspace builds and tests both members. The GPUI package keeps its `gui` feature and the `ffxiv-native-launcher` binary. The workspace command `cargo test --locked --no-default-features` skips the GUI binary and CLI cases. Use `-p aethergate-core` for the backend alone.

## Migration audit

Before extraction, the root library provided settings, command planning, and the companion protocol. The GUI feature also gated the updater, process observation, installation discovery, diagnostics, and public content clients. The Lodestone client even constructed GPUI textures. Those services now build in the core. The UI still owns keyboard input, file choosers, presentation, animations, focus, timers, and applying window actions. The CLI parser and Windows resource build script stay with GPUI.

At the pre-refactor revision `1e11bcb`, the default Linux test run passed 96 tests and skipped two opt-in live checks. The no-default-features run covered only 25 tests. Formatting, Clippy, both debug builds and seven release-tool tests passed. The standalone core suite now also exercises diagnostics, installation and setup, sessions, updater safety and public content without GPUI.

CI tests Linux and Windows. Release preparation updates the shared version before the platform jobs build the same candidate. The Linux action stages the binary into AppImage, DEB and RPM layouts. The Windows action checks the executable resource and runs offline startup checks. Both actions use the root lockfile and target directory. Publication still depends on the check and both packaging jobs.

Rust consumers should change their dependency to `aethergate-core.workspace = true`. Replace `ffxiv_native_launcher::core` imports with `aethergate_core` and use `aethergate_core::integrated` for the protocol. The executable, CLI flags, config directories, caches, desktop ID, and release asset names are unchanged.

## Core modules

All paths below are relative to [the library source](../crates/aethergate-core/src/). The crate root re-exports the public configuration and command types.

| Module | Responsibility and public API |
| --- | --- |
| `config` | `LauncherConfig`, `Characters`, `Edition`, `SteamClient`, `Theme`, `ExpansionArtwork`, `config_path`. Reads legacy TOML and protects malformed files. |
| `command`, `launch` | `play_mode`, `build_command`, `CommandSpec`, `LaunchMode`, asynchronous Play preflight and process events. Includes platform-specific launch handling and the CLI's blocking `quick_launch`. |
| `install`, `setup` | Steam library and compatibility tool inspection, Wine and native launcher detection, file checks, first-run policy, recommendations, companion setup, reviewed saves. |
| `game_process`, `session` | Current-user process identity and observation, `Session` transitions and timing, `WindowPolicy` decisions. |
| `integrated`, `steam_sign_in` | Linux companion handshake, prompts, patch data, cancellation, Steam lease and process-handle transfer. Windows builds expose protocol data types and use external launchers. |
| `update` | `Updater`, `State`, `UpdateEvent`, package detection, stable releases, SHA-256 verification, AppImage staging, replacement, backup, rollback and desktop repair. |
| `report` | `LaunchReport::new` captures allowlisted metadata. Run `collect` on a worker and let the frontend copy the result. |
| `bulletin`, `lodestone`, `worlds` | Validated news and promotional links, patch notes, world status and last-known state. `lodestone::character` handles public profile lookup, cache policy and incremental updates. |
| `artwork`, private `files` | Size-limited custom image decoding, platform-specific safe reads and cache roots. The public pixel format is RGBA8. |

## Operation and event ownership

Keep state on one owning thread. Await futures and drain each returned receiver in order. A receiver is a queue for one operation. Cloning it splits messages between consumers. In a Qt bridge, await on a Rust executor or use `recv_blocking` on a worker and queue notifications back to the owning QObject. Keep GUI handles out of the core. Neither application needs a Tokio runtime for these APIs.

The asynchronous operations use the `blocking` worker pool and `async-channel`. Low-level filesystem, HTTP, process, image, and companion functions are synchronous. Schedule them on a worker. In particular, `build_command` can probe Flatpak, `install::inspect` reads Steam files, and `game_process::observe` scans processes. Use a snapshot or request ID to ignore stale results when a route, page, or sign-in attempt changes. Dropping a receiver does not undo an installation or stop a running game.

### Startup and settings

1. Call `setup::startup()`. A missing file and no skip marker gives `first_run = true`. Surface read or parse errors separately. Use `setup::remember_skip()` for an explicit first-run skip. Reopen setup with a fresh `LauncherConfig::try_load_existing()`.
2. Keep the original snapshot and edit a draft. On Linux await `setup::Detection::scan_async`, then use `apply_recommendation`, `ready`, and `companion_target`. Rescan after changing the route. On Windows await `setup::detect_launcher`. Present source and destination for approval before running a Linux `setup::companion::Request::install` on a worker. Verification stops before sign-in.
3. Await `setup::save(original, draft)` to commit reviewed changes. It checks the snapshot under the file lock and preserves unrelated fields and comments. Refresh launch diagnostics if `route_changed` is true. Keep the previous in-memory configuration on error.

The location remains `$XDG_CONFIG_HOME/ffxiv-native-launcher/config.toml` or `~/.config/ffxiv-native-launcher/config.toml` on Linux and `%APPDATA%\ffxiv-native-launcher\config.toml` on Windows. No schema rewrite is necessary. Ordinary `LauncherConfig::save` serializes the complete known configuration. It protects the file against torn writes and invalid TOML, but a stale ordinary save can replace newer preferences. Use a checked snapshot for multiple writers. Keep future frontend-only appearance or geometry outside this file and preserve the legacy GPUI keys.

### Play and sessions

1. Check `Session::blocks_play` and avoid overlapping another launch, wizard install, or launcher replacement. Capture whether this is a Steam retry, transition to `StartingLauncher`, and await `launch::prepare(config)`. Pass the returned observation to `Session::preflight` with that retry flag. Stop if it returns false. A discovered game is a passive attachment.
2. For `Play::External`, retain the Steam attempt for retry and call `launcher.start()`. Handle `LaunchEvent::Failed` or `Started` followed by `Exited`. Save the handoff session on start. Pass the matching handoff and failure flag to `Session::launcher_exited` and ignore a stale exit. A successful launcher exit alone cannot confirm game start. `launch::External::setup` and `configure_companion` launch tools without a Play handoff. `launch::open_steam` opens the library without resending Play.
3. For `Play::Integrated` on Linux, call `integrated::start(config)`. Retain the response sender for the entire session. Feed received events to `Session::companion`. Use the matching prompt ID, `Response::valid_account`, `Response::valid_otp`, and zeroizing buffers. Send `Response::Cancel` only before work begins or during a prompt. Use `PatchProgress::new` for normalized measurements and optional ETA. A protocol failure uses `Failure::message`. A local error or unexpected disconnect calls for `Session::disconnected`. An explicit external retry clears `integrated_login` on a copy only.
4. Poll at `Session::interval` using `game_process::observe(session.process())`. Ignore stale scans and let preflight finish before applying observations. Use `Session::observe` to detect a confirmed external start. Arm `WindowPolicy::game_started` only for that transition or a confirmed companion start without a cancellation request or failed Steam handoff. Apply the returned `WindowAction` on the UI thread. Defer automatic closure while setup or an update needs the window.

The [integrated protocol](integrated-sign-in.md) belongs to the existing external XIVLauncher.Core companion. It owns authentication, keyring access, game downloads and patching, and its exclusive integrated-session lock. The Steam bridge exchanges a library ID and a process handle. Preserve `--steam-bridge` support in any executable installed as that bridge. The display-free `--launch` path always uses `launch::quick_launch` and waits for the external route.

Keep raw credentials, OTPs, upstream responses, command arguments and arbitrary error strings out of logs and clipboard reports. Existing diagnostics are status events, sanitized reports and application errors. There is no persistent credential store or general-purpose log file in the core.

### Launcher updates and content

- GPUI constructs `update::Updater::for_gpui(offline)`. Respect `automatic_update_checks` for startup checks. Drain the receiver from each accepted `start_check`, `start_download`, or `start_install` operation into `Updater::apply`. Read `state()` and `release()` after each event. Download samples may be coalesced. Confirm installation only in `State::Ready` with Play idle, or call `discard`. A successful AppImage replacement retains a backup. DEB, RPM and Windows installations use manual package actions.
- Offline mode pauses public network requests and launcher update checks. It still allows cached content and explicit Play. Use `WorldFeed::begin` and `finish` for last-known data. Run `character::Service::run` on a worker and drain its updates concurrently. `run_with_images` and `Promotions::map_art` can convert pixels on workers. GPUI performs its own BGRA swap.

## Frontend migration checklist

- [x] Extract backend services and fixtures, keep the GPUI binary and CLI, and validate the backend without GUI dependencies.
- [x] Keep a single workspace version and update release validation for every member. Packaging continues to target the existing executable.
- [ ] For follow-up GPUI work, consider moving ordinary synchronous preference saves and startup reads to ordered workers. Preserve success-dependent character navigation, last-write ordering, and error feedback. The current UI owns transient busy flags, prompt widgets, retry snapshots, timers, and revision checks.
- [ ] Add a buildable QML package when ready. Use explicit workspace membership and inherited versions. Keep Qt dependencies local. Route the same session and update events to Qt, and test real keyring, Steam, Wine, and companion flows.
- [ ] Before QML distribution, introduce a distinct package and desktop identity, binary path, update asset selection and shortcut repair. Extend the shared updater and test cross-frontend rejection. The current `for_gpui` constructor targets the existing GPUI release only. Review checked shared saves and concurrent Play again before supporting simultaneous clients.

Run the [local checks](../README.md#local-checks) plus `python3 .github/scripts/release.py check` and `python3 -B -m unittest discover -s .github/scripts`. The release script expects explicit member directories, inherited versions and one matching local lock entry per member. Keep the vendored [xattr override](../vendor/README.md) at the workspace root.
