# Aethergate multi-frontend migration handoff

**The shared backend, the GPUI migration and the Qt Quick frontend are implemented.** Both interfaces come in one package, and players switch between them in Settings. The work was done in six stacked phases and then merged with [the new GPUI look](home-design.md), which the Qt interface has followed since. Everything is on `main`. It was first released on 2026-12-31, as the test version `0.6.0-beta.1` and then as `1.0.0`.

| Phase | Branch and last commit | Result |
| --- | --- | --- |
| Baseline | `main` at `1e11bcb` | One GPUI application with a partial library. |
| 1. Shared core | `refactor/shared-core` at `8f32a1d` | UI-independent `aethergate-core`. |
| 2. GPUI | `refactor/gpui` at `82736d7` | GPUI uses the shared services. |
| 3. Qt Quick | `feat/qml` at `543d24e` | `aethergate-qml` covers the GPUI pages and builds without GPUI. It is untested with real accounts and games, and on Windows. |
| 4. Packaging | `ci/multi-frontend` at `f755b7c` | Independent CI jobs, one verified release, and separate AppImage, DEB and RPM packages. Phase 6 combined the packages. |
| 5. Integration review | `test/multi-frontend` at `9e586b9` | Fixes and regression tests from a [review of the earlier phases](#integration-review). |
| 6. One package | `test/multi-frontend` at `61e65dc` | Both interfaces in [one package](packaging.md), a choice between them in Settings, sign-out and saved logins. See the [new APIs](#interface-switch-and-saved-login) and [results](#one-package-and-sign-out). |
| 7. New look | `new-ui` at `7ae7c82`, merged into `main` | A new Home, one header for all pages, slimmer News and Settings, and an interface size setting, all in GPUI. See the [merge and its results](#merge-with-the-new-look). |
| 8. New look in Qt | `feat/qml-new-look` at `3eb6d88`, merged into `main` | `aethergate-qml` has the same look, title bar and interface size. See the [results](#the-new-look-in-qt). |

**Start here.** Work from `main`, which contains every phase. Run the [standard checks](#build-and-verification) for the core and GPUI, then the [Qt checks](#qt-quick-build). The next step is to finish the checks on real systems with the [checklist](packaging.md#checks-on-real-systems). The architecture and API sections describe the current code. Results, commits and file lists are records of the phase they name. The ordered list is under [remaining work](#remaining-work).

- [Architecture and compatibility](#what-changed) explains where code belongs and what existing installations expect. [Qt Quick architecture](#qt-quick-architecture) covers the new client.
- [Shared backend API](#shared-backend-api) covers worker ownership, saves, Play, sign-in, content, updates, and the [interface switch and saved login](#interface-switch-and-saved-login).
- [Build and verification](#build-and-verification) has the commands, [test results](#recorded-results) and desktop checks for [GPUI](#gpui-integration-verification) and [Qt Quick](#qt-quick-verification).
- [Known limitations](#known-limitations) and [remaining work](#remaining-work) list what is unverified or unfinished.
- [Commit history](#commit-history) and the [file inventory](#release-and-file-inventory) cover phases 1 to 3.

## What changed

The old root library exposed settings, command planning and the companion protocol. Many services, including process tracking, update installation and public content, required the GUI feature. The [Rust 2024 workspace](../Cargo.toml) now has three explicit members. All inherit the version, edition and license, and share the lockfile, target directory and [vendored xattr override](../vendor/README.md). Only the core and GPUI are default members, so a plain `cargo build` or `cargo test` needs no Qt and leaves QML out.

| Owner | Responsibilities |
| --- | --- |
| [`aethergate-core`](../crates/aethergate-core/src/lib.rs) | Preferences and validation, installation discovery, setup policy, command plans, child supervision, integrated sign-in transport, Steam handoff, session and window policy, progress, diagnostics, public content and launcher updates. |
| [GPUI application](../apps/gpui/src/main.rs) | CLI and window bootstrap, view state, timers, worker dispatch, request IDs, event consumption, user confirmation, clipboard and applying window actions. [Settings](../apps/gpui/src/settings.rs) orders edits and their UI effects. |
| [GPUI views](../apps/gpui/src/ui.rs) | Existing layouts, responsive sizing, themes, animations, artwork rendering, keyboard navigation, focus, prompts, file chooser and display of status, errors and progress. |
| [Qt Quick application](../apps/qml/README.md) | CLI, CXX-Qt bridge, Qt event loop, worker dispatch, view projection, image handles, clipboard and applying window actions. QML files hold layout, focus, prompts and formatting. |
| [External launchers and Linux companion](integrated-sign-in.md) | Saved credentials, keyring, authentication, game installation, patching and game startup. The XLM hook and Steam bridge coordinate the linked Steam entry. |

The core is an in-process library. There is no daemon or IPC between frontends. The existing companion and Steam bridge remain separate processes. The GPUI package and binary are still `ffxiv-native-launcher` with default feature `gui` and desktop ID `aethergate`. That program is also the entry point that opens the Qt one. Its CLI parser and Windows resource build script stay in the app. Shared artwork, packaging templates, companion patches and vendored sources stayed in place.

### Qt Quick architecture

One `Backend` QObject owns a Rust `Model`, which holds the shared controller, updater and committed settings. QML reads published state and sends commands. Launch, settings and update rules stay in Rust.

| Module in `apps/qml/src` | Role |
| --- | --- |
| [`main.rs`](../apps/qml/src/main.rs) | CLI, `Model`, command routing, session log and window effects. |
| [`bridge.rs`](../apps/qml/src/bridge.rs) | CXX-Qt `Backend` QObject, the `Sender` used by workers, and publishing. |
| [`host.cpp`](../apps/qml/src/host.cpp), `host.h` | Qt application, unrounded display scaling, Basic control style, asynchronous image provider, clipboard and the one-second tick. On Qt 6.4 it also [arranges layouts once more](../apps/qml/README.md#working-with-qt-64) before each frame. |
| [`paint.cpp`](../apps/qml/src/paint.cpp), `paint.h` | The `Picture` item, which crops a picture to its focus and rounds its corners. |
| [`align.cpp`](../apps/qml/src/align.cpp), `align.h` | Moves outlines, icons and letters onto whole pixels of the screen before each frame. |
| [`chooser.cpp`](../apps/qml/src/chooser.cpp), `chooser.h` | Asks the desktop portal for a file or folder. Without a portal, [`FilePicker.qml`](../apps/qml/ui/FilePicker.qml) opens the chooser that Qt draws. |
| [`play.rs`](../apps/qml/src/play.rs) | Play, Steam retry, external fallback, companion prompts, patch progress and signing out. |
| [`settings.rs`](../apps/qml/src/settings.rs) | Ordered queue of checked saves, path validation and custom artwork. |
| [`setup.rs`](../apps/qml/src/setup.rs), `setup/linux.rs` | First-run wizard, companion approval, installation diagnostics and file checks. |
| [`updates.rs`](../apps/qml/src/updates.rs) | Launcher update state and actions. |
| [`content.rs`](../apps/qml/src/content.rs), `content/` | News, patch notes, worlds, character search and profiles. |
| [`images.rs`](../apps/qml/src/images.rs) | Decoded pixels behind opaque `image://artwork/<id>` handles, freed with the last view handle. |

- **State out.** `state`, `settings`, `content`, `setup` and `updates` are read-only JSON string properties with change signals. All changed sections are stored before any signal fires, so a binding never sees half of a change. Bursts collapse into one refresh. The `effect(action, value)` signal carries one-shot actions: `navigate`, `revealWorld`, `close`, `exit`, `minimize`, `restore` and `copied`. `exit` carries the status that tells the entry point to open the standard interface.
- **Commands in.** `send(action, value)` routes by name or by the `setup.`, `content.` and `update.` prefixes. Any other name is treated as a preference. `pick(action, url)` accepts local file URLs only.
- **Credentials.** `submit(username, secret, otp, trial, save)` is the only path for account and OTP input. It copies the values into zeroizing buffers and never adds them to published state. Keep it that way.
- **Threads.** `Model::work` runs a job on a worker and posts its result to the Qt thread. Setup, installation, sign-in, artwork and character work compare a revision or generation before applying a result. Give new background work the same guard.
- **Resources.** [`build.rs`](../apps/qml/build.rs) embeds every `ui/*.qml` file, the `qmldir` and the artwork in `assets.qrc`. New components are picked up automatically. [`ui/qmldir`](../apps/qml/ui/qmldir) only registers the `App` singleton, which wraps the backend for the pages. Update [`backend.qmltypes`](../apps/qml/tooling/Aethergate/Native/backend.qmltypes) by hand when the QObject changes, or `qmllint` will check against the old interface.

### Compatibility with existing installations

Existing installs need no settings conversion. `config_path()` resolves `$XDG_CONFIG_HOME/ffxiv-native-launcher/config.toml` or `~/.config/ffxiv-native-launcher/config.toml` on Linux and `%APPDATA%\ffxiv-native-launcher\config.toml` on Windows. Missing keys take their defaults. Preserve existing theme, artwork, rotation, custom image, character, world, update and game window preferences. Caches retain the `ffxiv-native-launcher` directory under the platform cache root.

| Route | Behavior to preserve |
| --- | --- |
| Steam edition | Launch the linked library entry, full game `39210` or Free Trial `312060`, including for XIVLauncher.Core. On Linux automatic selection prefers `steam` on `PATH`, then a confirmed `com.valvesoftware.Steam` Flatpak. Respect explicit client and custom runner choices. Select XLM in Steam. |
| Windows edition on Linux | The official installer (`ffxivsetup*.exe`) and Play (`ffxivboot.exe` or `ffxivboot64.exe`) use Wine with the executable's parent as the working directory. Both use the configured prefix first, then `WINEPREFIX`, then `~/.wine`. Play can discover a standard installation. External XIVLauncher.Core tries `xivlauncher-core`, `xivlauncher`, then the installed `dev.goats.xivlauncher` Flatpak. |
| Native Windows | Launch Steam, the selected Square Enix executable or XIVLauncher directly. Integrated sign-in is Linux-only. |
| CLI | `--offline` pauses public requests and launcher checks while preserving cached content, game observation and explicit Play. Play may still need the network. `--interface standard` and `--interface qt` open that interface once and leave the saved choice alone. `--layout-drafts` remains session-local and can run offline. `--launch` calls blocking `launch::quick_launch` without opening a window or fetching content, checks for a running game, waits for the external launcher and reports failure. It uses the external route even with integrated sign-in saved. |
| Linux Steam bridge | Preserve `--steam-bridge <absolute-path>` and `steam_sign_in::hold_entry` in any binary installed as the bridge. Both programs support it, and setup links it to `ffxiv-native-launcher`. Integrated Steam needs compatible native Steam, XLM, hook, bridge and companion. Flatpak and custom Steam runners use external Play. |

## Shared backend API

Declare `aethergate-core.workspace = true` in the frontend’s `[dependencies]`. Replace former `ffxiv_native_launcher::core` imports with `aethergate_core`. The crate root re-exports `LauncherConfig`, `Characters`, `Edition`, `SteamClient`, `Theme`, `Artwork`, `config_path`, `CommandSpec`, `LaunchMode`, `play_mode`, `build_command`, `is_boot`, `is_setup` and `DownloadProgress`. Windows also exposes `WindowsChild`. The `config`, `command`, `files` and `progress` modules are private. See the [shared API guide](shared-core.md) for the detailed contracts.

### Worker and event ownership

Keep each controller, updater and view model on one owning thread. The core uses futures, the `blocking` worker pool and typed `async-channel` queues. No separate Tokio runtime is required. Await accepted operations without holding a view borrow or state lock. Give each receiver **one consumer**, draining events in order. Cloned receivers compete for messages. Dropping a receiver cannot undo an installation or stop a running game.

Run synchronous filesystem access, Flatpak probes, HTTP, process scans, child waits and image decoding on workers. Return changes to the owning event loop. Compare the attempt ID, session snapshot, route revision or content generation before applying a result. Discard late responses after navigation, a settings change or a superseding operation.

### Startup, setup and settings

1. On a worker, call [`setup::startup`](../crates/aethergate-core/src/setup.rs) and construct the frontend's updater before opening the window. This gives the first frame its saved theme. `Startup` returns `config`, `first_run` and `has_config`. A missing file opens setup unless `setup::remember_skip` wrote the `setup-skipped` marker. After a skip both flags are false. Report read and parse errors separately. Use `LauncherConfig::try_load_existing` when reopening setup and `try_load` when only defaults for a missing file are needed.
2. Keep the original snapshot and a draft. Use `LauncherConfig::trial` and `set_trial` for independent edition choices, and `setup::Engine::selected` and `apply` for runtime selection. Validate chooser results with `setup::PathField::validate` on a worker. Reuse the returned artwork and its accent. `set_in_draft` clears a stale boot path when the wizard changes a Wine prefix. Ordinary `set` preserves separately selected paths.
3. On Linux await `setup::Detection::scan_async`. Use `apply_recommendation`, `WineInstallation::apply` and `ready`, rescanning after path changes. Show the source and target from `companion_request` for review before running `setup::companion::Request::install` on a worker. `replaces` means that a chosen folder updates an installed companion. Verification stops before sign-in. Windows uses `setup::detect_launcher`. For read-only diagnostics use `install::inspect` on a worker or await `install::check_installation` for the selected route or folder.
4. Await `setup::save(original, draft)` for preferences and reviewed setup. Pass `None` only for a missing file, including after skip. Even an empty existing file needs `Some(config)`. Under `.config.lock` the [configuration writer](../crates/aethergate-core/src/config.rs) compares the known settings, rejects stale snapshots and malformed files, preserves unrelated comments and unknown fields including nested character keys, and publishes atomically. The lower-level `LauncherConfig::save` rewrites known settings without checking a prior snapshot. It can overwrite newer edits.
5. Build each queued edit from the last successful save when it reaches the front. Run save-dependent actions such as changing artwork, navigating to a profile or deleting its cache only after success. On failure show the error, retain committed state and cancel any deferred close. Reopen setup to review a conflict. Hold Play, setup reopen and window closure while writes are pending. Use `route_changed` to refresh installation diagnostics and `Controller::settings_saved` to invalidate stale retries. A world pin alone leaves launch errors and fallback available.

### Play, cancellation and process lifetime

Use one [`launch::Controller`](../crates/aethergate-core/src/launch/controller.rs) per launcher. It combines `session::Session`, `WindowPolicy`, the last diagnostic stage, Steam retry and fallback snapshots, and the companion response sender. The lower-level `launch::prepare` and `integrated::start` remain available. GPUI drives the following sequence from [`main.rs`](../apps/gpui/src/main.rs), Qt Quick from [`play.rs`](../apps/qml/src/play.rs).

1. Guard Play against pending settings, wizard work and launcher replacement. `begin(&config, Intent::Play)` claims the attempt synchronously. If it returns a future, await it once and pass the result to the same controller's `accept`. Stop for `Start::AlreadyRunning`, `Start::StartingElsewhere` or `Start::Unconfirmed`. The core plans the route and checks for a running game before starting it. Keep `CommandSpec` program, arguments, environment and working directory separate. Each custom command names one executable.
2. For `Start::External(launcher)` call `launcher.start()`. Feed each `LaunchEvent` to `apply_external` before display. Ignore rejected events, including late exits from older handoffs. A planning or spawn error produces `Failed`. A successful spawn produces `Started` and then `Exited`. The worker waits for the child even if the receiver drops. Launcher exit and game exit are separate events. Claim `begin_tool()` before using `External::setup` or `External::configure_companion` and drain the same events.
3. After Steam handoff, Aethergate waits up to 120 seconds for game detection. `route(&config)` retains the attempted entry while waiting or unconfirmed. Retry checks for a late start and stays unconfirmed if process visibility is unavailable. `launch::open_steam` opens the library without starting another Play.
4. On Linux, `Start::Integrated(events)` already has a worker. Pass each successful `SignInEvent` to `companion`. Present only accepted prompts. Validate input with `Response::valid_account` or `Response::valid_otp` and call `respond` with the original ID and zeroizing buffers. Offer `Response::Cancel` only while `can_cancel()` is true. Continue draining after cancellation so queued prompts stay dismissed and a game that started concurrently remains tracked.
5. Display `Failure::message` for companion failures. After draining, call `finish_sign_in(false)` for `Event::Finished`, `Cancelled` or `Error`. Use `finish_sign_in(true)` for a transport error. When `can_fallback()` and Play is available, begin `Intent::ExternalFallback`. The saved integrated login choice survives the retry.
6. At `snapshot.interval()`, run `game_process::observe(snapshot.process())` on a worker for a snapshot of `controller.session()`. Pass both to `controller.observe`. Process identity includes PID and start time. Clear transient prompts on tracked exit. Apply `window_action(&config, can_close)` on the UI thread for close, minimize or restore. Defer automatic closure during setup, pending edits or update work. Passive discovery, cancellation and failed Steam process-handle transfer never arm automatic close.

### Steam handoff and diagnostics

The [version 2 companion protocol](integrated-sign-in.md#local-protocol-version-2) uses a private inherited socket. The Steam bridge receives a library ID and can receive a companion process handle to keep the entry active after the launcher closes. If that transfer fails, keep the launcher open.

Keep credentials, OTPs, raw upstream responses and command arguments out of settings, logs and reports. For **Copy launch report**, use `report::LaunchReport::new` with the config, updater installation, `session()` and `last_stage()`. Run `collect` on a worker and copy the allowlisted result on the UI thread. Diagnostics remain status events, errors and redacted reports. The core adds no persistent general-purpose log.

### Public content and artwork

| Shared service | Frontend use |
| --- | --- |
| `bulletin::Feed` | Pair `begin` and `finish` around worker-side `bulletin::fetch(offline)`. Use `Story::category_label`. Request `lodestone::thumbnails` only for a returned fresh batch and check `is_current` before display. A failed refresh retains prior headlines and leaves Play available. |
| `lodestone` and `worlds::WorldFeed` | `promotions` provides featured items and patch notes. Use `refresh_due`, `begin`, `lodestone::worlds` and `finish` for refreshes, `status` for last-known availability and `canonical_name` for world lookup. |
| `lodestone::character::Service` | Start `run` or `run_with_images` on a worker and drain incremental `Update` messages concurrently through a bounded queue. Use `Characters` for selection, primary and removal. Call `forget` only after a successful removal save. |
| `Artwork::ALL` and `details` | The built-in pictures in the order of the slides, each with its title, link, focus, accent and darkening. |
| `artwork::load_custom` and `Promotions::map_art` | Core validates and decodes size-limited images to RGBA8. `load_custom` also computes the accent. Convert pixels on a worker. GPUI converts to BGRA textures. Qt Quick converts to `QImage` handles. Each frontend owns backdrop rotation and layout. |

### Launcher updates and progress

1. Construct [`update::Updater::new(offline)`](../crates/aethergate-core/src/update/updater.rs) on a worker. Construction repairs the AppImage shortcut even when offline. Use `start_automatic_check(&config)` at startup and `start_check()` for a manual request. For every accepted check, download or install, drain the returned receiver into `Updater::apply` on its owning thread. Read `state()` and `release()` after each event.
2. `Release::action` returns the applicable `UpdateAction`. DEB, RPM, Windows and unsupported installations get manual actions or guidance. The launcher never executes package manager commands. An eligible AppImage can use `start_download`. Core checks the release origin, matching asset, size and SHA-256 before exposing `State::Ready`.
3. Ask for confirmation and ensure Play is idle before `start_install`, or call `discard`. The installer exchanges files atomically, retains a backup and repairs the desktop shortcut on success. If saving the exchange fails, it attempts rollback and reports the backup path if recovery fails. Both transaction locks release explicitly, even when a child inherited a descriptor.
4. `update::Progress::metrics` and `integrated::PatchProgress::new` share [`DownloadProgress`](../crates/aethergate-core/src/progress.rs). Fraction, bytes per second, remaining bytes and ETA can each be unavailable. Format units in the view and omit unknown values. A slow consumer can miss intermediate download samples. Always consume the final result.

### Interface switch and saved login

Phase 6 gave both programs one identity. It removed the APIs that phase 3 had added for separate packages: `Updater::for_gpui` and `for_qml`, the `Installation::Qml*` variants, and `install_for_qml`.

| API | Behavior |
| --- | --- |
| `interface::{Interface, entry_point, run_qt, reopen}` | The saved choice and the [switch between the two programs](shared-core.md#switching-interfaces). |
| `integrated::sign_out(&config)` | Asks the companion to forget the saved login. `SignOut::Unsupported` means that an older companion had to keep it. |
| `Event::Account::can_save`, `Response::Account::save` | Let the form offer **Stay signed in**. |
| `Controller::finish_tool()` | Ends a task claimed with `begin_tool()` that ran inside the launcher, such as signing out. |
| `LauncherConfig::{interface, ask_for_account}` | New settings. They are written only while they differ from the default. |

A new public event ends the sign-out session: **exhaustive matches on `integrated::Event` must handle `SignedOut`**. [Saved login](integrated-sign-in.md#saved-login) describes what the player sees, and the [protocol table](integrated-sign-in.md#local-protocol-version-2) lists the messages.

## Build and verification

Run from the repository root. The verified toolchain was Rust and Cargo 1.100.0. See [platform requirements](../README.md#requirements) for Linux build libraries, Vulkan, desktop portals and native Windows MSVC prerequisites. The core requires a native toolchain for its dependencies and no GUI SDK. The `gui` feature gates the GPUI binary and its CLI cases.

```sh
python3 .github/scripts/release.py check
python3 -B -m unittest discover -s .github/scripts
cargo build --locked -p aethergate-core
cargo build --locked -p ffxiv-native-launcher
cargo build --locked --release
cargo fmt --all --check
cargo clippy --locked --all-targets -- -D warnings
RUSTDOCFLAGS="-D warnings" cargo doc --locked -p aethergate-core --no-deps
cargo test --locked
cargo test --locked --no-default-features
cargo test --locked --release
```

For a focused run use `cargo test --locked -p aethergate-core` or `cargo test --locked -p ffxiv-native-launcher`. Extend the [`isolated` helper](../crates/aethergate-core/tests/core_backend.rs) for route and settings cases. It runs child scenarios with temporary home, configuration and stub executables. [CLI tests](../apps/gpui/tests/cli.rs) run without a display. The standard suites require no account or game.

Inspect both dependency trees and the Linux binaries. The core tree should contain no GPUI or windowing stack. Both trees and the linked libraries should be free of Qt and QML.

```sh
cargo tree --locked -p aethergate-core -e normal,build
cargo tree --locked -p ffxiv-native-launcher -e normal,build
ldd target/debug/ffxiv-native-launcher
ldd target/release/ffxiv-native-launcher
./target/release/ffxiv-native-launcher --version
```

The Windows cross-target lint used the `x86_64-pc-windows-msvc` Rust target, LLVM tools and the following local Wine header paths on Linux. Adjust those paths for the host. Native execution requires Windows.

```sh
env CC_x86_64_pc_windows_msvc=clang-cl \
    AR_x86_64_pc_windows_msvc=llvm-lib \
    CFLAGS_x86_64_pc_windows_msvc='-imsvc/usr/include/wine/msvcrt -imsvc/usr/include/wine/windows' \
    cargo clippy --locked --target x86_64-pc-windows-msvc --all-targets -- -D warnings
```

Run the two opt-in Linux network checks separately from the standard suite. `live_fetch` contacts the public headline service. `live_appimage_download` downloads a real release, verifies it, installs it over a disposable test image and checks the backup.

```sh
cargo test --locked -p aethergate-core live_ -- --ignored
```

### Qt Quick build

QML additionally needs Qt 6 with Qt Base and Qt Declarative, a C++17 compiler and `qmake6`. It was tested with Qt 6.4.2 and 6.12.1 and CXX-Qt 0.10.0. The [Qt README](../apps/qml/README.md#build-and-run) lists runtime modules, SDK selection and Windows notes.

```sh
cargo build --locked -p aethergate-qml
cargo build --locked --release -p aethergate-qml
cargo run --locked -p aethergate-qml -- --offline
cargo clippy --locked --workspace --all-targets -- -D warnings
cargo test --locked -p aethergate-qml
cargo test --locked --workspace
qmllint -W 0 -I apps/qml/tooling -i apps/qml/ui/qmldir apps/qml/ui/*.qml
```

Use the Qt 6 `qmllint`, often `/usr/lib/qt6/bin/qmllint`. The UI tests run offscreen by default, on Linux only, with temporary homes and stub launchers. Repeat them in a real session with `wayland` or `xcb`. The second command contacts the public Lodestone and GitHub releases.

```sh
AETHERGATE_TEST_PLATFORM=wayland QT_SCALE_FACTOR=1.25 AETHERGATE_TEST_SHOTS="$(mktemp -d)" \
  cargo test --locked -p aethergate-qml --bin aethergate-qml ui_test:: -- --test-threads=1
cargo test --locked -p aethergate-qml live_public_content -- --ignored --nocapture
```

Confirm that the frontends stay independent. Both counts should be `0`.

```sh
cargo tree --locked -p aethergate-qml -e normal,build | grep -c gpui
cargo tree --locked -p ffxiv-native-launcher -e normal,build | grep -c cxx-qt
```

### Recorded results

#### The new look in Qt

The Qt pages were rebuilt after the [design of the standard interface](home-design.md). These ran on x86-64 Linux on 2026-12-30.

| Check | Result |
| --- | --- |
| `check.sh lint`, `core`, `gpui` and `qml`, workspace Clippy, core rustdoc and actionlint | Passed. actionlint reports the same informational note as before. |
| `cargo test --locked` (core and GPUI) | **138 passed, 2 ignored** |
| `cargo test --locked --no-default-features` | **119 passed, 2 ignored** |
| `cargo test --locked -p aethergate-qml`, with Qt 6.4.2 and with 6.12.1 | **19 passed, 1 ignored** each |
| `live_public_content` | Passed with 14 headlines, four regions and six patch notes |
| Windows MSVC cross-target Clippy (core and GPUI) | Passed |
| AppImage, DEB and RPM, with `verify-linux.sh` on Debian 12 and 13, Ubuntu 24.04 and 26.04, and Fedora 44 | Built and passed |
| The packaged AppImage, which contains Qt 6.4.2, compared with GPUI | Apart from extras such as the Activity page, the pages match at 1280 × 800, 1243 × 1340 and 2510 × 1340, in three themes, and at 80% and 85% interface size. |
| The packaged AppImage in an isolated Wayland session | Tried sign-in with a one-time password, a patch, the start of the game, signing out, setup, pinned Worlds, every menu and switching interfaces. The companion, Steam and the game were stand-ins. |
| Moving, resizing, maximizing, minimizing and closing the window | Passed under Openbox on X11 with Qt 6.4.2 |
| **Browse…** with GTK's desktop portal, with a portal that has no chooser, and without a session bus | A picture and a folder were chosen and saved, and Cancel changed nothing. Without a usable portal, Qt's own chooser opened. Tried on Wayland with Qt 6.4.2 and 6.12.1. On X11 the chooser stays above the launcher. |
| Shortened or cut off texts, looked for once in all seven interface sizes and in windows from 760 to 2560 pixels wide | None in 13,264 combinations of page and size, and none in the menus, the sign-out question or setup |

These defects came up along the way and are fixed.

| Defect | Fix |
| --- | --- |
| The Qt update card showed fewer details than the standard one. | Show the same states, steps and commands. |
| With Qt 6.4, buttons and texts could sit too low after a card or window changed its width. | Arrange the layouts once more before each frame. |
| With Qt 6.4, a quick turn of the mouse wheel jumped to the end of the page. Pages also ran past their ends. | Every step moves the page 72 pixels, and it stops at both ends. |
| With Qt 6.4, a scroll bar of Qt's own style left a gray mark at the edge of the window. | Build pages from Qt's template, which has no scroll bars. |
| Letters had colored edges. Outlines, lines and small icons were blurred at most window sizes, and at every interface size below 100%. | Smooth letters in gray, and move everything with edges onto whole pixels before each frame. |
| The sign-in form and the menus had the typeface of the other pages when they were on Home. | Take the typeface from the place they open in. |
| With Qt 6.4 and some fonts, the title on Home measured itself in circles when it had to wrap. The first CI run on GitHub found this. | Measure a copy of the text that never wraps. |
| About half of the World names lost their end when pinned to Home, and so did a few links and buttons at some sizes. | Never round the room for a text down. |
| **Browse…** opened a chooser drawn by Qt, with white text on white in the AppImage, instead of the desktop's own. | Ask the desktop portal, like GPUI. Qt's chooser is for desktops without one and follows the theme. |

#### Merge with the new look

`new-ui` started from `1e11bcb`, before the workspace was split. The merge moved its changes into `apps/gpui` and `aethergate-core`. These parts needed more than a move.

| Part | Result |
| --- | --- |
| Settings | The new cards have the [interface choice](shared-core.md#switching-interfaces), and the Login section with **Sign out…**. |
| Home and the account menu | The sign-out question replaces the version picker, Play and links, like the sign-in form. |
| `interface_size` | Saved through the ordered queue of checked edits. The size bar keeps its position during a slow save. |
| Artwork and news | The new pictures use the core's decoding, promotions and headline state. |
| Window buttons | Closing waits for a pending save. |

These ran on x86-64 Linux on 2026-12-30 with the merged code. Every check passed.

| Check | Result |
| --- | --- |
| `check.sh lint`, `core`, `gpui` and `qml`, workspace Clippy, core rustdoc and actionlint | Passed. actionlint reports the same informational note as before. |
| `cargo test --locked` (core and GPUI) | **138 passed, 2 ignored** |
| `cargo test --locked --no-default-features` | **119 passed, 2 ignored** |
| `cargo test --locked -p aethergate-qml` | **12 passed, 1 ignored** |
| Windows MSVC cross-target Clippy (core and GPUI) | Passed. On `new-ui` it failed because of a method that only Linux uses. |
| GPUI compared with `new-ui` (`7ae7c82`) in 56 window captures | Settings and Game Settings gained the parts above. The other pages have no visible difference at four window sizes, at 80% interface size and in three themes. |
| Signing out, the sign-in form, setup, the size bar and switching interfaces | Tried in both Home arrangements on X11, and with GPUI's own title bar on Wayland. Companions and accounts were stand-ins. |
| Live headlines, banners and events | The same as in `new-ui`. `live_fetch` passed. |
| AppImage, DEB and RPM, with `verify-linux.sh` on Debian 12 and 13, Ubuntu 24.04 and 26.04, and Fedora 44 | Built and passed |
| The packaged AppImage in an isolated desktop session | Switched in both directions. Signing out with a real XIVLauncher.Core build removed an invented account, its password and auto-login. The build for 0.5.0 kept them, and Aethergate switched to asking each time. |

#### One package and sign-out

These ran on x86-64 Linux on 2026-12-30 with phase 6. Every check passed.

| Check | Result |
| --- | --- |
| `check.sh lint`, `core`, `gpui` and `qml`, workspace Clippy, ShellCheck and actionlint | Passed. actionlint reports the same informational note as before. |
| `cargo test --locked` (core and GPUI) | **132 passed, 2 ignored** |
| `cargo test --locked --no-default-features` | **118 passed, 2 ignored** |
| `cargo test --locked -p aethergate-qml` | **12 passed, 1 ignored** |
| Windows MSVC cross-target Clippy (core and GPUI) | Passed |
| GPUI compared with `main` (`1e11bcb`) in 29 window captures | Settings gained the Interface and Login sections. The other pages, Setup, themes and layout drafts have no visible difference. |
| AppImage, DEB and RPM with both interfaces | Built on Debian 12 and packaged there and on Fedora 44. The standard interface was built without Qt. |
| `verify-linux.sh` on Debian 12 and 13, Ubuntu 24.04 and 26.04, and Fedora 44 | Passed for each format. It checks the fallback before Qt is available, then opens both interfaces. |
| The packaged AppImage in an isolated desktop session | Switched in both directions, opened the saved interface again, and registered its shortcut. |
| Signing out with real XIVLauncher.Core builds, in both interfaces | Used a private home and keyring. The 0.5.0 companion kept its login and Aethergate switched to asking each time. After the wizard updated it, the account, its password and auto-login were gone. |
| **Stay signed in** with the new companion | Used a stand-in login service in a sandbox without network. A correct login was saved and used by the next launch, also with a one-time password or as a second account. A rejected password was not saved. |

Existing defects found on the way are fixed as well.

| Defect | Fix |
| --- | --- |
| Setup rejected a companion built as documented, because it looked for files that a single-file build does not contain. | Check for the executable and its native libraries. |
| Setup could not update an installed companion. | A chosen folder replaces it after the startup check. |
| Closing the GPUI window on X11 could panic. | Quit after GPUI has handled the close request. |
| Long text in the GPUI wizard could run past the window edge. | Limit the width on a block instead of a flex container. |

#### Integration review

These ran on x86-64 Linux on 2026-12-30, on `test/multi-frontend` at `9e586b9`. Every check passed. Each frontend still had its own packages, and phase 6 removed `verify-coexistence.sh` with them.

| Check | Result |
| --- | --- |
| `check.sh lint`, `core`, `gpui` and `qml`, with ShellCheck and actionlint | Passed. actionlint reports one informational note about literal backticks. |
| `cargo test --locked` (core and GPUI) | **127 passed, 2 ignored** |
| `cargo test --locked --no-default-features` | **115 passed, 2 ignored** |
| `cargo test --locked -p aethergate-qml` | **11 passed, 1 ignored** |
| The three opt-in network tests, run separately | Passed, including a real AppImage download and replacement |
| Core unit tests, 300 runs, and the concurrent settings test, 1,500 runs | No failures |
| Six QML scenarios in virtual KWin on Wayland and X11 at 125% | Passed |
| GPUI compared with `main` (`1e11bcb`) in 29 window captures | No visible difference. They cover every page, Setup, five themes, both editions and the layout drafts, all offline. |
| Windows MSVC cross-target Clippy (core and GPUI) | Passed |
| QML for Windows, cross-compiled with LLVM-MinGW and Qt 6.10.1 | Rust and C++ compiled and linked. Under Wine 11.23, 49 core unit and 15 backend tests passed, `--version` worked, and Setup opened and completed its scan with Qt's OpenGL renderer. |
| All six Linux packages, built on Debian 12 and Fedora 44 | Built from separate containers. The GPUI container has no Qt. |
| `verify-linux.sh` on Debian 12 and 13, Ubuntu 24.04 and 26.04, and Fedora 44 | Passed for each frontend and format |
| `verify-coexistence.sh` on Debian 12, Ubuntu 26.04 and Fedora 44 | Passed |

The package checks ran the scripts from the workflows in unprivileged namespaces, since Docker was unavailable. The workflows themselves still need a run on GitHub.

The review fixed these defects. Each code fix has a regression test.

| Defect | Fix |
| --- | --- |
| Starting a companion right after installing it could fail with `Text file busy`. | Retry for up to half a second. |
| A launcher could report valid settings as unreadable while the other one created the file. | Read the file again. |
| An empty or relative `XDG_CONFIG_HOME` made settings depend on the working directory. An empty `XDG_DATA_HOME` blocked the companion install. | Treat both as unset. |
| Two launchers could both find no running game and each start one. | Hold a lock while starting the game. |
| Removing the frontend that installed the Steam bridge left setup unable to repair it. A broken AppImage bridge was reported as ready. | Report it as missing and link the current frontend. |
| `serde_json`, `zbus` and `zvariant` had published security advisories. | Update to the fixed versions. |
| The documented package list lacked `file`, which the AppImage step needs. | List every tool. |

#### Qt Quick phase

All of these ran on x86-64 Linux at `543d24e` on 2026-12-30 while preparing that handoff. Every check passed.

| Check | Result |
| --- | --- |
| `cargo test --locked` (core and GPUI) | **118 passed, 2 ignored** |
| `cargo test --locked --release` (core and GPUI) | **118 passed, 2 ignored** |
| `cargo test --locked --no-default-features` | **106 passed, 2 ignored** |
| `cargo test --locked --workspace` (adds QML) | **128 passed, 3 ignored** |
| Python release-tool tests and version check | **8 passed**, version `0.5.0` accepted |
| Formatting, workspace Clippy and core rustdoc, warnings denied | Passed |
| Windows MSVC cross-target Clippy (core and GPUI) | Passed |
| `qmllint` | No warnings |
| Optimized GPUI and QML binaries | Built, both report `0.5.0` |
| Frontend dependency separation | No GPUI crates in QML and no CXX-Qt crates in GPUI |

The totals overlap. The workspace run contains 84 core unit, 22 backend integration, 8 GPUI unit, 4 GPUI CLI, 7 QML unit and UI, and 3 QML CLI tests. The ignored tests are the opt-in network checks. They were not run for this handoff. `live_appimage_download` has not run since the GPUI phase, and phase 3 changed the updater code it exercises.

#### Phases 1 and 2

These ran on Linux at `bd4f3c5`. The live and graphical results come from the GPUI implementation checks.

| Check | Original `1e11bcb` | Core extraction `33014c0` | GPUI `bd4f3c5` |
| --- | --- | --- | --- |
| Debug tests | 96 passed, 2 ignored | 104 passed, 2 ignored | **113 passed, 2 ignored** |
| Release tests | Unrecorded | 104 passed, 2 ignored | **113 passed, 2 ignored** |
| No default features | 25 passed | 92 passed, 2 ignored | **101 passed, 2 ignored** |
| Python release tests | 7 passed | 8 passed | **8 passed** |
| Formatting, Linux Clippy and debug builds | Passed | Passed | Passed |

- Each full run at `bd4f3c5` passed 79 core unit, 22 backend integration, 8 GPUI unit and 4 CLI tests. The 101 backend tests overlap both full runs. The two ignored network checks **both passed** in the separate opt-in run during GPUI integration. They were skipped during extraction.
- Release build, core rustdoc with warnings denied, Windows MSVC target Clippy, package builds and release validation passed. The release script and Linux binary reported `0.5.0`. Dependency inspection found no GPUI or windowing stack in core and no Qt or QML dependency in either tree or the linked Linux executables.
- Regression coverage includes legacy TOML and path defaults, unknown fields, stale saves, malformed-file protection, Steam and Wine command plans, secondary libraries, prompt validation, sign-in disconnects, process observation, update integrity, rollback and cache freshness. The AppImage inherited-descriptor regression failed before `55ec919`. After the fix the core unit suite passed 40 consecutive runs during extraction. Desktop entry validation, an isolated version bump and separate LLVM resource compilation also passed during extraction.

### GPUI integration verification

Debug and release opened Setup, Home and layout drafts offline in virtual KWin on Wayland and X11 through XWayland. Starting with a legacy settings file left it byte-for-byte unchanged. For a quick Linux repeat, run the following in a graphical session after building both profiles. Close each window without changing settings before proceeding. The subshell redirects configuration, cache and data to a temporary directory. Avoid Play or installing components in this startup check, since the desktop and installed launchers remain accessible.

```sh
(
    set -eu
    scratch=$(mktemp -d)
    trap 'rm -rf -- "$scratch"' EXIT
    export XDG_CACHE_HOME="$scratch/cache" XDG_DATA_HOME="$scratch/data"
    printf "edition = 'Windows'\n" > "$scratch/legacy.toml"
    for profile in debug release; do
        export XDG_CONFIG_HOME="$scratch/$profile"
        app="./target/$profile/ffxiv-native-launcher"
        "$app" --offline                         # Setup
        config="$XDG_CONFIG_HOME/ffxiv-native-launcher/config.toml"
        mkdir -p "$(dirname "$config")"
        cp "$scratch/legacy.toml" "$config"
        "$app" --offline                         # Home
        "$app" --offline --layout-drafts
        cmp "$scratch/legacy.toml" "$config"
    done
)
```

The following additional release checks passed using temporary directories, a real GTK desktop portal for Browse and stubs for launcher behavior. They are manual regression recipes. The temporary graphical harness and logs were removed.

| Scenario | Expected result |
| --- | --- |
| Skip first run, reopen setup, complete Steam Free Trial setup, reopen and cancel | Skip survives restart without creating settings. The reviewed Steam trial selection survives cancellation. |
| Hold `.config.lock` while changing themes, artwork and preferences, toggle twice, navigate Home and request close | The UI stays responsive. After lock release, edits commit in click order, the double toggle restores the initial value and the window closes. |
| Select a character, make it primary, then change the file from a second writer before removal | A conflict leaves the character selection and cached profile intact. Review the latest file and retry removal successfully. |
| Browse to a PNG through the desktop portal | The image displays and the selected path persists. |
| Use a stub companion and external Steam runner | Escape cancels an OTP prompt. A separate run shows patch progress and ETA, game start and exit. The external trial handoff selects `312060`. |

### Qt Quick verification

These scenarios run the real window against isolated fixtures, offscreen by default. At the content of `543d24e` the first five also passed on Wayland and X11 through XWayland at 125% scaling, in virtual KWin with software OpenGL (Mesa llvmpipe).

| Test in [`ui_test.rs`](../apps/qml/src/ui_test.rs) | Coverage |
| --- | --- |
| `offline_window` | First run, companion review and installation, sign-in fields and OTP, patch progress, page navigation, offline content, minimize and maximized restore. |
| `close_after_game_started` | Automatic close once the game is detected. |
| `cancel_and_retry_externally` | Companion cancellation, failed sign-in and external fallback. |
| `installer_and_preferences` | Wine installer paths, file checks, preference saves and closing during a write. |
| `trial_setup_and_portrait_artwork` | Free Trial setup, its installer link and whole portrait artwork. |
| `steam_setup_and_news_recovery` | News retry, Steam edition switch, latest patch link, companion guide and hook guidance. Added in the integration review. |
| `sign_out_and_switch` | Signing out, the saved login and the way back to the standard interface. Added with the single package. |
| `every_page_at_every_size` | Each page at five window sizes and two interface sizes. Nothing is missing, cut off, shortened or between pixels, there is one scroll bar, and Home's formulas fit every size. Added with the new look, like the next four. |
| `pages_on_a_scaled_display` | The same pages at 85% interface size on a display with 125% scaling. |
| `resized_pages` | A page that stays open while the window changes looks like one opened at that size. |
| `controls_and_menus` | Menus, tooltips, the size bar, the mouse wheel, Qt's file chooser, the character page, a pinned world, slides and the window buttons, with the pointer and the keyboard. |
| `layout_drafts` | The three alternative layouts of `--layout-drafts`. |

[CLI tests](../apps/qml/tests/cli.rs) cover both Steam library entries, launch failures and the private bridge socket without a display.

## Known limitations

- **Updating is only partly tested.** The published AppImages of 0.5.0 and `0.6.0-beta.1` updated themselves to 1.0.0 in an isolated session. The DEB and RPM have not been updated from 0.5.0 on a real system. See [packaging limitations](packaging.md#known-limitations).
- **QML has no Windows package and has not run on real Windows.** It was cross-compiled and opened under Wine. There, Qt's default Direct3D renderer and its software renderer drew the first frame and stopped repainting, while the application kept working and OpenGL was fine. Qt's own `qml.exe` froze the same way with a small animated test window, so the fault is in that Wine and Qt setup, not in Aethergate's code. It does not show how the default renderer behaves on Windows, so check that on a real PC first. A native MSVC build is also untested.
- **Saving a login is untested with the real login service and a Steam account.** Players also have to [build the companion](integrated-sign-in.md) themselves, and one built for 0.5.0 cannot sign out.
- **QML has met few real services.** It has started the game through native Steam on one computer. Other accounts and routes, keyring, OTP and patching are untested, as are the official installer under Wine, portal file choosers other than GTK's, clipboard, physical GPUs, mixed-DPI monitors, a native Xorg session and screen readers.
- **Some advisories depend on GPUI 0.2.2.** It pins `grid 0.18`, whose overflow needs a layout of implausible size, and several unmaintained crates. They need a GPUI update.
- **Qt has two limits of its own.** It cannot guarantee that every temporary credential string is erased from memory. It also has no function for the window menu that GPUI opens with a right click on the title bar.
- **GPUI 0.2.2 does not notice when an X11 server goes away.** The standard interface then keeps running at full CPU use until it is stopped. On Wayland it exits. `1e11bcb` does the same.
- **Real systems still need verification for GPUI.** Cross-target linting does not exercise native Windows startup, resources, file dialogs, process tracking or launch routes. On Windows build with `cargo build --locked --release`. Run the [offline smoke script](../.github/scripts/test-windows.ps1) in a disposable PowerShell 7 session with `RUNNER_TEMP` set to a temporary directory. Pass `-Executable` with the absolute path to `target/release/ffxiv-native-launcher.exe`. Exercise Steam, Square Enix and XIVLauncher separately.
- **The GPUI integration runs used stubs.** On disposable installations verify native Steam/XLM and Flatpak routes, Wine prefixes, the real keyring, sign-in and MFA, game patching, bridge transfer, game exit, close/minimize/restore and packaged AppImage replacement and rollback. The live download used a test target. Restricted process visibility can limit duplicate-game detection.
- **A launcher holding older settings refuses to save** until it is reopened. Otherwise two launchers can be open together. [Coordination between launchers](shared-core.md#coordination-between-launchers) lists what protects each operation.
- **Cargo reports a future incompatibility** in transitive `proc-macro-error2 2.0.1`. Clippy passed with warnings denied. Review this with the next GPUI dependency update.

## Remaining work

1. **Finish the package checks.** Follow the [checklist](packaging.md#checks-on-real-systems).
2. **Build and run QML on real Windows.** Start with the default renderer. Use matching Qt and Rust compiler ABIs. Check launch routes, file dialogs, window actions and the executable's icon and version details, for which `apps/qml` has no resource script yet.
3. **Complete the real-system checks.** Follow the [Qt manual list](../apps/qml/README.md#manual-verification-before-distribution) and the GPUI items under [known limitations](#known-limitations). Use disposable installations and an authorized account.
4. **Package QML for Windows.** The updater expects one executable, and Qt needs its libraries beside it. Choose an installer or a static Qt build, then extend the asset list. Settings offers the choice as soon as both programs are installed.
5. **Check accessibility** with a screen reader.

## Commit history

The first phase extracted the backend from `1e11bcb` onto `refactor/shared-core`. The second phase migrated GPUI on top of `8f32a1d`. The third added Qt Quick on top of `82736d7`. List the later phases with `git log --oneline 97a5cc8..61e65dc`, the new look with `git log --oneline 1e11bcb..7ae7c82`, and its Qt version with `git log --oneline 1b016fc.. -- apps/qml`.

| Phase | Commit | Change |
| --- | --- | --- |
| Core | `8fab664` | Split the workspace, moved services, UI, tests, fixtures and Windows build script, and adapted version and packaging checks. |
| Core | `042c9cd` | Added asynchronous Play, child supervision, companion sign-in, Steam handoff and patch metrics. |
| Core | `9e98882` | Centralized first-run policy, setup recommendations, readiness checks and reviewed saves. |
| Core | `83d433a` | Moved updater state, verified installation, progress and shortcut repair into core. |
| Core | `ad74d75` | Moved profile image conversion to a worker and bounded delivery. |
| Core | `55ec919` | Released AppImage locks explicitly on transaction exit and rollback. |
| Core | `33014c0` | Documented shared APIs, worker events and migration requirements. |
| Core | `8f32a1d` | Recorded the shared-core handoff and established the GPUI branch base. |
| GPUI | `55c6b5f` | Added checked preference edits that preserve existing TOML and unfamiliar fields. |
| GPUI | `dedb827` | Moved startup off the GPUI thread, ordered saves and deferred UI effects and close. |
| GPUI | `73eea94` | Shared Play, Steam retries, sign-in cancellation, observation and window policy. |
| GPUI | `0a2a3db` | Shared engine and account choices, path validation, companion planning and installation checks. |
| GPUI | `8778516` | Shared headline state, thumbnail freshness and world refresh and lookup policy. |
| GPUI | `3f47ca1` | Shared automatic update policy, verified package actions and download metrics. |
| GPUI | `bd4f3c5` | Documented the GPUI adapter, event lifecycle and QML prerequisites. |
| GPUI | `82736d7` | Recorded the GPUI handoff and established the QML branch base. |
| QML | `cc11f8c` | Planned the frontend and recorded the CXX-Qt compatibility probe. |
| QML | `4672d4d` | Scoped updates, shortcuts and Steam bridge installation to the selected frontend. |
| QML | `0d8ab74` | Connected CXX-Qt to launch, setup, update and content services. |
| QML | `2894c72` | Built the pages, controls and offline UI scenarios. |
| QML | `dc7c115` | Tested companion cancellation, external fallback and headless Steam routes. |
| QML | `2c74667` | Batched read-only state updates and kept failed wizard saves visible. |
| QML | `5401344` | Refined compact navigation, expansion artwork and character progress. |
| QML | `032ed7b` | Tested Wine installation, file checks and closing during a save. |
| QML | `e0c0093` | Revealed pinned world rows and added the opt-in live test. |
| QML | `6b05ce8` | Tested companion approval, credential fields and window policy. |
| QML | `374c785` | Documented the Qt build, API boundaries and parity checks. |
| QML | `543d24e` | Closed the remaining GPUI parity gaps. |

## Release and file inventory

[Release preparation](../.github/scripts/release.py) reads `[workspace.package].version`, checks explicit member paths and inherited versions, and updates matching local lock entries. Preserve third-party resolutions. Linux and Windows package the same candidate. The [release workflow](../.github/workflows/publish-release.yml) requires validation and every package job. The [asset list](../packaging/release-assets.toml) names one package per format, with both interfaces in the Linux ones. Push, tagging and publication require separate authorization.

The extraction through `33014c0` changed 68 paths. `8f32a1d` added this handoff. The GPUI phase changed **29 paths** (3 additions and 26 edits). Across those two phases **72 paths** changed (15 additions, 8 edits in place, 48 moves and 1 deletion). The QML phase, including this revision, changed **79 paths** (66 additions and 13 edits). All three phases changed **138 paths** (81 additions, 8 edits in place, 48 moves and 1 deletion). A move counts once.

```sh
git diff --name-status --find-renames 1e11bcb 33014c0
git diff --name-status --find-renames 8f32a1d bd4f3c5
git diff --name-status --find-renames 1e11bcb bd4f3c5
git diff --name-status --find-renames 82736d7 97a5cc8
git diff --name-status --find-renames 1e11bcb 97a5cc8
```

### QML phase files

This phase changed nothing in `apps/gpui`, `packaging`, `.github` or the settings schema. Phase 6 later removed `docs/qml-identity.md` and renamed `identity.rs` to `packages.rs`.

| Directory | Change | Files |
| --- | --- | --- |
| `.` | edit | `AGENTS.md`, `Cargo.lock`, `Cargo.toml`, `README.md` |
| `apps/qml` | add | `Cargo.toml`, `PROGRESS.md`, `assets.qrc`, `build.rs` |
| `apps/qml` | edit | `README.md` |
| `apps/qml/src` | add | `bridge.rs`, `content.rs`, `host.cpp`, `host.h`, `images.rs`, `main.rs`, `play.rs`, `settings.rs`, `setup.rs`, `ui_test.rs`, `updates.rs` |
| `apps/qml/src/content` | add | `characters.rs`, `profile.rs` |
| `apps/qml/src/setup` | add | `linux.rs` |
| `apps/qml/tests` | add | `Close.qml`, `Installation.qml`, `Public.qml`, `Recovery.qml`, `Scenario.qml`, `Trial.qml`, `cli.rs`, `companion.sh`, `profile.json` |
| `apps/qml/tooling/Aethergate/Native` | add | `backend.qmltypes`, `qmldir` |
| `apps/qml/ui` | add | `ActionButton.qml`, `Activity.qml`, `App.qml`, `Card.qml`, `Character.qml`, `CompactPlay.qml`, `ContentCarousel.qml`, `ContentPanel.qml`, `ContentProfile.qml`, `EditionPicker.qml`, `Field.qml`, `Header.qml`, `Hero.qml`, `Home.qml`, `LabelText.qml`, `LaunchPanel.qml`, `Main.qml`, `Manage.qml`, `Meter.qml`, `News.qml`, `PageScroll.qml`, `PathRow.qml`, `PlayButton.qml`, `Preference.qml`, `PressButton.qml`, `Settings.qml`, `SetupLauncher.qml`, `SetupPanel.qml`, `SetupText.qml`, `SignIn.qml`, `Themes.qml`, `Updates.qml`, `Wizard.qml`, `Worlds.qml`, `qmldir` |
| `crates/aethergate-core/src` | edit | `report.rs`, `update.rs` |
| `crates/aethergate-core/src/setup` | edit | `companion.rs` |
| `crates/aethergate-core/src/update` | edit | `desktop.rs`, `updater.rs` |
| `crates/aethergate-core/src/update/tests` | add | `identity.rs` |
| `crates/aethergate-core/src/update/tests` | edit | `desktop_integration.rs` |
| `docs` | add | `qml-identity.md` |
| `docs` | edit | `multi-frontend-migration.md`, `shared-core.md` |

### Core and GPUI phase files

Each row lists files relative to its directory. **Overall** compares `1e11bcb` with `bd4f3c5`. **GPUI phase** compares `8f32a1d` with `bd4f3c5`. A dash means the file was unchanged during that phase. Moves preserve the old root-relative suffix under the new package unless a different source is shown. The old `src/core.rs` split into `command.rs` and `config.rs`. The new library entry point replaces `src/lib.rs`.

| Directory | Overall | GPUI phase | Files |
| --- | --- | --- | --- |
| `.` | edit | — | `AGENTS.md`, `Cargo.lock`, `Cargo.toml`, `README.md` |
| `.github/actions/linux-packages` | edit | — | `action.yml` |
| `.github/scripts` | edit | — | `release.py`, `test_release.py` |
| `.github/workflows` | edit | — | `windows-package.yml` |
| `apps/gpui` | add | — | `Cargo.toml` |
| `apps/gpui` | move + edit | — | `build.rs` |
| `apps/gpui/src` | add | add | `settings.rs` |
| `apps/gpui/src` | move | — | `cli.rs`, `sign_in.rs` |
| `apps/gpui/src` | move + edit | edit | `main.rs`, `ui.rs` |
| `apps/gpui/src` | move + edit | — | `artwork.rs`, `theme.rs` |
| `apps/gpui/src/ui` | move + edit | edit | `character.rs`, `header.rs`, `home.rs`, `launch.rs`, `news.rs`, `setup.rs`, `setup_windows.rs`, `updates.rs` |
| `apps/gpui/src/ui/character` | move | — | `profile.rs` |
| `apps/gpui/src/ui/character` | move + edit | edit | `discovery.rs` |
| `apps/gpui/tests` | move + edit | — | `cli.rs` |
| `apps/qml` | add | — | `README.md` |
| `crates/aethergate-core` | add | — | `Cargo.toml` |
| `crates/aethergate-core/src` | add | add | `progress.rs` |
| `crates/aethergate-core/src` | add | edit | `config.rs`, `launch.rs`, `lib.rs`, `setup.rs` |
| `crates/aethergate-core/src` | add | — | `artwork.rs` |
| `crates/aethergate-core/src` | move | — | `files.rs`, `game_process.rs` |
| `crates/aethergate-core/src` | move + edit | edit | `bulletin.rs`, `install.rs`, `update.rs`, `worlds.rs` |
| `crates/aethergate-core/src` | move + edit | — | `integrated.rs`, `lodestone.rs`, `report.rs`, `session.rs`, `steam_sign_in.rs` |
| `crates/aethergate-core/src` | move + edit from `src/core.rs` | edit | `command.rs` |
| `crates/aethergate-core/src/command` | move + edit from `src/core/windows.rs` | — | `windows.rs` |
| `crates/aethergate-core/src/game_process` | move | — | `linux.rs`, `windows.rs` |
| `crates/aethergate-core/src/integrated` | add | — | `sign_in.rs` |
| `crates/aethergate-core/src/integrated` | move + edit | edit | `protocol.rs` |
| `crates/aethergate-core/src/launch` | add | add | `controller.rs` |
| `crates/aethergate-core/src/lodestone` | move | — | `character.rs` |
| `crates/aethergate-core/src/lodestone/character` | move | — | `parse.rs`, `tests.rs` |
| `crates/aethergate-core/src/lodestone/character` | move + edit | — | `client.rs` |
| `crates/aethergate-core/src/setup` | move + edit | — | `companion.rs`, `skip.rs` |
| `crates/aethergate-core/src/setup` | move + edit from `src/setup.rs` | edit | `linux.rs` |
| `crates/aethergate-core/src/update` | add | edit | `updater.rs` |
| `crates/aethergate-core/src/update` | move + edit | — | `desktop.rs` |
| `crates/aethergate-core/src/update/tests` | move + edit | — | `desktop_integration.rs` |
| `crates/aethergate-core/tests` | move + edit | edit | `core_backend.rs` |
| `crates/aethergate-core/tests/fixtures/lodestone` | move | — | `history.html`, `jobs.html`, `profile.html`, `tooltip.html` |
| `docs` | add | edit | `multi-frontend-migration.md`, `shared-core.md` |
| `src` | delete | — | `lib.rs` |
