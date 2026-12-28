# Aethergate Qt Quick implementation

Work is on `feat/qml`, based on `82736d7`. Keep the shipping GPUI, updater
defaults, config schema, packaging and CI intact.

- [x] Audit shared API ownership and GPUI flows. Check CXX-Qt 0.10 on Qt 6.12
  with a Rust 2024 probe including a QObject property, threading and QML engine.
- [ ] Add an explicit independent Cargo package and Qt resource bundle.
- [ ] Coordinate an additive QML updater and Linux bridge identity with cross-package tests.
- [ ] Wire checked saves, setup, companion approval, diagnostics and installation checks.
- [ ] Drive external and integrated Play, Steam retry, MFA, patch and session/window events.
- [ ] Present native layouts, existing themes, validated custom art and all runtime settings.
- [ ] Integrate public content, pinned worlds, character manager and offline caches.
- [ ] Verify QML and backend builds, formatting, Clippy, tests and release validation.
- [ ] Exercise Qt rendering and interactions in isolated native sessions at multiple scales.
- [ ] Record results and the remaining real-account, installation and platform checks.
