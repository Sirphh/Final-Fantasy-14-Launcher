# Aethergate

A native Linux front end for **FINAL FANTASY XIV**, written in Rust with [GPUI](https://gpui.rs/). The left panel holds Play, integrated sign-in, and patch progress alongside full-height expansion artwork. Open **News & updates** on Home for Lodestone headlines and features, world status, and local installation details.

![Aethergate on Linux in offline mode](docs/home.png)

## Start

Download the x86-64 package for your Linux distribution from [GitHub Releases](https://github.com/Sirphh/Final-Fantasy-14-Launcher/releases). In your download directory, replace `<version>` with the version in the filename.

| Format | Install or run |
| --- | --- |
| **AppImage** | Run `chmod +x Aethergate-<version>-x86_64.AppImage`, then `./Aethergate-<version>-x86_64.AppImage`. On a system without FUSE, prefix the second command with `APPIMAGE_EXTRACT_AND_RUN=1`. |
| **Debian / Ubuntu** | Run `sudo apt install ./aethergate_<version>-1_amd64.deb`, then open **Aethergate** from the desktop menu. |
| **Fedora** | Run `sudo dnf install ./aethergate-<version>-1.x86_64.rpm`, then open **Aethergate** from the desktop menu. |

The AppImage uses the host’s Vulkan, Wayland or X11, fonts and font configuration, and XKB keyboard layout data. The `SHA256SUMS` release asset contains the SHA-256 hash for each package.

To build from source, run:

```sh
cargo build --locked --release
./target/release/ffxiv-native-launcher
```

Pick the edition **your account owns**, not the store you would like to use. Steam and Square Enix Windows licenses are not interchangeable.

| Edition | First-time setup |
| --- | --- |
| **Steam** | Install FFXIV in Steam and enable Proton for the game. Choose **Steam** on Home. In **Config → Steam library entry**, select **Full Game** (`39210`) or **Free Trial** (`312060`). Press **Play**. The native Steam client is preferred; an installed Steam Flatpak also works. |
| **Square Enix Windows** | Open **Config → Official download** to get [`ffxivsetup.exe` from Square Enix](https://na.finalfantasyxiv.com/windows/download/). Select the Wine prefix you want to use, browse to the downloaded file under **Website installer**, then choose **Run installer**. After installation, select **Windows → Play** on Home. Aethergate looks for `boot/ffxivboot.exe` or `boot/ffxivboot64.exe` under the standard install folders inside that prefix. For a custom install, choose the file under **Installed boot executable**. If already installed, skip the installer. |
| **Optional: skip the Windows launcher UI** | Follow the [XIVLauncher Linux guide](https://goatcorp.github.io/faq/steamdeck.html), then choose **Config → External XIVLauncher.Core**. For a Windows account, Aethergate opens your separately installed `xivlauncher-core`, `xivlauncher`, or `dev.goats.xivlauncher` Flatpak. Configure the game path there. For a Steam account, first set **Properties → Compatibility → XLCore [XLM]** in Steam. Aethergate starts the actual Steam library entry; it does not install XLM or change your Steam settings. |

Aethergate itself runs natively; **the game does not**. In official mode Steam/Proton or Wine starts Square Enix's launcher, which handles login, MFA, patching, and the game. In XIVLauncher.Core mode the external engine performs those jobs. No game files, compatibility tools, account data, or Square Enix executables are bundled. Runtime compatibility depends on the selected runner and the current game launcher.

For account prompts and update progress inside Aethergate, choose **Config → Integrated sign-in** after installing the compatible companion. Native Steam also needs the Aethergate hook for XLCore [XLM]. [Build and setup](docs/integrated-sign-in.md)

[View the configuration screen](docs/settings.png)

## Shortcuts

```sh
./target/release/ffxiv-native-launcher --launch   # saved route, no GPUI window or public feed requests
./target/release/ffxiv-native-launcher --offline  # native UI with Lodestone feeds paused
./target/release/ffxiv-native-launcher --help
```

To try the native layout drafts from the checkout, run `cargo run --locked -- --layout-drafts`. Add `--offline` to pause the Lodestone feeds. Use **Layout Drafts** to switch between the classic layout and the three alternatives. The layout choice lasts for the current session.

`--launch` waits for the program it starts and reports a failed handoff. A Steam client may return before the game session ends. Playing the game can still require a connection when Aethergate runs with `--offline`. Tab and Shift+Tab move focus, Enter or Space activate a control, and Escape returns to Home from Worlds or Config.

## Requirements

- Linux desktop on Wayland or X11, with a working Vulkan driver and fonts. Install `xdg-desktop-portal` and a file chooser backend for **Browse**. Install `curl` for public Lodestone content and world status.
- For building, use a current stable Rust toolchain, a C/C++ toolchain, `pkg-config`, and Linux graphics development headers. On Debian/Ubuntu these include `build-essential`, `clang`, `pkg-config`, `libfontconfig1-dev`, `libwayland-dev`, `libx11-xcb-dev`, `libxcb1-dev`, `libxkbcommon-dev`, `libxkbcommon-x11-dev`, `libssl-dev`, and `libzstd-dev`. The first GPUI build downloads and compiles a large dependency tree.
- Steam + Proton, Wine, or XIVLauncher.Core/XLM is needed **only for the corresponding route**. Run the launcher and installer as your normal user.

### Optional desktop menu entry

With `~/.local/bin` on the desktop session's `PATH`, from the project root run:

```sh
install -Dm755 target/release/ffxiv-native-launcher ~/.local/bin/ffxiv-native-launcher
install -Dm644 assets/crystal.svg ~/.local/share/icons/hicolor/scalable/apps/aethergate.svg
install -Dm644 packaging/aethergate.desktop ~/.local/share/applications/aethergate.desktop
```

## Preferences & troubleshooting

- Choose a theme under **Config → Appearance**. Aethergate saves your choice and starts in Dark by default.
- Under **Config → Home artwork**, choose **Theme default** to match the active palette automatically, or pick a bundled expansion. Enable rotation to crossfade between the bundled images every 30 seconds. [Artwork sources and credits](docs/artwork.md)
- Use **Browse…** under **Custom artwork** to choose a local PNG or JPEG. The image overrides the built-in artwork, pauses rotation, and works offline. Aethergate saves the file path, so keep the image there or use **Reset** to return to the built-in selection.
- Settings save automatically to `$XDG_CONFIG_HOME/ffxiv-native-launcher/config.toml` (default `~/.config/ffxiv-native-launcher/config.toml`). Paths are local to this machine. Set `wine_command` or `steam_command` there to use a custom executable; values are executable names or absolute paths, **not shell command lines**. Settings contain no login fields. Invalid TOML is reported and is not silently replaced.
- Without a selected prefix Aethergate respects `$WINEPREFIX`, otherwise `~/.wine`. If the installer succeeds but Play cannot find the launcher, choose the same prefix and browse to the installed **boot** executable, not `game/ffxiv_dx11.exe`. A blank or failing official launcher can be a Wine compatibility issue; check your runner, or use the optional native engine.
- If Steam opens the wrong edition, verify the selected library entry and the linked Steam account. If the wrong engine opens, check **the game's own compatibility tool in Steam**. Choosing an engine here does not override that setting.
- **Worlds** refreshes every three minutes and marks the last successful report if a refresh fails. [Lodestone Server Status](https://na.finalfantasyxiv.com/lodestone/worldstatus/)
- **Installation** checks for local game files and their build marker, the selected executable, and a per-game Steam compatibility override where available. XIVLauncher.Core manages patching and supplies download metrics when integrated sign-in is active. [Lodestone patch archive](https://na.finalfantasyxiv.com/lodestone/special/patchnote_log/)
- Official promotional images and article thumbnails load from the public Lodestone at runtime for noncommercial use. © SQUARE ENIX. [FFXIV Materials Usage Policy](https://support.na.square-enix.com/rule.php?id=5382&la=1&tag=authc)

## Development

### Publishing packages

Set the release version in `Cargo.toml` and update `Cargo.lock`. Publish a GitHub Release from a commit containing the packaging workflow, with a matching tag such as `v0.1.0` or `v0.2.0-rc.1`. The **Linux release packages** workflow attaches the AppImage, DEB, RPM, and `SHA256SUMS` to the published release. Post-publication uploads require mutable releases. A manual run from the Actions tab builds the same packages and makes them available from the run’s **Artifacts** section.

### Local checks

```sh
cargo fmt --all --check
cargo clippy --locked --all-targets -- -D warnings
cargo test --locked                                  # no game, desktop, or accounts needed
cargo test --locked live_fetch -- --ignored          # optional; contacts the real public news service
cargo test --locked --no-default-features             # backend only, without GPUI
```

On Linux, the native window was smoke-tested on X11 and Wayland. **Run installer** opened the official `ffxivsetup.exe` region/language screen under Wine 11.23 in an isolated prefix. The test stopped there; it did not install the game or sign in. On a fresh prefix, Wine may first ask to install Wine Mono.

The backend tests run child processes against disposable directories and test executables. They verify arguments, file selection, Wine prefix/working directory, Flatpak selection, and config persistence; they are not a claim of an authenticated game session. See [the vendored patch note](vendor/README.md) for the GPUI transitive dependency workaround.

Unofficial project. Not affiliated with Square Enix, Valve, or the XIVLauncher team. FINAL FANTASY XIV and related marks belong to their owners. Original code and illustrations: [MIT](LICENSE); vendored sources retain their licenses.
