# Changelog

Aethergate follows Semantic Versioning. Public changes are grouped by release.

## [0.5.0] - 2026-12-27

**Windows x64** is now available alongside the Linux packages. Download the standalone `.exe`, then choose your account edition in Setup. Windows uses your installed launcher for sign-in, MFA and patching. The executable is unsigned. Verify it against `SHA256SUMS` before running it.

Every release now builds and verifies the Windows executable and Linux packages from the same commit.

### Added

- Add a native Windows x64 launcher for Steam, Square Enix and XIVLauncher

**Full changelog:** [v0.4.0...v0.5.0](https://github.com/Sirphh/Final-Fantasy-14-Launcher/compare/v0.4.0...v0.5.0)

## [0.4.0] - 2026-12-26

Home now puts Play, sign-in and patch progress beside an expansion carousel and Lodestone headlines. Use the top bar to open News or Patch Notes, including saved entries when offline. On Wayland, you can drag the artwork to move the window and click the tabs to switch pages.

Choose your Steam or Square Enix Windows edition from the account menu. Manage Game shows the detected build and runtime. Integrity Check reads the build marker and selected file headers without modifying your installation.

### Added

- Redesign Home with a dedicated launch panel, featured events and a Patch Notes tab

### Changed

- Pin one Lodestone world on Home with last-known status and direct navigation
- Copy allowlisted launch diagnostics without modifying shortcuts or settings
- Show Steam entry and installation checks beside Play
- Wait for a confirmed FFXIV process after external Steam Play

**Full changelog:** [v0.3.2...v0.4.0](https://github.com/Sirphh/Final-Fantasy-14-Launcher/compare/v0.3.2...v0.4.0)

## [0.3.2] - 2026-12-16

### Added

- Add public Lodestone character profiles

### Changed

- Close Aethergate on confirmed game start by default
- Track game sessions and prevent duplicate launches

**Full changelog:** [v0.3.1...v0.3.2](https://github.com/Sirphh/Final-Fantasy-14-Launcher/compare/v0.3.1...v0.3.2)

## [Unreleased]

### Added

- Native **Character** tab with public Lodestone search, ID and profile URL previews, saved characters, primary selection and an optional Home preview.
- Responsive profiles with official portraits and icons, job levels, equipped items and database links, and expandable public achievements with category filters.
- Local character snapshots and image caching for offline viewing, manual refresh, and distinct private, unavailable and cached states.

## [0.3.1] - 2026-12-08

### Changed

- Simplify edition selection in account setup
- Improve release changelog generation

**Full changelog:** [v0.3.0...v0.3.1](https://github.com/Sirphh/Final-Fantasy-14-Launcher/compare/v0.3.0...v0.3.1)

## [0.3.0] - 2026-12-07

### Added

- Guided first-run setup wizard with runtime detection, companion protocol verification, and Steam XLM bridge/hook installation.
- In-app Aethergate update checking and SHA-256-verified AppImage downloads and replacement (plus DEB/RPM update instructions).
- Eight launcher themes (Dark, Light, OLED Black, Deep Blue, Emerald Green, Vibrant Orange, Amethyst, and Crimson) with theme-default and custom PNG/JPEG Home artwork.
- Automated semantic versioning, Linux package verification (AppImage, DEB, RPM), CI checks, and release publishing workflows.

### Changed

- Responsive Home controls and compact sign-in layout behavior across window sizes.

### Fixed

- Preserved buffered terminal events when integrated sign-in cancellation races with companion socket closure.
- Eliminated a split-write `BrokenPipe` socket race condition and improved boundary test coverage for oversized companion messages.

**Full changelog:** [v0.2.1...v0.3.0](https://github.com/Sirphh/Final-Fantasy-14-Launcher/compare/v0.2.1...v0.3.0)

## [0.2.1]

### Added

- None.

### Changed

- None.

### Fixed

- None.

### Security

- Hardened integrated sign-in and artwork downloads.

### Removed

- None.
