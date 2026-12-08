# Changelog

Aethergate follows Semantic Versioning. Public changes are grouped by release.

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
