# Shared launcher backend

Aethergate is a Rust 2024 workspace. The standard [GPUI](../apps/gpui/) interface and the experimental [Qt Quick](../apps/qml/README.md) one are separate programs in [the same package](packaging.md). Both link [aethergate-core](../crates/aethergate-core/) directly, and [the player switches between them](#switching-interfaces) in Settings. The library has no windowing dependency, event loop, daemon, or frontend IPC protocol.

## Build boundaries

Run from the repository root with the [platform requirements](../README.md#requirements). The core needs Rust and a native build toolchain for its dependencies. Building it requires neither a display nor a UI SDK.

```sh
cargo build --locked -p aethergate-core
cargo test --locked -p aethergate-core
cargo tree --locked -p aethergate-core -e normal,build
cargo doc --locked -p aethergate-core --no-deps
cargo build --locked -p ffxiv-native-launcher
cargo run --locked -p ffxiv-native-launcher -- --offline
cargo build --locked -p aethergate-qml
cargo test --locked -p aethergate-qml
```

The default workspace members are the core and GPUI. Select `-p aethergate-qml` to build the Qt client alone. It requires the Qt 6 SDK. Explicit `--workspace` checks include Qt as well. The GPUI package keeps its `gui` feature and the `ffxiv-native-launcher` binary. The workspace command `cargo test --locked --no-default-features` skips the GUI binary and CLI cases. Use `-p aethergate-core` for the backend alone.

## Migration audit

Before extraction, the root library provided settings, command planning, and the companion protocol. The GUI feature also gated the updater, process observation, installation discovery, diagnostics, and public content clients. The Lodestone client even constructed GPUI textures. Those services now build in the core. The UI still owns keyboard input, file choosers, presentation, animations, focus, timers, and applying window actions. Each application owns its CLI parser. The existing Windows resource build script stays with GPUI.

At the pre-refactor revision `1e11bcb`, the default Linux test run passed 96 tests and skipped two opt-in live checks. The no-default-features run covered only 25 tests. Formatting, Clippy, both debug builds and seven release-tool tests passed. The standalone core suite now also exercises diagnostics, installation and setup, sessions, updater safety and public content without GPUI.

CI tests the core, each frontend and Windows in independent jobs. Release preparation updates the shared version before the package jobs build the same candidate. The Linux action builds each interface in its own container and stages both into AppImage, DEB and RPM layouts. The Windows action checks the GPUI executable. Publication depends on every check and package job. See [packages and releases](packaging.md).

Rust consumers should change their dependency to `aethergate-core.workspace = true`. Replace `ffxiv_native_launcher::core` imports with `aethergate_core` and use `aethergate_core::integrated` for the protocol. GPUI retains its executable, CLI flags, config directories, caches, desktop ID and release asset names.

## Core modules

All paths below are relative to [the library source](../crates/aethergate-core/src/). The crate root re-exports the public configuration and command types.

| Module | Responsibility and public API |
| --- | --- |
| `config` | `LauncherConfig`, `Characters`, `Edition`, `SteamClient`, `Theme`, `config_path`. Reads legacy TOML and protects malformed files. |
| `interface` | `Interface` is the saved choice between the two programs and finds the installed ones. `entry_point`, `run_qt` and `reopen` [switch between them](#switching-interfaces). |
| `command`, `launch` | `play_mode`, `build_command`, `CommandSpec`, `LaunchMode`, the per-window `Controller`, asynchronous Play preflight and process events. Includes platform-specific launch handling and the CLI's blocking `quick_launch`. |
| `install`, `setup` | Steam library and compatibility tool inspection, Wine and native launcher detection, file checks, first-run policy, recommendations, companion setup, reviewed saves. |
| `game_process`, `session` | Current-user process identity and observation, `Session` transitions and timing, `WindowPolicy` decisions. |
| `integrated`, `steam_sign_in` | Linux companion handshake, prompts, patch data, cancellation, `sign_out`, Steam lease and process-handle transfer. Windows builds expose protocol data types and use external launchers. |
| `update` | `Updater`, `State`, `UpdateEvent`, package detection, stable releases, `UpdateAction`, SHA-256 verification, AppImage staging, replacement, backup, rollback and desktop repair. |
| `report` | `LaunchReport::new` captures allowlisted metadata. Run `collect` on a worker and let the frontend copy the result. |
| `bulletin`, `lodestone`, `worlds` | Validated news and promotional links, patch notes, world status and last-known state. `lodestone::notes` turns patch notes into plain blocks. Run its `load` and `pictures` on a worker. `Reader` keeps which patches, sections and tables are open, and returns the pictures to load or release. `lodestone::character` handles public profile lookup, cache policy and incremental updates. |
| `artwork` | `Artwork::ALL` lists the built-in pictures in order. `details` has the title, link, focus, `Accent` and `Scrim` of each. `load_custom` decodes a size-limited custom image to RGBA8 and computes its accent. Each frontend draws the pictures, and blends the accent and the darkening while a slide changes. |
| private `files` | Platform-specific safe reads and cache roots. |
| private `http` | One HTTPS client for all public pages and pictures, on Linux and Windows. Interface tests use `stand_in` to answer in place of the network. |

## Operation and event ownership

Keep state on one owning thread. Await futures and drain each returned receiver in order. A receiver is a queue for one operation. Cloning it splits messages between consumers. In a Qt bridge, await on a Rust executor or use `recv_blocking` on a worker and queue notifications back to the owning QObject. Keep GUI handles out of the core. Neither application needs a Tokio runtime for these APIs.

The asynchronous operations use the `blocking` worker pool and `async-channel`. Low-level filesystem, HTTP, process, image, and companion functions are synchronous. Schedule them on a worker. In particular, `build_command` can probe Flatpak, `install::inspect` reads Steam files, and `game_process::observe` scans processes. Use a snapshot or request ID to ignore stale results when a route, page, or sign-in attempt changes. Dropping a receiver does not undo an installation or stop a running game.

### Startup and settings

1. Read `setup::startup()` and construct the updater on a worker before opening the window. This lets GPUI use the saved theme on the first frame. A missing file with no skip marker opens setup. After a skip, both `first_run` and `has_config` are false. Surface read or parse errors separately. Run `setup::remember_skip()` and `LauncherConfig::try_load_existing()` for explicit skip and reopen on workers too.
2. Keep the original snapshot and edit a draft. Use `LauncherConfig::trial` and `set_trial` for the selected edition, and `setup::Engine::selected` and `apply` for engine choices. Run `setup::PathField::validate` off-thread. For artwork it returns the decoded pixels and the accent. Use `set_in_draft` when browsing in setup so a newly selected Wine prefix triggers fresh boot detection. Ordinary settings use `set` and retain independent paths.
3. On Linux await `setup::Detection::scan_async`. Use `apply_recommendation`, `ready`, and `companion_request`. Rescan after changing installation paths. Present the source and destination for approval before running `setup::companion::Request::install` on a worker. Verification ends before sign-in. Windows uses `setup::detect_launcher`. For read-only file checks, await `install::check_installation` with an optional folder and reject results for an obsolete route.
4. Await `setup::save(original, draft)` for **both** reviewed setup and ordinary preference edits. Use `None` for an absent file, including after skip. Even an existing empty file requires `Some(config)`. The core compares the known settings under lock and preserves unrelated TOML, including unfamiliar character fields. On conflict or failure keep the committed snapshot and surface the error. Reopen setup to review the latest file.
5. Serialize edits in click order. [GPUI's settings adapter](../apps/gpui/src/settings.rs) builds each draft from the last successful save when the edit reaches the front of the queue. Apply artwork, character selection, navigation and cache removal only on success. Keep Play, setup reopen and window closure from racing outstanding writes. Refresh diagnostics on `route_changed` and notify the controller through `settings_saved`. A world pin alone keeps the launch error and fallback available.

The location remains `$XDG_CONFIG_HOME/ffxiv-native-launcher/config.toml` or `~/.config/ffxiv-native-launcher/config.toml` on Linux and `%APPDATA%\ffxiv-native-launcher\config.toml` on Windows. No schema rewrite is necessary. Ordinary `LauncherConfig::save` serializes the complete known configuration. It protects the file against torn writes and invalid TOML, but a stale ordinary save can replace newer preferences. Use a checked snapshot for multiple writers. Keep future frontend-only appearance or geometry outside this file and preserve the legacy GPUI keys. `interface_size` is the size of the whole interface in percent. Both interfaces apply it, from `LauncherConfig::SMALLEST_SIZE` (70) to `FULL_SIZE` (100).

One value that the core doesn't know makes the whole file unreadable. When you remove or rename a theme or picture, keep its name as a `serde` alias of what takes its place. The five themes removed after 1.0.1 load as `Dark`. The artwork `Shadowbringers` loads as `Crystarium` and `Endwalker` as `OldSharlayan`. Aethergate 1.0.1 and older can't read the names of the new pictures.

### Play and sessions

Use one [`launch::Controller`](../crates/aethergate-core/src/launch/controller.rs) per launcher. It owns the session, last diagnostic stage, Steam retry, external fallback, companion sender, and window policy. The frontend owns timers, prompt widgets, focus, attempt IDs, and displaying or applying the results. The lower-level `Session`, `launch::prepare` and `integrated::start` APIs remain available.

1. Guard Play against pending settings, wizard operations and launcher replacement. `begin(&config, Intent::Play)` claims Play immediately and returns an optional future. Await the accepted request exactly once, then pass the result to the same controller's `accept`. Stop on `Start::AlreadyRunning`, `Start::Unconfirmed` or `Start::StartingElsewhere`. The controller handles passive attachment, retry checks and route selection.
2. For `Start::External(launcher)`, call `launcher.start()`. Pass each event by reference to `apply_external` before displaying it. Ignore an event if that returns false. An exit can belong to an older handoff. The worker waits for the child even if the receiver drops. For a tool or installer, call `begin_tool()` before starting `External::setup` or `configure_companion`, then drain the same events. Use `route(&config)` for the active Steam selection and `launch::open_steam` to open the library without another Play.
3. On Linux, `Start::Integrated(events)` already has a running worker. Pass each successful update to `companion`. Ignore rejected prompts. Validate inputs with `Response::valid_account` and `valid_otp`, then use `respond` with the original prompt ID and zeroizing buffers. Offer `cancel()` while `can_cancel()` is true and show the text it returns. While `can_cancel_update()` is true it stops a game update, so ask for a deliberate click instead of taking Escape for it. Use `integrated::PatchProgress::new` for patch metrics and `Failure::message` for protocol errors. After draining, call `finish_sign_in(false)` for a terminal event or `finish_sign_in(true)` on a transport error. Ignore callbacks from superseded attempts. Offer `Intent::ExternalFallback` only when `can_fallback()` and Play is available. This leaves saved integrated sign-in intact.
4. Snapshot `controller.session()` and run `game_process::observe(snapshot.process())` on a worker at `snapshot.interval()`. Pass both values to `controller.observe`. It rejects stale scans and protects preflight and spawn. Clear transient sign-in widgets when a tracked process exits. Call `window_action(&config, can_close)` after state changes and apply any returned action on the UI thread. Defer closure during wizard work, settings writes and updates. Cancellation, failed Steam transfer and passive discovery never arm automatic close.
5. To forget the saved login, ask for confirmation, claim `begin_tool()` and run `integrated::sign_out(&config)` on a worker. Call `finish_tool()` when it returns, save `SignOut::ask_for_account` as the setting of that name and show `SignOut::message`. The setting is on if an older companion had to keep the account, and off after a real sign-out so that the next form can offer to keep a new login. An `Event::Account` with `can_save` lets the form offer to keep the login. Send the answer as `save` in the response. The core clears `can_save` while `ask_for_account` is set.
6. For diagnostics, pass `session()` and `last_stage()` to `LaunchReport::new` with the configuration and installation. Collect on a worker and copy on the UI thread.

The [integrated protocol](integrated-sign-in.md) belongs to the existing external XIVLauncher.Core companion. It owns authentication, keyring access, game downloads and patching, and its exclusive integrated-session lock. The Steam bridge exchanges a library ID and a process handle. Preserve `--steam-bridge` support in any executable installed as that bridge. The display-free `--launch` path always uses `launch::quick_launch` and waits for the external route.

Keep raw credentials, OTPs, upstream responses, command arguments and arbitrary error strings out of logs and clipboard reports. Existing diagnostics are status events, sanitized reports and application errors. There is no persistent credential store or general-purpose log file in the core.

### Launcher updates and content

- Construct `update::Updater::new(offline)`. Use `start_automatic_check(&config)` at startup and `start_check()` for an explicit request. Drain each accepted check, download or install receiver into `Updater::apply`. Read `state()` and `release()` after each event. `waiting()` is true while a newer version isn't installed, which both interfaces show as a dot on Settings. `Release::action` selects the available package action or manual instructions. `Progress::metrics` uses the same `DownloadProgress` measurements as patches. Format units in the view. `discard` stops a running download or drops a verified one. Confirm installation only in `State::Ready` with Play idle. A download whose connection breaks continues by itself where it stopped, and gives up after five attempts without new data. Successful AppImage replacement retains a backup.
- Offline mode pauses public network requests and launcher update checks. It still allows cached content and explicit Play. Use `bulletin::Feed::begin` and `finish` around a worker call to `bulletin::fetch`. Only fetch thumbnails for the returned story batch. Check `is_current` before displaying them. Use `WorldFeed::refresh_due`, `begin`, `finish` and `canonical_name` for refresh timing, last-known status and character searches. Tell `refresh_due` whether the player is in the game, with the launcher in the background. `Promotions::refresh` keeps what a refresh could not load again.
- Run `character::Service::run` on a worker and drain updates concurrently. `run_with_images` and `Promotions::map_art` can convert pixels on workers. GPUI performs its own BGRA swap.

### Switching interfaces

`interface` and the two `main.rs` files implement this. `config.interface` holds the choice and is only written when it is Qt, so files from older versions stay as they are.

1. Shortcuts, Steam and the command line start `ffxiv-native-launcher`. Before it opens a window it reads the choice, or the `--interface` option for one run.
2. For Qt it calls `run_qt`, which starts `aethergate-qml --supervised` from its own folder and waits. It has no window or GPUI state of its own in the meantime.
3. When the player picks the standard interface, the Qt program saves the choice and exits with `SWITCHED` (75). The waiting program then opens its own window.
4. When the player picks Qt in the standard interface, the choice is saved, the window closes and `reopen` starts over at `entry_point`. That is `AppRun` in an AppImage, which can supply libraries the system lacks.
5. If the Qt program cannot start or stops with an error, the standard interface opens with a notice. The choice stays saved. An exit after closing the window, or a signal such as at logout, ends both.

Settings offers the choice only if both programs are installed, and not during a launch or an update. Look both paths up before the first window opens, because a package update can replace the running files.

### Coordination between launchers

These rules hold between two windows, `--launch` and both interfaces.

| Shared resource | Protection |
| --- | --- |
| Starting the game | The controller and `quick_launch` hold a system lock on `play.lock` in the cache directory from before the game check until the game is found, the attempt fails or its waiting period ends. Another launcher reports that the game is starting and stays usable. The system releases the lock if a launcher crashes. If the cache directory cannot hold a lock, Play continues without it. |
| Settings | `.config.lock` serializes writers, and a checked save refuses a stale snapshot. Readers always see a complete file. A launcher with older settings must be reopened before it can save. |
| Caches | Each file is replaced atomically. |
| Companion and Steam components | Every install uses a new private directory. A companion update moves the XLM link to the new copy after its startup check, and keeps a folder installed by hand as `xlcore-previous`. A working bridge or hook is never overwritten. A second install at the same moment reports an error. |
| Integrated sign-in | The game start lock above, and the companion's own exclusive lock. |
| AppImage update | Both files are locked and compared with the verified originals before an atomic exchange. |

### Qt Quick adapter

The [CXX-Qt adapter](../apps/qml/src/bridge.rs) owns the Rust model on the Qt thread. It consumes launch and update events on workers and posts changes through the QObject thread handle. Setup, content and session operations use revisions or snapshots to reject late results. QML gets presentation state and one-shot effects. Account and OTP responses bypass published properties.

The updater, AppImage shortcut, launch report and Steam bridge have one identity for both programs. The bridge and the AppImage shortcut always lead to `ffxiv-native-launcher`.

## Frontend migration checklist

- [x] Extract backend services and fixtures, keep the GPUI binary and CLI, and validate the backend without GUI dependencies.
- [x] Keep a single workspace version and update release validation for every member. GPUI packages keep the existing executable and names.
- [x] Migrate GPUI to checked, ordered preference saves, worker startup, shared setup and installation checks, launch policy, update actions and public feed state.
- [x] Add an explicit QML package with inherited version, local Qt dependencies, session and update handling, and isolated Qt tests.
- [x] Install both interfaces from one package with one menu entry, and switch between them in Settings.
- [x] Check the package names against the updater, and that the launcher works without Qt.
- [ ] Before promoting QML from experimental, complete the [manual platform and real-service checks](../apps/qml/README.md#manual-verification-before-distribution).

Run the [local checks](../README.md#local-checks) plus `python3 .github/scripts/release.py check` and `python3 -B -m unittest discover -s .github/scripts`. The release script expects explicit member directories, inherited versions and one matching local lock entry per member. Keep the vendored [xattr override](../vendor/README.md) at the workspace root.
