# Aethergate Qt Quick implementation

This is the record of the work on `feat/qml`, based on `82736d7`. It left the
shipping GPUI, updater defaults, config schema, packaging and CI intact.

- [x] Audit shared API ownership and GPUI flows. Check CXX-Qt 0.10 on Qt 6.12
  with a Rust 2024 probe including a QObject property, threading and QML engine.
- [x] Add an explicit independent Cargo package and Qt resource bundle.
- [x] Coordinate an additive QML updater and Linux bridge identity with cross-package tests.
- [x] Wire checked saves, setup, companion approval, diagnostics and installation checks.
- [x] Drive external and integrated Play, Steam retry, MFA, patch and session/window events.
- [x] Present native layouts, existing themes, validated custom art and all runtime settings.
- [x] Integrate public content, pinned worlds, character manager and offline caches.
- [x] Verify QML and backend builds, formatting, Clippy, tests and release validation.
- [x] Exercise Qt rendering and interactions in isolated native sessions at multiple scales.
- [x] Audit each GPUI page against its QML counterpart and close the gaps found.
- [x] Record results and the remaining real-account, installation and platform checks.

## Verification record

- The Rust 2024 compatibility probe demonstrated the QObject property,
  queued delivery and Qt engine on this SDK before integration. The app
  uses CXX-Qt 0.10.0 with Qt 6.12.1. Cargo's QML dependency tree contains
  no GPUI packages. The default members still build without Qt.
- Linux debug builds passed for core, GPUI and QML. The optimized QML
  executable reported the shared version and loaded its embedded setup
  and layout-draft pages offscreen at 150% from an empty working directory.
- The default tests passed 118 cases and the no-default-features run passed 106. Explicit
  workspace testing passed 128, including 10 QML tests, with three opt-in
  network tests skipped. These totals overlap.
- The live headline and QML public-service tests passed separately. The
  Qt view received 14 headlines, four regions, six patch notes and a
  current-version response. The remaining opt-in test downloads the
  published GPUI AppImage and was left out.
- Formatting, Clippy with warnings denied, zero-warning QML lint, release
  version validation and eight release-tool tests passed. Cargo reports
  an existing future compatibility notice for `proc-macro-error2` 2.0.1.
- Five UI scenarios passed offscreen at 100% and in virtual KWin on
  Wayland and X11 via XWayland at 125%. Native runs used the Qt OpenGL
  scene graph with Mesa llvmpipe. The isolated desktop lacked a registered
  portal entry and accessibility service. The tests supplied file URLs
  directly to the bridge.
- Temporary fixtures exercised first run, companion review, cancellation
  and installation, sign-in fields and MFA, patch metrics, session exit,
  automatic close, minimize and restore, failed sign-in and external fallback,
  Wine installer paths, file checks, checked saves and offline content.
  CLI tests exercised both Steam entries and a private bridge socket.
- The page audit added Enter activation, return to a maximized window,
  whole portrait artwork, GPUI's expansion framing, a news retry on Home,
  the trial installer, setup downloads, the companion guide, XLM hook
  guidance, and the Steam edition switch and latest patch in Manage game.
  Scenarios cover all of these except the links that only appear when
  Steam, Wine or XIVLauncher is missing.

See the [manual verification list](README.md#manual-verification-before-distribution)
for physical desktops, live accounts, actual games and native Windows.

Two things in this record have changed since. The separate QML identity became
[one package for both interfaces](../../docs/packaging.md), and the pages got the
[look of the standard interface](../../docs/multi-frontend-migration.md#the-new-look-in-qt).
