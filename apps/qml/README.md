# Aethergate for Qt Quick

This is `aethergate-qml`, the **experimental** Qt interface of Aethergate. It
links [`aethergate-core`](../../docs/shared-core.md) directly. Cargo builds its
Rust adapter, CXX-Qt bindings, small C++ host, Qt Quick pages and bundled images
together. It comes [in the same package](../../docs/packaging.md) as the standard
GPUI interface, and the player
[switches between them](../../docs/shared-core.md#switching-interfaces) in Settings.

Both have the same pages, look and **Interface size** setting. The sizes and colors
are in [Home screen design](../../docs/home-design.md). When one interface changes,
change the other as well. Only this one has an **Activity** page with a log of the
session, under **Settings → General**.

## Build and run

Use a current stable Rust toolchain with edition 2024 support, a C++17 compiler
compatible with the Qt SDK, and Qt 6 development tools. Qt 6.4 is the oldest
supported version. CI tests it and Fedora's current Qt. The verified range is
Qt 6.4.2 to 6.12.1 with Rust 1.100.0 and CXX-Qt 0.10.0 on x86-64 Linux.
See [what to avoid with Qt 6.4](#working-with-qt-64).

Install Qt Base and Qt Declarative, including `qmake6`, `moc`, `rcc`, Quick,
QML and Quick Controls 2. The runtime needs the QtQuick, Window, Layouts,
Controls (Basic), Templates and Dialogs QML modules, PNG and JPEG support,
and a platform plugin. On Linux install the Wayland and XCB plugins for
their respective sessions. Distributions that split QML imports into separate
packages require those runtime packages even when the compiler finds Qt.
On Debian and Ubuntu this covers the build, the application and its tests.

```sh
sudo apt install qt6-base-dev qt6-declarative-dev qt6-wayland \
  qml6-module-qt-labs-folderlistmodel qml6-module-qtqml-workerscript \
  qml6-module-qtquick qml6-module-qtquick-controls qml6-module-qtquick-dialogs \
  qml6-module-qtquick-layouts qml6-module-qtquick-templates \
  qml6-module-qtquick-window qml6-module-qttest
```

**Browse…** asks the desktop portal for the desktop's own file chooser, like the
standard interface. Without a portal, Qt draws one in the window, which needs
`Qt.labs.folderlistmodel`.

Run from the workspace root.

```sh
qmake6 -query QT_VERSION
cargo build --locked -p aethergate-qml
cargo run --locked -p aethergate-qml -- --offline
```

This opens the Qt interface directly. Players reach it through the standard
program, which waits for it and takes over if it fails. Build both to try that.

```sh
cargo build --locked && cargo build --locked -p aethergate-qml
target/debug/ffxiv-native-launcher --offline --interface qt
```

If several SDKs are present, set `QT_VERSION_MAJOR=6` or set `QMAKE` to the
absolute path of the intended Qt 6 qmake. On Windows use matching Qt and
Rust compiler ABIs and put the SDK's bin directory on PATH. The build embeds
the Aethergate resources. It still needs Qt shared libraries, plugins and
QML imports on the target system.

Qt selects the display backend from the session. To exercise one explicitly,
use the corresponding command in a session with that display available.

```sh
QT_QPA_PLATFORM=wayland target/debug/aethergate-qml --offline
QT_QPA_PLATFORM=xcb target/debug/aethergate-qml --offline
```

Qt uses logical pixels and passes fractional display scales through unchanged.
On Linux the header doubles as the title bar. Tab and Shift+Tab
move focus, and Space or Enter activates the focused control. `Ctrl+Return` starts Play, `Ctrl+,` opens Settings, and `Ctrl+Q` closes
the launcher. Escape backs out of a page or dismisses the active prompt
when cancellation is available.

### Working with Qt 6.4

The AppImage contains Qt 6.4.2, and Debian 12 and Ubuntu 24.04 install it. Test
changes with that version, not only with your system's Qt.

- Avoid APIs from later versions. `qmllint` accepts them, and the window then doesn't
  open. Examples are `FontInfo`, `MultiEffect`, different radii for the corners of a
  `Rectangle`, and calling `click()` on a button.
- A `Loader` can't create a `Component` from a file with
  `pragma ComponentBehavior: Bound`. Show an item in one place or the other, or give
  it another parent. [CharacterProfile.qml](ui/CharacterProfile.qml) does the latter.
- A cast to an inline component, such as `item as Row`, gives `null`. Put the
  component in its own file.
- Layouts forget some changes, for example when a window gets much narrower at once.
  [host.cpp](src/host.cpp) arranges them once more before each frame, so pages need
  nothing special. The `resized_pages` test fails without that.
- A `ScrollView` keeps the scroll bars of its style when a page brings its own. Those
  only follow a view that is created after them. The mouse wheel moves pages much
  farther than with later versions. [PageScroll.qml](ui/PageScroll.qml) takes care of
  all three. Give it helpers as properties, because its first child creates the view.

### Sharp and complete at every size

Windows and the interface size can have any value, so most lengths end within a pixel.
The `every_page_at_every_size` test reports blurred edges and shortened texts.

- Outlines, thin lines, icons and letters between two pixels are blurred.
  [align.cpp](src/align.cpp) moves them onto whole pixels before each frame, so pages
  need nothing special. Panels that hold many things should still have whole sizes from
  `App.frame.whole()`, or everything inside gets stretched along with them.
- A text with `elide` is shortened as soon as it lacks a fraction of a pixel. Round the
  room for it up. Layouts round `Layout.maximumWidth` down.

## Modes and player data

- Omit flags for public Lodestone content and the saved update policy.
- `--offline` uses cached headlines, patch notes and saved profiles. It
  disables public refreshes and launcher update checks. Explicit Play and
  external links can still access the network.
- `--layout-drafts` enables the Home layout selector for this session and
  works with `--offline`.
- `--launch` waits for the saved external launcher and reports a failed
  handoff without opening a window. `--help` and `--version` also work
  without a display. The Linux XLM hook uses `--steam-bridge` internally, and
  the standard program adds `--supervised`.

Both interfaces share preferences, setup state, public caches and the companion's
saved login. On Linux, use a temporary configuration and cache for exploratory UI
testing.

```sh
scratch=$(mktemp -d)
XDG_CONFIG_HOME="$scratch/config" XDG_CACHE_HOME="$scratch/cache" \
  XDG_DATA_HOME="$scratch/data" target/debug/aethergate-qml --offline
```

This redirects launcher writes. It still allows discovery of real games,
Steam and Wine installations. Use the automated tests below for isolated
Play and installer fixtures. Two windows can be open together. Only one can
start the game at a time, and checked saves detect settings conflicts. See
[coordination between launchers](../../docs/shared-core.md#coordination-between-launchers).

## What owns each operation

| Area | Implementation |
| --- | --- |
| Startup and settings | The Rust model reads the shared startup snapshot. It validates paths and queues checked writes in click order. A failed edit keeps the committed value. Setup saves a separately reviewed draft. |
| Play and setup | The shared controller handles launch preflight, Steam retry, external fallback, child events, process observation, session timing and close or minimize policy. Setup uses the shared detection, recommendation, installer and file-check APIs. The four-file spot check is read-only. |
| Sign-in and patches | The [Linux companion](../../docs/integrated-sign-in.md) owns login, keyring access, patching and downloads. QML presents account and OTP prompts, cancellation, stage, rate, bytes remaining and ETA, and asks before [signing out](../../docs/integrated-sign-in.md#saved-login). External routes handle their own login and patch UI. |
| Activity | The in-memory log keeps up to 100 fixed session and operation labels. Copy launch report uses the core's allowlisted diagnostics. Neither action uploads data. |
| Home and public content | The seven pictures and three themes of the standard interface are bundled. The accent color follows the picture on screen. The core decodes custom pictures, computes their accent and decodes public images. Qt receives local image handles. News, patch notes, worlds, pins and character profiles use the shared services and caches. |
| Updates | The shared updater checks at startup when enabled and on request. It exposes release notes and package actions. AppImage replacement requires a verified download and explicit confirmation. An update [replaces both interfaces](../../docs/packaging.md#updater-contract). |

The [CXX-Qt bridge](src/bridge.rs) publishes five read-only, independently
notified JSON sections on one QObject. The list of built-in pictures comes from
an invokable method, because it never changes. QML sends actions and local URLs
through invokable methods too. A separate submission method passes transient
credentials into zeroizing Rust buffers. They are never part of the published
state, history, settings, command line or report. The fields clear on submission
and dismissal. Qt does not guarantee erasure of every temporary string.

Each receiver has one Rust consumer. Workers post results to the QObject's
owning thread, which processes events in order and coalesces property updates.
The [Qt host](src/host.cpp) applies high-DPI policy, runs the event loop and
provides the clipboard and asynchronous image provider. [paint.cpp](src/paint.cpp)
draws pictures with round corners, [align.cpp](src/align.cpp) keeps edges sharp, and
[chooser.cpp](src/chooser.cpp) talks to the desktop portal.
The presentation lives in [ui](ui/).
[Main.qml](ui/Main.qml) scales all of it by the interface size, and
[Geometry.qml](ui/Geometry.qml) has the formulas for Home and the header. Keep [tooling metadata](tooling/Aethergate/Native/backend.qmltypes)
in sync with the public QObject interface.

## Automated checks

```sh
cargo test --locked -p aethergate-qml
cargo clippy --locked -p aethergate-qml --all-targets -- -D warnings
cargo fmt --all --check
qmllint -W 0 -I apps/qml/tooling -i apps/qml/ui/qmldir apps/qml/ui/*.qml
cargo test --locked --workspace
```

`bash .github/scripts/check.sh qml` runs the QML suite used by CI. Use
`qmllint` from Qt 6.8 or later. Use the Qt SDK's copy if the tool is outside PATH. On Linux the UI tests
start isolated processes with temporary homes, cached fixtures, private
sockets and stub launchers. They also open every page at several window and
interface sizes and look for missing, cut off or shortened text.
The default offscreen tests use Qt's software renderer. To repeat them on an actual display, choose the platform and
optionally a directory for captures.

```sh
AETHERGATE_TEST_PLATFORM=wayland QT_SCALE_FACTOR=1.25 \
  AETHERGATE_TEST_SHOTS="$(mktemp -d)" \
  cargo test --locked -p aethergate-qml --bin aethergate-qml ui_test:: -- --test-threads=1
```

Use `AETHERGATE_TEST_PLATFORM=xcb` for X11. Native tests use the normal Qt
scene graph unless a renderer is selected in the environment.

The optional live test contacts the NA Lodestone and GitHub releases,
uses a temporary configuration to pin and locate a world, and opens the
online pages. It never installs an update or starts a game.

```sh
cargo test --locked -p aethergate-qml live_public_content -- --ignored --nocapture
```

## Manual verification before distribution

- Check physical Wayland and Xorg desktops, mixed-DPI monitor moves, GPU
  animation pacing, keyboard navigation, the portal chooser and clipboard.
- On GNOME, KDE Plasma and a tiling desktop, move, resize, snap, maximize and
  minimize the window with Aethergate's own title bar.
- Exercise native and Flatpak Steam, both library IDs, Proton, XLCore [XLM],
  the real hook and Steam session transfer, including retry after timeout.
- With a disposable prefix, run the official installer and confirm boot
  discovery, game detection, minimize, restore and close-on-start.
- With an authorized account, verify companion installation and consent,
  keyring reuse, MFA, cancellation, a real patch and recovery from a failed
  login. Check game exit and reattachment to an already running game.
- Sign out with a real keyring, sign in with another account and use
  **Stay signed in**. Confirm the result in the XIVLauncher.Core window.
- Check public content refresh, profile discovery, private profiles and
  offline fallback with real cached data.
- Build on native Windows and check Steam, Square Enix and XIVLauncher,
  window actions, file dialogs and the matching executable update flow.
- After the first release with this interface, verify a complete check, download,
  checksum failure, discard, AppImage replacement, backup and shortcut
  repair from within it on a disposable installation. Then switch interfaces.
