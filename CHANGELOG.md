# Changelog

Aethergate follows Semantic Versioning. Public changes are grouped by release.

## [1.2.0] - 2027-01-02

Aethergate 1.2.0 shows patch notes in the launcher, so you no longer need a browser to read them. Your settings carry over.

### Added

- **Patch notes open in the launcher.** Select a patch to read its notes in place, and a section to open just that part, with its pictures and tables. Notes that you have opened also work offline, and each patch still has a link to its page on the Lodestone.

### Changed

- Headlines about a listed patch and the patch under **Manage Game** open in Patch Notes instead of the browser.

**Full changelog:** [v1.1.0...v1.2.0](https://github.com/Sirphh/Final-Fantasy-14-Launcher/compare/v1.1.0...v1.2.0)

## [1.1.0] - 2027-01-01

Aethergate 1.1.0 replaces the colored themes with artwork. The hue those themes put over everything didn't look all that good, so now you pick a picture and the launcher takes its accent color from it. Your settings carry over.

### Added

- **Seven pictures for Home:** Dawntrail, the Crystarium, Pictomancer, Coerthas, Old Sharlayan, Mare Lamentorum and Kugane. Choose one with the dots on Home or under **Settings → Home artwork**, or let them rotate.
- **An accent color that follows the artwork.** Play, links, the active tab, selected options and the keyboard focus match the picture on screen, on every page. Your own picture gets a matching color too.

### Changed

- The Dark theme is a neutral dark gray instead of blue, and Play is a flat button in the accent color.
- **Theme default** shows Dawntrail in every theme, and themes no longer tint the artwork.

### Fixed

- The Qt interface draws the edges of wide boxes more precisely.

### Removed

- The themes Deep Blue, Emerald Green, Vibrant Orange, Amethyst and Crimson. If you use one of them, Aethergate opens in Dark. Light and OLED Black are still there.
- The Endwalker and Shadowbringers key art. If you chose one of them, you see Old Sharlayan or the Crystarium instead.

**Going back to 1.0.1:** it can't read settings that name one of the new pictures. Choose Dawntrail before you downgrade.

**Full changelog:** [v1.0.1...v1.1.0](https://github.com/Sirphh/Final-Fantasy-14-Launcher/compare/v1.0.1...v1.1.0)

## [1.0.1] - 2027-01-01

Aethergate 1.0.1 is smaller, uses less memory and fixes security and reliability problems. Your settings carry over.

**If you use integrated sign-in on Linux:** some fixes are in the companion, which Aethergate doesn't include. Build it again from this version and choose its publish folder in the setup wizard. Your current companion keeps working without them.

### Added

- **Cancel** stops a game update. A patch that is already being installed finishes first. This needs a new companion.
- **Cancel download** stops a launcher update, and an interrupted download continues where it stopped.
- A dot next to **Settings** in the standard interface shows that a new version is waiting.

### Changed

- The AppImage is about 41 MB instead of 56 MB, and the DEB and RPM are about 40% smaller.
- Aethergate uses less memory, and downloads about 0.3 MB instead of 2.9 MB at most starts.
- News no longer needs `curl` on Linux.

### Fixed

- Slow launcher downloads no longer fail after 15 minutes.
- The standard interface opens on systems without its usual fonts.
- A new companion exits after a game update, and updates recover after a full disk.
- A failed refresh no longer empties events and patch notes.
- Saving settings keeps a link to a file in another folder.
- The Qt interface checks a chosen program before saving it, and matches the standard interface in more places.

### Security

- The Qt interface accepts a chosen file only from the desktop portal. Before, another program could have answered in its place.
- Signing out removes the password from every place where XIVLauncher.Core keeps it. This needs a new companion.
- A new companion no longer shows the secret of its downloader to other local users.
- Folders that the launcher creates are private to you.

**Full changelog:** [v1.0.0...v1.0.1](https://github.com/Sirphh/Final-Fantasy-14-Launcher/compare/v1.0.0...v1.0.1)

## [1.0.0] - 2026-12-31

Aethergate 1.0.0 has a new look, an adjustable interface size and a way to sign out. On Linux it also comes with a second, experimental interface built with Qt. Your settings carry over, and Aethergate opens in the standard interface until you choose the other one.

### Added

- **Interface size.** Shrink everything down to 70% with a sliding bar in **Settings → Appearance**.
- **Sign out.** Choose **Sign out…** in the account menu to change accounts, and **Stay signed in** to save the new login. Both need integrated sign-in on Linux and a companion built from this version. Update it in the setup wizard. With an older companion, Aethergate asks for your account each time, but the saved password stays.
- **Qt interface (experimental, Linux only).** Choose it under **Settings → Appearance → Interface**. It has the same pages and uses the same settings and login. The AppImage includes Qt, and the DEB and RPM install it from your distribution. If it can't start, Aethergate opens the standard interface. It has started the game through native Steam, but not every kind of account and launcher has been tried with it. If something goes wrong, switch back in the same place.
- **Session log.** The Qt interface has an **Activity** page under **Settings → General**.

### Changed

- **Home** shows the expansion artwork across the window, with Play, the newest headlines and current events on top. It adapts to wide, half-screen and small windows.
- **All pages** share one header with the artwork behind it.
- **News** shows stories as a grid of cards, and **Settings** is arranged in slim columns.
- The AppImage is about 56 MB instead of 18 MB, because it contains Qt.

### Fixed

- Two open launchers can no longer start the game twice or overwrite each other's settings.
- The setup wizard accepts companions built as documented and can update an installed one.
- Closing the window on X11 no longer risks a crash.
- An empty or relative `XDG_CONFIG_HOME` no longer changes where settings are stored.
- Long text in the setup wizard and in tooltips stays inside its box.

### Security

- Update `serde_json`, `zbus` and `zvariant` to versions with published security fixes.

**Full changelog:** [v0.5.0...v1.0.0](https://github.com/Sirphh/Final-Fantasy-14-Launcher/compare/v0.5.0...v1.0.0)

## [0.6.0-beta.1] - 2026-12-31

Aethergate has a new look, an adjustable interface size and a way to sign out. On Linux it also comes with a second, experimental interface built with Qt.

**This is a test release.** Signing in, patching and starting the game have not been tried with a real account in the Qt interface yet. If something goes wrong there, switch back under **Settings → Appearance → Interface**.

### Added

- **Interface size.** Shrink everything down to 70% with a sliding bar in **Settings → Appearance**.
- **Sign out.** Choose **Sign out…** in the account menu to change accounts, and **Stay signed in** to save the new login. Both need integrated sign-in on Linux and a companion built from this version. Update it in the setup wizard. With an older companion, Aethergate asks for your account each time, but the saved password stays.
- **Qt interface (experimental, Linux only).** Choose it under **Settings → Appearance → Interface**. It has the same pages and uses the same settings and login. The AppImage includes Qt, and the DEB and RPM install it from your distribution. If it can't start, Aethergate opens the standard interface.
- **Session log.** The Qt interface has an **Activity** page under **Settings → General**.

### Changed

- **Home** shows the expansion artwork across the window, with Play, the newest headlines and current events on top. It adapts to wide, half-screen and small windows.
- **All pages** share one header with the artwork behind it.
- **News** shows stories as a grid of cards, and **Settings** is arranged in slim columns.
- The AppImage is about 56 MB instead of 18 MB, because it contains Qt.

### Fixed

- Two open launchers can no longer start the game twice or overwrite each other's settings.
- The setup wizard accepts companions built as documented and can update an installed one.
- Closing the window on X11 no longer risks a crash.
- An empty or relative `XDG_CONFIG_HOME` no longer changes where settings are stored.
- Long text in the setup wizard and in tooltips stays inside its box.

### Security

- Update `serde_json`, `zbus` and `zvariant` to versions with published security fixes.

**Full changelog:** [v0.5.0...v0.6.0-beta.1](https://github.com/Sirphh/Final-Fantasy-14-Launcher/compare/v0.5.0...v0.6.0-beta.1)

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
