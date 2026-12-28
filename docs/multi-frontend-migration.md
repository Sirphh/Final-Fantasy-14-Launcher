# Aethergate multi-frontend migration handoff

**Resume on `refactor/shared-core`.** The shared backend and GPUI migration are committed locally. The implementation spans `1e11bcb` (the original `main`) through `33014c0`, still at version `0.5.0`. This handoff follows those seven commits. No push, tag, or release was made.

**GPUI is the only buildable frontend.** [apps/qml](../apps/qml/) reserves a directory for Qt Quick. There is no Qt dependency, bridge, binary, or QML release asset yet. Start with [remaining work](#remaining-work) before adding the second workspace member. In particular, `Updater::for_gpui` can repair a GPUI shortcut even offline.

## What changed

The old root crate exposed configuration, command planning, and the companion protocol. Its GPUI binary owned most other services. The virtual [Cargo workspace](../Cargo.toml) now builds an independent Rust 2024 library and a GPUI application. Both inherit the workspace version, edition, and license. They share a lockfile, target directory, and the [vendored xattr override](../vendor/README.md).

| Commit | Change |
| --- | --- |
| `8fab664` | Split the workspace, moved backend services, UI, tests, fixtures, and Windows resources, and adapted version tooling and package checks. |
| `042c9cd` | Moved Play preparation, process supervision, companion sign-in, Steam handoff, and patch metrics into typed Rust operations. |
| `9e98882` | Centralized first-run detection, route recommendations, readiness checks, and reviewed configuration saves. |
| `83d433a` | Moved update state, progress delivery, verified installation, and shortcut repair into the core. |
| `ad74d75` | Converted profile images on a worker and bounded the delivery queue. |
| `55ec919` | Released both AppImage locks explicitly on transaction exit, including rollback. A descriptor inherited during a concurrent fork could otherwise prolong a lock. |
| `33014c0` | Updated project guidance and documented the shared API and migration requirements. |

The [GPUI app](../apps/gpui/src/main.rs) still owns the event loop, CLI parsing, prompt widgets, transient state, timers, file dialogs, clipboard, rendering, and window actions. Its binary and package remain `ffxiv-native-launcher`, with desktop ID `aethergate`. The core links directly into the app. It adds no daemon or frontend IPC. The existing Linux companion and Steam bridge remain separate processes.

## Shared backend API

Use `aethergate-core.workspace = true` in a frontend's dependencies. Imports formerly under `ffxiv_native_launcher::core` now come from [`aethergate_core`](../crates/aethergate-core/src/lib.rs). The `config`, `command`, and `files` modules are private. Public configuration and command types are re-exported at the crate root. See [the shared API guide](shared-core.md) for the detailed call sequence.

Keep one owner for mutable session and updater state. Operations use the `blocking` worker pool, Rust futures, and typed `async-channel` receivers. Drain each receiver in order. Clones compete for messages. On Qt, await off the UI thread and queue changes to the owning QObject. Carry an attempt ID or configuration revision so an old result cannot replace a newer view. Never wait on a child, poll processes, decode images, or perform blocking HTTP calls on a UI thread.

### Configuration and setup

- `setup::startup()` returns `Result<Startup, String>` with `config` and `first_run`. Only an absent file without a skip marker starts setup. Surface read and parse errors. Use `setup::remember_skip()` on explicit skip and `LauncherConfig::try_load_existing()` when reopening.
- On Linux await `setup::Detection::scan_async(draft)`. Use `Engine`, `apply_recommendation`, `ready`, and `companion_target` to guide the draft. Rescan after changes. Run `setup::companion::Request::install` on a worker after approval. Verification stops before login. Windows uses `setup::detect_launcher(draft).await`.
- Call `setup::save(original, draft).await` with the reviewed snapshot. It verifies the snapshot under lock, preserves unrelated fields and comments when editing, and returns the saved config. Use `route_changed` to invalidate installation results. `install::inspect` discovers the game and runtime. `install::check_files` performs four spot checks only.
- Existing settings stay in `$XDG_CONFIG_HOME/ffxiv-native-launcher/config.toml` (default `~/.config/ffxiv-native-launcher/config.toml`) or `%APPDATA%\ffxiv-native-launcher\config.toml`. Legacy TOML, GPUI appearance keys, public character IDs, and cache paths remain compatible. No migration runs at startup.

### Launch, authentication, and session events

1. Use `Session::blocks_play` with local busy and updater guards. Remember whether this is a Steam retry. Set `Session::StartingLauncher`, await `launch::prepare(config)`, then call `session.preflight(observation, retry)`. Stop if it returns false. Keep the returned route snapshot for this attempt.
2. For `launch::Play::External`, save `steam_attempt` for retries. `launcher.start()` emits `LaunchEvent::Failed` or `Started` followed by `Exited`. Pass the matching handoff and failure flag to `Session::launcher_exited`. Ignore stale exits. The worker reaps the child even if the receiver drops. `External::setup` opens tools or the installer without arming automatic closure.
3. For Linux `Play::Integrated`, call `integrated::start(config)`. Retain `SignIn.responses` and drain `SignIn.events`. Feed each protocol event into `Session::companion`. Validate account and six-digit OTP input with `Response::valid_account` and `valid_otp`. Echo the prompt ID using zeroizing buffers. Allow cancellation before work or while awaiting input. `PatchProgress::new` sanitizes fraction, remaining bytes, rate, and ETA. Use `Failure::message` for companion failures and `Session::disconnected` on transport errors. Clear `integrated_login` only on a copy for an explicit external retry.
4. Poll `game_process::observe(session.process())` at `session.interval()`. Ignore obsolete scans. Use `Session::observe` and `WindowPolicy::update` to drive close, minimize, and restore. Arm `game_started()` only on a confirmed Play start. Passive attachment, launcher exit, cancellation, and a failed Steam lease transfer must never trigger automatic closure.

`play_mode` and `build_command` produce the external route and `CommandSpec`. Keep programs, arguments, environment, and working directory separate. Steam uses the linked entry (`39210` full game or `312060` trial). `launch::open_steam` opens the library without sending another Play request. The blocking CLI `launch::quick_launch()` always hands off externally, including a saved integrated route. Preserve `--steam-bridge` and `steam_sign_in::hold_entry` in any executable installed as the Linux bridge.

The external launcher or [XIVLauncher.Core companion](integrated-sign-in.md) owns real credentials, keyring access, authentication, game patching, and game startup. The core coordinates the existing private protocol. The Steam bridge receives the library ID and, when supported, a process handle. Keep secrets, raw upstream responses, and command arguments out of logs. `report::LaunchReport::new(...).collect()` produces allowlisted diagnostics for the clipboard. There is no persistent account store or general-purpose file logger in the core.

### Updates, content, and images

- `update::Updater::for_gpui(offline)` detects the launcher package. Respect `automatic_update_checks`. Drain each accepted `start_check`, `start_download`, or `start_install` receiver into `Updater::apply` and render `state()` and `release()`. Confirm installation only in `State::Ready` with Play idle. `discard` drops the staged file. Only AppImage supports in-place replacement with SHA-256 verification, atomic exchange, backup, rollback, and shortcut repair. DEB, RPM, and Windows updates require manual action.
- Use `bulletin::fetch`, `lodestone::promotions`, `lodestone::thumbnails`, `lodestone::worlds`, and `worlds::WorldFeed` for validated public content and last-known status. Offline mode pauses public requests and launcher checks. Explicit Play may still contact game services.
- Run `lodestone::character::Service::run` or `run_with_images` on a worker and consume `Update<T>` concurrently. Waiting for the worker before draining a bounded queue can stall it. `artwork::load_custom` and Lodestone decoding return RGBA8 pixels. Use `Promotions::map_art` or the profile conversion callback for frontend resources. GPUI performs the BGRA swap.

## Build and verification

Run from the repository root. The verified toolchain was Rust and Cargo 1.100.0. See [platform dependencies](../README.md#requirements) for Linux development libraries, Vulkan, the file chooser portal, and the Windows SDK. Core builds require no GUI SDK.

```sh
cargo build --locked -p aethergate-core
cargo build --locked -p ffxiv-native-launcher
cargo build --locked --release
cargo tree --locked -p aethergate-core -e normal,build
cargo doc --locked -p aethergate-core --no-deps
cargo fmt --all --check
cargo clippy --locked --all-targets -- -D warnings
cargo test --locked
cargo test --locked --no-default-features
cargo test --locked --release
python3 .github/scripts/release.py check
python3 -B -m unittest discover -s .github/scripts
```

For a targeted run use `cargo test --locked -p aethergate-core` or `cargo test --locked -p ffxiv-native-launcher`. Reuse the `isolated` helper in [core_backend.rs](../crates/aethergate-core/tests/core_backend.rs) for route and config tests. It isolates home, config, and stub executables in child processes.

For Linux offline smoke testing, use a subshell to isolate the temporary directories. Close Setup after the first run, then close Home after the second.

```sh
(
    scratch=$(mktemp -d)
    export XDG_CONFIG_HOME="$scratch/config" XDG_CACHE_HOME="$scratch/cache" XDG_DATA_HOME="$scratch/data"
    cargo run --locked -p ffxiv-native-launcher -- --offline
    mkdir -p "$XDG_CONFIG_HOME/ffxiv-native-launcher"
    printf "edition = 'Windows'\n" > "$XDG_CONFIG_HOME/ffxiv-native-launcher/config.toml"
    cargo run --locked -p ffxiv-native-launcher -- --offline
)
```

### Recorded results

| Check | Before extraction at `1e11bcb` | After extraction at `33014c0` |
| --- | --- | --- |
| Linux workspace tests, debug | 96 passed, 2 ignored | 104 passed, 2 ignored |
| Linux workspace tests, release | No baseline recorded | 104 passed, 2 ignored |
| No default features | 25 passed | 92 passed, 2 ignored |
| Python release tests | 7 passed | 8 passed |
| Formatting, Clippy, debug builds | Passed | Passed |

The final 104 comprise 73 core unit tests, 19 backend integration tests, 8 GPUI unit tests, and 4 CLI tests. These counts overlap the backend-only run. Both profiles and release tooling passed again during handoff preparation. The release binary reports `Aethergate 0.5.0`.

- Core dependency inspection found no GPUI, Qt, or windowing stack. Rustdoc passed with warnings denied. Cargo still reports a future incompatibility in GPUI's transitive `proc-macro-error2 2.0.1`.
- The AppImage inherited-descriptor regression failed before the lock fix. The core unit suite subsequently passed 40 consecutive runs. Desktop entry validation and an isolated workspace version bump also passed.
- Debug and release GPUI opened Setup and Home offline under virtual KWin on Wayland and X11 via XWayland. Checks covered window identity and startup. Windows MSVC cross-target Clippy passed with Clang and Wine headers. LLVM compiled the resource separately. Native Windows execution remains unverified.
- The two opt-in tests `live_fetch` and `live_appimage_download` were skipped. Stub processes and socket fixtures cover launch, OTP, patch events, and failure paths. They do not establish live login, patch installation, or game compatibility.

## Remaining work

- [ ] **Finish GPUI integration review.** Startup reads and ordinary preference saves remain synchronous. If moved to workers, preserve save order, failure feedback, and character navigation that depends on successful persistence. Keep focus, prompts, timers, and stale-result checks in the frontend.
- [ ] **Protect multiple writers.** Ordinary `LauncherConfig::save` locks and atomically replaces valid settings, but a stale snapshot can overwrite another writer's edits. Introduce checked saves or a merge policy and test competing instances. Keep new UI preferences and geometry separate. The companion's exclusive session lock covers integrated sessions only. Test simultaneous external Play, setup, and update attempts.
- [ ] **Add the Qt frontend separately.** Evaluate CXX-Qt compatibility with Qt 6 and the existing Rust toolchain. First exercise startup, offline content, and stubbed Play through a minimal bridge. Add `apps/qml` as an explicit member once buildable. Keep Qt dependencies local and GPUI independently buildable. Verify feature parity, responsive layouts, high DPI, fractional scaling, Wayland, X11, and accessibility before promoting QML beyond experimental status.
- [ ] **Separate package and update identities before distribution.** Add distinct executable names, package markers, desktop IDs, shortcuts, and release assets. Parameterize package detection, update selection, shortcut repair, and Steam bridge installation. Test rejection of cross-frontend updates and coexistence with existing GPUI installs.
- [ ] **Extend CI and validate real systems.** Keep one version and release, with independent jobs and required artifacts for each shipping frontend. Exercise native Windows startup, portal Browse, Steam/XLM, Wine, the real keyring and OTP, actual patching, game exit and window policy, and packaged update and rollback on disposable installs. Push, tagging, and publication require separate authorization.

## Release and file inventory

Release preparation reads `[workspace.package].version`, requires explicit member paths with inherited versions, and updates the corresponding local lock entries. Preserve third-party resolutions. Linux and Windows packaging currently build the same candidate. The [publish workflow](../.github/workflows/publish-release.yml) gates publication on validation and both platform jobs. The [asset list](../.github/scripts/publish.sh) expects the legacy AppImage, DEB, RPM, Windows executable, and `SHA256SUMS`. No QML artifacts are produced.

The inventory below covers all 68 changed paths in the implementation, counting a rename once. It excludes this handoff. Reproduce the exact old and new names with `git diff --name-status --find-renames 1e11bcb 33014c0`. Paths in each row are relative to its directory.

Moves retain the old root-relative suffix under the new package directory unless the source is shown. The old `src/core.rs` was split between `command.rs` and the new `config.rs`. The new library entry point replaces `src/lib.rs`. Assets, packaging templates, companion patches, and vendored sources stayed in place.

| Directory | Change | Files |
| --- | --- | --- |
| `.` | edit | `AGENTS.md`, `Cargo.lock`, `Cargo.toml`, `README.md` |
| `.github/actions/linux-packages` | edit | `action.yml` |
| `.github/scripts` | edit | `release.py`, `test_release.py` |
| `.github/workflows` | edit | `windows-package.yml` |
| `apps/gpui` | add | `Cargo.toml` |
| `apps/gpui` | move + edit | `build.rs` |
| `apps/gpui/src` | move + edit | `artwork.rs`, `main.rs`, `theme.rs`, `ui.rs` |
| `apps/gpui/src` | move | `cli.rs`, `sign_in.rs` |
| `apps/gpui/src/ui` | move + edit | `character.rs`, `header.rs`, `home.rs`, `setup.rs`, `setup_windows.rs`, `updates.rs` |
| `apps/gpui/src/ui` | move | `launch.rs`, `news.rs` |
| `apps/gpui/src/ui/character` | move | `discovery.rs`, `profile.rs` |
| `apps/gpui/tests` | move + edit | `cli.rs` |
| `apps/qml` | add | `README.md` |
| `crates/aethergate-core` | add | `Cargo.toml` |
| `crates/aethergate-core/src` | add | `artwork.rs`, `config.rs`, `launch.rs`, `lib.rs`, `setup.rs` |
| `crates/aethergate-core/src` | move | `bulletin.rs`, `files.rs`, `game_process.rs`, `worlds.rs` |
| `crates/aethergate-core/src` | move + edit from `src/core.rs` | `command.rs` |
| `crates/aethergate-core/src` | move + edit | `install.rs`, `integrated.rs`, `lodestone.rs`, `report.rs`, `session.rs`, `steam_sign_in.rs`, `update.rs` |
| `crates/aethergate-core/src/command` | move + edit from `src/core/windows.rs` | `windows.rs` |
| `crates/aethergate-core/src/game_process` | move | `linux.rs`, `windows.rs` |
| `crates/aethergate-core/src/integrated` | move + edit | `protocol.rs` |
| `crates/aethergate-core/src/integrated` | add | `sign_in.rs` |
| `crates/aethergate-core/src/lodestone` | move | `character.rs` |
| `crates/aethergate-core/src/lodestone/character` | move + edit | `client.rs` |
| `crates/aethergate-core/src/lodestone/character` | move | `parse.rs`, `tests.rs` |
| `crates/aethergate-core/src/setup` | move + edit | `companion.rs`, `skip.rs` |
| `crates/aethergate-core/src/setup` | move + edit from `src/setup.rs` | `linux.rs` |
| `crates/aethergate-core/src/update` | move + edit | `desktop.rs` |
| `crates/aethergate-core/src/update` | add | `updater.rs` |
| `crates/aethergate-core/src/update/tests` | move + edit | `desktop_integration.rs` |
| `crates/aethergate-core/tests` | move + edit | `core_backend.rs` |
| `crates/aethergate-core/tests/fixtures/lodestone` | move | `history.html`, `jobs.html`, `profile.html`, `tooltip.html` |
| `docs` | add | `shared-core.md` |
| `src` | delete | `lib.rs` |
