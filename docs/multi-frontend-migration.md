# Aethergate multi-frontend migration handoff

**The GPUI migration is complete on `refactor/gpui`.** The implementation and API guide through `bd4f3c5` build on `refactor/shared-core` at `8f32a1d`. The original application baseline is `1e11bcb`. The workspace remains at `0.5.0`. This handoff records the local changes. No release or version bump is part of the migration.

**GPUI is the only buildable frontend.** It uses `aethergate-core` directly and builds independently of Qt and QML. [Qt Quick](../apps/qml/README.md) has a reserved directory outside the workspace. A useful first QML milestone is a small Rust-to-Qt bridge using the same settings and launch contracts. **Keep GPUI package operations disabled in that bridge.** Even offline, `Updater::for_gpui` can repair a GPUI desktop shortcut.

- [Architecture and compatibility](#what-changed) explains where code belongs and what existing installations expect.
- [Shared backend API](#shared-backend-api) covers worker ownership, saves, Play, sign-in, content and updates.
- [Build and verification](#build-and-verification) includes reproducible commands, [test results](#recorded-results) and [desktop checks](#gpui-integration-verification).
- [Known limitations](#known-limitations) and [remaining work](#remaining-work) separate real-system checks from future frontend development.
- [Commit history](#commit-history) and the [file inventory](#release-and-file-inventory) cover both migration phases.

## What changed

The old root library exposed settings, command planning and the companion protocol. Many services, including process tracking, update installation and public content, required the GUI feature. The [Rust 2024 workspace](../Cargo.toml) now has two explicit members. Both inherit the version, edition and license, and share the lockfile, target directory and [vendored xattr override](../vendor/README.md).

| Owner | Responsibilities |
| --- | --- |
| [`aethergate-core`](../crates/aethergate-core/src/lib.rs) | Preferences and validation, installation discovery, setup policy, command plans, child supervision, integrated sign-in transport, Steam handoff, session and window policy, progress, diagnostics, public content and launcher updates. |
| [GPUI application](../apps/gpui/src/main.rs) | CLI and window bootstrap, view state, timers, worker dispatch, request IDs, event consumption, user confirmation, clipboard and applying window actions. [Settings](../apps/gpui/src/settings.rs) orders edits and their UI effects. |
| [GPUI views](../apps/gpui/src/ui.rs) | Existing layouts, responsive sizing, themes, animations, artwork rendering, keyboard navigation, focus, prompts, file chooser and display of status, errors and progress. |
| [External launchers and Linux companion](integrated-sign-in.md) | Saved credentials, keyring, authentication, game installation, patching and game startup. The XLM hook and Steam bridge coordinate the linked Steam entry. |

The core is an in-process library. There is no daemon or IPC between frontends. The existing companion and Steam bridge remain separate processes. The GPUI package and binary are still `ffxiv-native-launcher` with default feature `gui` and desktop ID `aethergate`. Its CLI parser and Windows resource build script stay in the app. Shared artwork, packaging templates, companion patches and vendored sources stayed in place.

### Compatibility with existing installations

Existing installs need no settings conversion. `config_path()` resolves `$XDG_CONFIG_HOME/ffxiv-native-launcher/config.toml` or `~/.config/ffxiv-native-launcher/config.toml` on Linux and `%APPDATA%\ffxiv-native-launcher\config.toml` on Windows. Missing keys take their defaults. Preserve existing theme, expansion artwork, rotation, custom image, character, world, update and game window preferences. Caches retain the `ffxiv-native-launcher` directory under the platform cache root.

| Route | Behavior to preserve |
| --- | --- |
| Steam edition | Launch the linked library entry, full game `39210` or Free Trial `312060`, including for XIVLauncher.Core. On Linux automatic selection prefers `steam` on `PATH`, then a confirmed `com.valvesoftware.Steam` Flatpak. Respect explicit client and custom runner choices. Select XLM in Steam. |
| Windows edition on Linux | The official installer (`ffxivsetup*.exe`) and Play (`ffxivboot.exe` or `ffxivboot64.exe`) use Wine with the executable's parent as the working directory. Both use the configured prefix first, then `WINEPREFIX`, then `~/.wine`. Play can discover a standard installation. External XIVLauncher.Core tries `xivlauncher-core`, `xivlauncher`, then the installed `dev.goats.xivlauncher` Flatpak. |
| Native Windows | Launch Steam, the selected Square Enix executable or XIVLauncher directly. Integrated sign-in is Linux-only. |
| CLI | `--offline` pauses public requests and launcher checks while preserving cached content, game observation and explicit Play. Play may still need the network. `--layout-drafts` remains session-local and can run offline. `--launch` calls blocking `launch::quick_launch` without opening a window or fetching content, checks for a running game, waits for the external launcher and reports failure. It uses the external route even with integrated sign-in saved. |
| Linux Steam bridge | Preserve `--steam-bridge <absolute-path>` and `steam_sign_in::hold_entry` in any binary installed as the bridge. Integrated Steam needs compatible native Steam, XLM, hook, bridge and companion. Flatpak and custom Steam runners use external Play. |

## Shared backend API

Declare `aethergate-core.workspace = true` in the frontend’s `[dependencies]`. Replace former `ffxiv_native_launcher::core` imports with `aethergate_core`. The crate root re-exports `LauncherConfig`, `Characters`, `Edition`, `SteamClient`, `Theme`, `ExpansionArtwork`, `config_path`, `CommandSpec`, `LaunchMode`, `play_mode`, `build_command`, `is_boot`, `is_setup` and `DownloadProgress`. Windows also exposes `WindowsChild`. The `config`, `command`, `files` and `progress` modules are private. See the [shared API guide](shared-core.md) for the detailed contracts.

### Worker and event ownership

Keep each controller, updater and view model on one owning thread. The core uses futures, the `blocking` worker pool and typed `async-channel` queues. No separate Tokio runtime is required. Await accepted operations without holding a view borrow or state lock. Give each receiver **one consumer**, draining events in order. Cloned receivers compete for messages. Dropping a receiver cannot undo an installation or stop a running game.

Run synchronous filesystem access, Flatpak probes, HTTP, process scans, child waits and image decoding on workers. Return changes to the owning event loop. Compare the attempt ID, session snapshot, route revision or content generation before applying a result. Discard late responses after navigation, a settings change or a superseding operation.

### Startup, setup and settings

1. On a worker, call [`setup::startup`](../crates/aethergate-core/src/setup.rs) and construct the GPUI updater before opening the window. This gives the first frame its saved theme. `Startup` returns `config`, `first_run` and `has_config`. A missing file opens setup unless `setup::remember_skip` wrote the `setup-skipped` marker. After a skip both flags are false. Report read and parse errors separately. Use `LauncherConfig::try_load_existing` when reopening setup and `try_load` when only defaults for a missing file are needed.
2. Keep the original snapshot and a draft. Use `LauncherConfig::trial` and `set_trial` for independent edition choices, and `setup::Engine::selected` and `apply` for runtime selection. Validate chooser results with `setup::PathField::validate` on a worker. Reuse returned artwork pixels. `set_in_draft` clears a stale boot path when the wizard changes a Wine prefix. Ordinary `set` preserves separately selected paths.
3. On Linux await `setup::Detection::scan_async`. Use `apply_recommendation`, `WineInstallation::apply` and `ready`, rescanning after path changes. Show the source and target from `companion_request` for review before running `setup::companion::Request::install` on a worker. Verification stops before sign-in. Windows uses `setup::detect_launcher`. For read-only diagnostics use `install::inspect` on a worker or await `install::check_installation` for the selected route or folder.
4. Await `setup::save(original, draft)` for preferences and reviewed setup. Pass `None` only for a missing file, including after skip. Even an empty existing file needs `Some(config)`. Under `.config.lock` the [configuration writer](../crates/aethergate-core/src/config.rs) compares the known settings, rejects stale snapshots and malformed files, preserves unrelated comments and unknown fields including nested character keys, and publishes atomically. The lower-level `LauncherConfig::save` rewrites known settings without checking a prior snapshot. It can overwrite newer edits.
5. Build each queued edit from the last successful save when it reaches the front. Run save-dependent actions such as changing artwork, navigating to a profile or deleting its cache only after success. On failure show the error, retain committed state and cancel any deferred close. Reopen setup to review a conflict. Hold Play, setup reopen and window closure while writes are pending. Use `route_changed` to refresh installation diagnostics and `Controller::settings_saved` to invalidate stale retries. A world pin alone leaves launch errors and fallback available.

### Play, cancellation and process lifetime

Use one [`launch::Controller`](../crates/aethergate-core/src/launch/controller.rs) per launcher. It combines `session::Session`, `WindowPolicy`, the last diagnostic stage, Steam retry and fallback snapshots, and the companion response sender. The lower-level `launch::prepare` and `integrated::start` remain available. GPUI drives the following sequence from [`main.rs`](../apps/gpui/src/main.rs).

1. Guard Play against pending settings, wizard work and launcher replacement. `begin(&config, Intent::Play)` claims the attempt synchronously. If it returns a future, await it once and pass the result to the same controller's `accept`. Stop for `Start::AlreadyRunning` or `Start::Unconfirmed`. The core plans the route and checks for a running game before starting it. Keep `CommandSpec` program, arguments, environment and working directory separate. Each custom command names one executable.
2. For `Start::External(launcher)` call `launcher.start()`. Feed each `LaunchEvent` to `apply_external` before display. Ignore rejected events, including late exits from older handoffs. A planning or spawn error produces `Failed`. A successful spawn produces `Started` and then `Exited`. The worker waits for the child even if the receiver drops. Launcher exit and game exit are separate events. Claim `begin_tool()` before using `External::setup` or `External::configure_companion` and drain the same events.
3. After Steam handoff, Aethergate waits up to 120 seconds for game detection. `route(&config)` retains the attempted entry while waiting or unconfirmed. Retry checks for a late start and stays unconfirmed if process visibility is unavailable. `launch::open_steam` opens the library without starting another Play.
4. On Linux, `Start::Integrated(events)` already has a worker. Pass each successful `SignInEvent` to `companion`. Present only accepted prompts. Validate input with `Response::valid_account` or `Response::valid_otp` and call `respond` with the original ID and zeroizing buffers. Offer `Response::Cancel` only while `can_cancel()` is true. Continue draining after cancellation so queued prompts stay dismissed and a game that started concurrently remains tracked.
5. Display `Failure::message` for companion failures. After draining, call `finish_sign_in(false)` for `Event::Finished`, `Cancelled` or `Error`. Use `finish_sign_in(true)` for a transport error. When `can_fallback()` and Play is available, begin `Intent::ExternalFallback`. The saved integrated login choice survives the retry.
6. At `snapshot.interval()`, run `game_process::observe(snapshot.process())` on a worker for a snapshot of `controller.session()`. Pass both to `controller.observe`. Process identity includes PID and start time. Clear transient prompts on tracked exit. Apply `window_action(&config, can_close)` on the UI thread for close, minimize or restore. Defer automatic closure during setup, pending edits or update work. Passive discovery, cancellation and failed Steam process-handle transfer never arm automatic close.

### Steam handoff and diagnostics

The [version 2 companion protocol](integrated-sign-in.md#local-protocol-version-2) uses a private inherited socket. The Steam bridge receives a library ID and can receive a companion process handle to keep the entry active after GPUI closes. If that transfer fails, keep the launcher open.

Keep credentials, OTPs, raw upstream responses and command arguments out of settings, logs and reports. For **Copy launch report**, use `report::LaunchReport::new` with the config, updater installation, `session()` and `last_stage()`. Run `collect` on a worker and copy the allowlisted result on the UI thread. Diagnostics remain status events, errors and redacted reports. The core adds no persistent general-purpose log.

### Public content and artwork

| Shared service | Frontend use |
| --- | --- |
| `bulletin::Feed` | Pair `begin` and `finish` around worker-side `bulletin::fetch(offline)`. Use `Story::category_label`. Request `lodestone::thumbnails` only for a returned fresh batch and check `is_current` before display. A failed refresh retains prior headlines and leaves Play available. |
| `lodestone` and `worlds::WorldFeed` | `promotions` provides featured items and patch notes. Use `refresh_due`, `begin`, `lodestone::worlds` and `finish` for refreshes, `status` for last-known availability and `canonical_name` for world lookup. |
| `lodestone::character::Service` | Start `run` or `run_with_images` on a worker and drain incremental `Update` messages concurrently through a bounded queue. Use `Characters` for selection, primary and removal. Call `forget` only after a successful removal save. |
| `artwork::load_custom` and `Promotions::map_art` | Core validates and decodes size-limited images to RGBA8. Convert pixels on a worker. GPUI owns BGRA conversion, textures, backdrop rotation and layout. |

### Launcher updates and progress

1. Construct [`update::Updater::for_gpui(offline)`](../crates/aethergate-core/src/update/updater.rs) on a worker. Use `start_automatic_check(&config)` at startup and `start_check()` for a manual request. For every accepted check, download or install, drain the returned receiver into `Updater::apply` on its owning thread. Read `state()` and `release()` after each event.
2. `Release::action` returns the applicable `UpdateAction`. DEB, RPM, Windows and unsupported installations get manual actions or guidance. The launcher never executes package manager commands. An eligible AppImage can use `start_download`. Core checks the release origin, matching asset, size and SHA-256 before exposing `State::Ready`.
3. Ask for confirmation and ensure Play is idle before `start_install`, or call `discard`. The installer exchanges files atomically, retains a backup and repairs the desktop shortcut on success. If saving the exchange fails, it attempts rollback and reports the backup path if recovery fails. Both transaction locks release explicitly, even when a child inherited a descriptor.
4. `update::Progress::metrics` and `integrated::PatchProgress::new` share [`DownloadProgress`](../crates/aethergate-core/src/progress.rs). Fraction, bytes per second, remaining bytes and ETA can each be unavailable. Format units in the view and omit unknown values. A slow consumer can miss intermediate download samples. Always consume the final result.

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

### Recorded results

The standard suites, builds, lints and dependency checks ran again on Linux at `bd4f3c5` during handoff preparation. The live and graphical results come from the GPUI implementation checks.

| Check | Original `1e11bcb` | Core extraction `33014c0` | GPUI `bd4f3c5` |
| --- | --- | --- | --- |
| Debug tests | 96 passed, 2 ignored | 104 passed, 2 ignored | **113 passed, 2 ignored** |
| Release tests | Unrecorded | 104 passed, 2 ignored | **113 passed, 2 ignored** |
| No default features | 25 passed | 92 passed, 2 ignored | **101 passed, 2 ignored** |
| Python release tests | 7 passed | 8 passed | **8 passed** |
| Formatting, Linux Clippy and debug builds | Passed | Passed | Passed |

- Each current full run passed 79 core unit, 22 backend integration, 8 GPUI unit and 4 CLI tests. The 101 backend tests overlap both full runs. The two ignored network checks **both passed** in the separate opt-in run during GPUI integration. They were skipped during extraction.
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

## Known limitations

- **Real systems still need verification.** Cross-target linting does not exercise native Windows startup, resources, file dialogs, process tracking or launch routes. On Windows build with `cargo build --locked --release`. Run the [offline smoke script](../.github/scripts/test-windows.ps1) in a disposable PowerShell 7 session with `RUNNER_TEMP` set to a temporary directory. Pass `-Executable` with the absolute path to `target/release/ffxiv-native-launcher.exe`. Exercise Steam, Square Enix and XIVLauncher separately.
- **The integration runs used stubs.** On disposable installations verify native Steam/XLM and Flatpak routes, Wine prefixes, the real keyring, sign-in and MFA, game patching, bridge transfer, game exit, close/minimize/restore and packaged AppImage replacement and rollback. The live download used a test target. Restricted process visibility can limit duplicate-game detection.
- **Each controller owns one launcher.** Checked saves reject stale snapshots, the companion lock protects integrated sessions and AppImage locks protect replacement. Concurrent clients still need a policy for external launches, component installation and update coordination.
- **Cargo reports a future incompatibility** in transitive `proc-macro-error2 2.0.1`. Clippy passed with warnings denied. Review this with the next GPUI dependency update.

## Remaining work

1. **Prototype the Qt Quick bridge.** Evaluate CXX-Qt with Qt 6 and the Rust toolchain. Exercise startup, offline content, a checked edit and stubbed Play first. Own Rust state on one thread, await operations on a Rust executor or receive on workers, then queue notifications to the owning QObject. Carry request IDs through cancellation and teardown. Expose sanitized progress and status. Keep secrets out of long-lived QML properties and queued diagnostics.
2. **Isolate the new frontend.** Add `apps/qml` as an explicit workspace member once buildable. Keep Qt libraries, build scripts, widgets and frontend-only preferences such as geometry local. Preserve the existing GPUI keys. Verify core and GPUI still build on machines without Qt or QML development packages.
3. **Generalize shared package APIs before enabling updates or bridge installation.** Pass frontend identity into `update::Installation::detect`, `appimage_path`, asset selection, desktop shortcut repair and `setup::companion::Request::install`. Keep `Updater::for_gpui` compatible. Give QML distinct executable and asset names, package markers, desktop IDs and shortcuts. Test coexistence, reject cross-frontend packages, and ensure each bridge invokes a binary supporting `--steam-bridge`.
4. **Define simultaneous-client behavior.** Exercise both clients with `setup::save` against the same file, including first creation and conflicts. Specify ownership and recovery for concurrent external Play, companion setup and update attempts. Cover disconnects, late events, failed handoffs and cancellation races.
5. **Extend CI and packaging.** Keep one workspace version and independent build and test jobs for each shipping frontend. Add artifact checks before distribution. Compare feature parity, responsive layouts, high DPI, fractional scaling, accessibility, keyboard navigation, Wayland and X11. Complete the [real-system checks](#known-limitations). See [QML prerequisites](shared-core.md#before-shipping-a-qml-client).

## Commit history

The first phase extracted the backend from `1e11bcb` onto `refactor/shared-core`. The second phase migrated GPUI on top of `8f32a1d`. These are the implementation and documentation commits preceding this handoff revision.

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

## Release and file inventory

[Release preparation](../.github/scripts/release.py) reads `[workspace.package].version`, checks explicit member paths and inherited versions, and updates matching local lock entries. Preserve third-party resolutions. Linux and Windows package the same candidate. The [release workflow](../.github/workflows/publish-release.yml) requires validation and both platform jobs. The [asset list](../.github/scripts/publish.sh) still expects an AppImage, DEB, RPM, Windows executable and `SHA256SUMS`. There is no QML artifact. Push, tagging and publication require separate authorization.

The extraction through `33014c0` changed 68 paths. `8f32a1d` added this handoff. The GPUI phase changed **29 paths** (3 additions and 26 edits). Across both phases **72 paths** changed (15 additions, 8 edits in place, 48 moves and 1 deletion). A move counts once. This documentation revision keeps the same path totals.

```sh
git diff --name-status --find-renames 1e11bcb 33014c0
git diff --name-status --find-renames 8f32a1d bd4f3c5
git diff --name-status --find-renames 1e11bcb bd4f3c5
```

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
