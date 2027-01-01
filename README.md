# Aethergate

A native Linux and Windows front end for **FINAL FANTASY XIV**, written in Rust with [GPUI](https://gpui.rs/). Home puts Lodestone headlines, featured events and Play over full-window artwork, which also sets the accent color. Use the tabs across the top to read **News** and **Patch Notes**, check **Worlds**, browse **Character** profiles or open **Settings**.

On Linux, one download contains two interfaces that share your settings and login. **Standard** is the default. **Qt** is an experimental alternative built with Qt Quick. [Switch between them](#standard-and-qt-interfaces) in Settings at any time.

![Aethergate Home on Linux with Dawntrail artwork and Lodestone news](docs/home.png)

## Start

### Windows x64

Download `Aethergate-<version>-windows-x86_64.exe` from [the latest GitHub release](https://github.com/Sirphh/Final-Fantasy-14-Launcher/releases/latest). Save it somewhere you want to keep it and double-click the file. The standalone launcher needs no installer. If Windows reports a missing `VCRUNTIME140.dll`, install the [Microsoft Visual C++ x64 Redistributable](https://aka.ms/vs/17/release/vc_redist.x64.exe). This build is unsigned, so Windows SmartScreen may show a warning. To verify the download, compare the hash shown by PowerShell with the matching line in the release’s `SHA256SUMS` file.

```powershell
Get-FileHash .\Aethergate-*-windows-x86_64.exe -Algorithm SHA256
```

Choose the edition linked to your account in the **Setup wizard**.

- **Steam** opens your linked Full Game or Free Trial entry in the Windows Steam client. Aethergate looks for Steam in the registry, Program Files and `PATH`. You can set `steam_command` to an absolute path to `steam.exe` in your settings.
- **Square Enix Windows → Official** runs the installed launcher directly. Aethergate checks the SquareEnix folders under both Program Files directories. For a custom installation, choose **Game Settings → Installed boot executable** and select `ffxivboot.exe` or `ffxivboot64.exe`. To install the game, use **Official download**, browse to the downloaded `ffxivsetup*.exe` under **Website installer**, then choose **Run installer**.
- **Square Enix Windows → XIVLauncher** opens a separately installed [XIVLauncher for Windows](https://goatcorp.github.io/) under `%LOCALAPPDATA%\XIVLauncher` or on `PATH`. Configure your account and game folder there. Integrated sign-in and the Steam bridge are Linux-only.

Your selected launcher handles credentials, MFA, patching and game startup. Settings live in `%APPDATA%\ffxiv-native-launcher\config.toml` and caches under `%LOCALAPPDATA%\ffxiv-native-launcher`. Use **Settings → Aethergate updates** to check for a newer stable version. Download and verify the new executable, close Aethergate, then replace the previous file. Update any shortcuts if the filename changes.

The experimental Qt interface is not available on Windows yet.

### Linux x86-64

Download the x86-64 package for your Linux distribution from [GitHub Releases](https://github.com/Sirphh/Final-Fantasy-14-Launcher/releases). In your download directory, replace `<version>` with the version in the filename.

| Format | Install or run |
| --- | --- |
| **AppImage** | Run `chmod +x Aethergate-<version>-x86_64.AppImage`, then `./Aethergate-<version>-x86_64.AppImage`. On a system without FUSE, prefix the second command with `APPIMAGE_EXTRACT_AND_RUN=1`. |
| **Debian / Ubuntu** | Run `sudo apt install ./aethergate_<version>-1_amd64.deb`, then open **Aethergate** from the desktop menu. |
| **Fedora** | Run `sudo dnf install ./aethergate-<version>-1.x86_64.rpm`, then open **Aethergate** from the desktop menu. |

The AppImage uses the host’s Vulkan, Wayland or X11, fonts and font configuration, and XKB keyboard layout data. The `SHA256SUMS` release asset contains the SHA-256 hash for each package.

### Standard and Qt interfaces

Open **Settings → Appearance → Interface** and choose **Standard (GPUI)** or **Qt (experimental)**. Aethergate reopens in that interface and remembers it. Everything else stays the same, including your settings, characters, menu shortcut and sign-in. Finish an active game, launcher or update first.

To try one without changing the saved choice, add `--interface qt` or `--interface standard`, for example `ffxiv-native-launcher --interface qt`. This works with the AppImage too.

- The Qt interface needs OpenGL and Debian 12, Ubuntu 24.04, Fedora 44 or a newer release.
- The **AppImage** includes Qt. The **DEB** and **RPM** install it from your distribution along with Aethergate. On Ubuntu, enable the **universe** repository.
- If the Qt interface can’t start, for example because Qt was left out, Aethergate opens the standard one with a notice.
- Both look and work the same. The Qt interface also has an **Activity** page with a log of the session, under **Settings → General**.
- The Qt interface is new. It has started the game through native Steam, but not every kind of account and launcher has been tried with it.

### Linux updates and setup

**Settings → Aethergate updates** shows the running version and checks GitHub for stable releases at startup. Turn off **Check on startup** to check only when you select **Check for Updates**. A dot on the **Settings** tab means that a newer version is waiting. Offline mode pauses both kinds of checks.

- For an **AppImage**, select **Download AppImage**. After an interruption the download continues where it stopped, and **Cancel download** ends it. Once Aethergate verifies the download against `SHA256SUMS`, select **Replace AppImage**. The current window stays open. Reopen Aethergate when convenient to run the new version. Aethergate displays where it saved the previous AppImage so you can run it again if needed.
- For a **DEB** or **RPM** installation, follow the verification and package manager commands in Settings. Run those commands yourself in a terminal.

**AppImage menu shortcuts.** The updater replaces the running AppImage in place, so its filename can still show an older version. Previously the menu could keep launching a different file, including a separate build in `~/.local/bin`. If you move the AppImage or the menu opens an older copy, open the AppImage you want once, even offline. Check the running version in Settings.

At window startup and after a successful replacement, Aethergate repairs the user’s `applications/aethergate.desktop` and its Play and Offline actions under `$XDG_DATA_HOME` (default `~/.local/share`). They use a stable symlink at `ffxiv-native-launcher/appimage/aethergate` under the same directory. Opening the updater’s backup leaves that link alone. Recognized older shortcuts remain available to pins by desktop ID but stay hidden from the menu. Aethergate leaves system packages and external managers’ entries alone. If a manager owns the visible shortcut, use that manager to move or repair its copy. A pin saved as a literal file path may need to be pinned again.

To build from source, install the [build requirements](#linux-requirements) and run:

```sh
cargo build --locked --release                    # standard interface, no Qt needed
cargo build --locked --release -p aethergate-qml  # optional Qt interface, needs the Qt 6 SDK
./target/release/ffxiv-native-launcher
```

The interface choice appears in Settings when `aethergate-qml` is in the same folder as `ffxiv-native-launcher`.

On first launch, the **Setup wizard** looks for Steam, Wine, Proton, XIVLauncher.Core, and the Aethergate companion. Choose your edition and account type, then review the recommended launcher and any installation steps. **Skip setup** takes you to Home. You can reopen the wizard from **Settings → Setup wizard**. Opening or closing it leaves existing settings intact. Apply reviewed launch changes to keep your other preferences.

Pick the edition **your account owns**, not the store you would like to use. Steam and Square Enix Windows licenses are not interchangeable.

| Edition | First-time setup |
| --- | --- |
| **Steam** | Install FFXIV in Steam and enable Proton for the game. Under **Game Version**, select **Steam · Full Game** (`39210`) or **Steam · Free Trial** (`312060`). Press **Play**. The native Steam client is preferred; an installed Steam Flatpak also works. |
| **Square Enix Windows** | Open **Settings → Official download** to get [`ffxivsetup.exe` from Square Enix](https://na.finalfantasyxiv.com/windows/download/). Select the Wine prefix you want to use, browse to the downloaded file under **Website installer**, then choose **Run installer**. After installation, select **Square Enix Windows** in the account menu and press **Play**. Aethergate looks for `boot/ffxivboot.exe` or `boot/ffxivboot64.exe` under the standard install folders inside that prefix. For a custom install, choose the file under **Installed boot executable**. If already installed, skip the installer. |
| **Optional: skip the Windows launcher UI** | Follow the [XIVLauncher Linux guide](https://goatcorp.github.io/faq/steamdeck.html), then choose **Settings → External XIVLauncher.Core**. For a Windows account, Aethergate opens your separately installed `xivlauncher-core`, `xivlauncher`, or `dev.goats.xivlauncher` Flatpak. Configure the game path there. For a Steam account, first set **Properties → Compatibility → XLCore [XLM]** in Steam. Aethergate starts the actual Steam library entry; it does not install XLM or change your Steam settings. |

Aethergate itself runs natively; **the game does not**. In official mode Steam/Proton or Wine starts Square Enix's launcher, which handles login, MFA, patching, and the game. In XIVLauncher.Core mode the external engine performs those jobs. No game files, compatibility tools, account data, or Square Enix executables are bundled. Runtime compatibility depends on the selected runner and the current game launcher.

Next to **Play**, Aethergate checks the selected Steam client’s libraries, including secondary locations. If only the other entry is detected, choose **Use Full Game** or **Use Free Trial** to switch. Files can’t identify the license on your account. Nothing switches automatically. An incomplete scan leaves Play available. Use **Open Steam Library** to check the installation and **Manage Game → Check again** to refresh the result.

The account menu switches between Steam and Square Enix Windows. **Game Settings** opens the engine, Steam and Wine options also available in **Settings**.

For account prompts and update progress inside Aethergate, choose **Settings → Integrated sign-in** after installing the compatible companion. Native Steam also needs the Aethergate hook for XLCore [XLM]. [Build and setup](docs/integrated-sign-in.md)

[View the configuration screen](docs/settings.png)

### Sign out or change accounts

With integrated sign-in, open the account menu and choose **Sign out…**. XIVLauncher.Core then forgets the account and password it saved, and the next **Play** asks for an account. Turn on **Stay signed in** in that form to save the new login once it works. To keep the saved login but enter an account on each launch, choose **Settings → Login → Ask every time**. [Details](docs/integrated-sign-in.md#saved-login)

With any other engine, the launcher that **Play** opens manages your login. Sign out in its window.

## Shortcuts

```sh
./target/release/ffxiv-native-launcher --launch        # saved route, no window or public feed requests
./target/release/ffxiv-native-launcher --offline       # use saved news, patch notes and characters, skip launcher update checks
./target/release/ffxiv-native-launcher --interface qt  # open the Qt interface once, or use standard
./target/release/ffxiv-native-launcher --help
```

To try the native layout drafts from the checkout, run `cargo run --locked -- --layout-drafts`. Add `--offline` to pause Lodestone requests and launcher update checks. Use **Layout Drafts** to switch between the classic layout and the three alternatives. The layout choice lasts for the current session.

`--launch` waits for the program it starts and reports a failed handoff. A Steam client may return before the game session ends. Playing the game can still require a connection when Aethergate runs with `--offline`. Tab and Shift+Tab move focus, Enter or Space activate a control, and Escape returns to Home from other pages. Escape first dismisses an open menu or removal prompt, cancels an active sign-in when available, or returns from discovery to a saved profile.

### Home and news

Use the dots beside **Learn More** to browse the pictures and any custom image for this session. **Learn More** opens the official page that goes with the picture, or the Play Guide. **View All** opens **News**. Select a headline or event to open its original page.

**Patch Notes** opens the notes in place: select a patch, then a section. Headlines about a listed patch open there too, and **Open on the Lodestone** shows the original page.

Aethergate saves the latest successful headline and patch archive responses under `$XDG_CACHE_HOME/ffxiv-native-launcher/news` (default `~/.cache/ffxiv-native-launcher/news`). Offline mode and failed refreshes show saved entries when available. Patch notes that you have opened are saved too, until their patch is no longer listed. It keeps their pictures there as well, up to 16 MiB, so they are not downloaded again at each start. Bundled promotions fill in when seasonal artwork is unavailable. Play remains available if the public feed fails.

### Lodestone character profiles

Open **Character → +** to search by name and optional home world, enter a numeric character ID, or paste an official HTTPS [Lodestone character](https://na.finalfantasyxiv.com/lodestone/character/) URL. Select a match to preview it, then choose **Add character**. No sign-in is required. These are snapshots of public English (NA) Lodestone pages, not live game statistics. Selecting a profile does not change the game account or launch route.

- Switch characters in the sidebar. Select the star to set a primary character. **Settings → Appearance → Show primary character on Home** is off by default. When enabled, the saved preview opens that character's profile.
- Switch between **Combat**, **Crafting** and **Gathering**. Hover a job for available EXP or a gear slot for item attributes and materia. Select a linked item to open the Eorzea Database. Average item level is calculated only with complete slot levels, counting a known two-handed weapon twice. Missing EXP has no progress bar.
- Expand **Achievements** to filter up to 50 recent completions by category. Overall progress appears only when the public category counts agree with the completed total. Private sections are marked private, not counted as zero.
- **Details** shows the retrieval time in UTC. Choose **Refresh** to check again or **Lodestone** to open the original profile. Opening a saved profile checks for updates after one hour, or five minutes for an incomplete snapshot. During outages the last saved snapshot remains available. `--offline` disables discovery and refresh.

Settings store character IDs, selection and the Home preference. Public snapshots and images are cached separately under `$XDG_CACHE_HOME/ffxiv-native-launcher/characters/v1` (default `~/.cache/ffxiv-native-launcher/characters/v1`). The image cache is limited to 64 MiB and images are refreshed after 30 days when online. **Remove selected character** removes the local entry, snapshot, avatar and portrait, not the character on Lodestone. A private or missing profile response also clears its cached snapshot. An offline copy cannot reflect later privacy changes until checked online.

### Copy a launch report

Use **Settings → General → Copy launch report** or the same action alongside a launch error or Steam timeout. It copies the running version, package type, redacted AppImage and Aethergate shortcut targets, whether they match, Steam client type, selected edition and last launch stage. Target comparison uses the original paths. Missing or unrecognized targets show an unknown match. Copying never repairs a shortcut, changes settings or uploads data. It omits sign-in data, logs, command lines and custom filenames.

### Game sessions

After **Play** starts an external Steam entry, **Waiting for FFXIV…** keeps repeat launches disabled for up to two minutes. Use **Open Steam** to finish prompts. Steam can return immediately when already open. If no game is confirmed, **Game start not confirmed** offers **Retry**. Check the external launcher first, since it may still be patching or waiting for sign-in. Retry checks for a running game again and keeps an external fallback external. Aethergate never stops Steam on timeout.

Other external launchers show **Handed off** after the command starts. External launchers don’t report login, cancellation or patch progress to Aethergate. Integrated sign-in shows those stages from the companion. A companion disconnect before game start is a launch failure; after start, Aethergate keeps tracking a visible game or shows **Game status unknown**. Only a confirmed end or disappearance of a tracked game counts as **Game exited**. This includes crashes; the exit reason isn't always available.

On Windows, Aethergate checks for the game in your Windows session and uses process creation time to identify it. On Linux, Aethergate checks `/proc` for your `ffxiv_dx11.exe` or `ffxiv.exe` process, including Wine and Proton, even offline. It tracks PID and start time, shows elapsed play time, and reconnects after a restart without saving session data. Play, external fallback, and `--launch` check for an existing game before starting another, and only one open Aethergate can start it at a time. Sandboxes or restricted process visibility may prevent detection and duplicate protection.

**Settings → General → Close launcher when game starts** is on by default. After you press **Play**, Aethergate waits for a game process or the integrated companion’s confirmation before closing. Aethergate waits if setup is open or an AppImage update is downloading, awaiting a decision, or installing. Reopening Aethergate during a game leaves the window visible. For integrated Steam, Aethergate stays open if the bridge cannot take over tracking the companion.

Turn off automatic closing to choose **Stay open** or **Minimize**. **Restore on game exit** requests window activation after an automatic minimize, including when tracking is lost. Your desktop may request attention instead of raising the window.

## Requirements

- **Windows** runs on x64 Windows 10 or 11 with Direct3D 11 graphics. To build, install stable Rust for MSVC, Visual Studio C++ Build Tools and the Windows SDK. Set `GPUI_FXC_PATH` to the SDK’s x64 `fxc.exe` if needed. Run `cargo build --release --locked` and open `target/release/ffxiv-native-launcher.exe`. The same command-line options work on both platforms.

### Linux requirements

- Linux desktop on Wayland or X11, with a working Vulkan driver and fonts. Install `xdg-desktop-portal` and a file chooser backend for **Browse**.
- For building, use a current stable Rust toolchain, a C/C++ toolchain, `pkg-config`, and Linux graphics development headers. On Debian/Ubuntu these include `build-essential`, `clang`, `pkg-config`, `libfontconfig1-dev`, `libwayland-dev`, `libx11-xcb-dev`, `libxcb1-dev`, `libxkbcommon-dev`, `libxkbcommon-x11-dev`, `libssl-dev`, and `libzstd-dev`. The first GPUI build downloads and compiles a large dependency tree. Qt is not required.
- Building the Qt interface needs Rust, a C++17 compiler and Qt 6.4 or later instead of the headers above. On Debian/Ubuntu install `qt6-base-dev`, `qt6-declarative-dev`, `qt6-wayland` and the `qml6-module-*` packages listed in the [Qt build guide](apps/qml/README.md#build-and-run). On Fedora install `gcc-c++`, `qt6-qtbase-devel`, `qt6-qtdeclarative-devel` and `qt6-qtwayland`.
- Steam + Proton, Wine, or XIVLauncher.Core/XLM is needed **only for the corresponding route**. Run the launcher and installer as your normal user.

### Optional desktop menu entry

With `~/.local/bin` on the desktop session's `PATH`, from the project root run:

```sh
install -Dm755 target/release/ffxiv-native-launcher ~/.local/bin/ffxiv-native-launcher
install -Dm644 assets/crystal.svg ~/.local/share/icons/hicolor/scalable/apps/aethergate.svg
install -Dm644 packaging/aethergate.desktop ~/.local/share/applications/aethergate.desktop
```

If you built the Qt interface, put it in the same folder. It uses the same menu entry.

```sh
install -Dm755 target/release/aethergate-qml ~/.local/bin/aethergate-qml
```

## Preferences & troubleshooting

- Choose Dark, Light or OLED Black under **Settings → Appearance**. Aethergate saves your choice and starts in Dark by default. Play, links and selected controls take their color from the artwork.
- If everything looks too big, drag the **Interface size** bar under **Settings → Appearance** to any size from 100% down to 70%. Every page changes when you let go. With the keyboard, move to the bar and press the arrow keys. **Reset to default** goes back to 100%.
- Under **Settings → Home artwork**, pick one of the seven built-in pictures. **Theme default** shows Dawntrail. The artwork fills Home and fades out behind the tabs of the other pages. Enable rotation to crossfade between the built-in pictures every 30 seconds. [Artwork sources and credits](docs/artwork.md)
- Use **Browse…** under **Custom artwork** to choose a local PNG or JPEG. The image overrides the built-in artwork, brings its own accent color, pauses rotation, and works offline. Aethergate saves the file path, so keep the image there or use **Reset** to return to the built-in selection.
- On Linux, settings save automatically to `$XDG_CONFIG_HOME/ffxiv-native-launcher/config.toml` (default `~/.config/ffxiv-native-launcher/config.toml`). Paths are local to this machine. Set `wine_command` or `steam_command` there to use a custom executable; values are executable names or absolute paths, **not shell command lines**. Settings contain no login fields. Invalid TOML is reported and is not silently replaced.
- On Linux, without a selected prefix Aethergate respects `$WINEPREFIX`, otherwise `~/.wine`. If the installer succeeds but Play cannot find the launcher, choose the same prefix and browse to the installed **boot** executable, not `game/ffxiv_dx11.exe`. A blank or failing official launcher can be a Wine compatibility issue; check your runner, or use the optional native engine.
- If Steam opens the wrong edition, verify the selected library entry and the linked Steam account. If the wrong engine opens, check **the game's own compatibility tool in Steam**. Choosing an engine here does not override that setting.
- **Worlds** refreshes every three minutes. Choose **Pin** on a world to show its status and check time on Home. Click the badge to jump to that row, then choose **Unpin** to remove it. A failed refresh keeps the **Last known** result and its original check time. Only the name is saved. Starting offline or missing status data shows **Status unavailable**. [Lodestone Server Status](https://na.finalfantasyxiv.com/lodestone/worldstatus/)
- **Manage Game** checks for local game files and their build marker, the selected executable, and a per-game Steam compatibility override where available. XIVLauncher.Core manages patching and supplies download metrics when integrated sign-in is active. [Lodestone patch archive](https://na.finalfantasyxiv.com/lodestone/special/patchnote_log/)
- **Integrity Check** reads the game executable header, build marker and two base SqPack headers. Use **Choose folder…** to inspect a directory containing `game/`. This spot check cannot verify every file or make repairs.
- Seasonal artwork and article thumbnails load from the public Lodestone at runtime for noncommercial use. © SQUARE ENIX. [FFXIV Materials Usage Policy](https://support.na.square-enix.com/rule.php?id=5382&la=1&tag=authc)

## Development

The workspace contains the shared Rust backend in `crates/aethergate-core`, the standard GPUI interface in `apps/gpui`, and the experimental [Qt Quick interface](apps/qml/README.md) in `apps/qml`. Each one builds without the other’s toolkit, and they are packaged together. [Packages and releases](docs/packaging.md) covers package names, runtime dependencies, automation and the updater contract. See the [shared API guide](docs/shared-core.md) for module ownership, event handling, configuration and [how the interfaces switch](docs/shared-core.md#switching-interfaces).

### Version numbers

The root `[workspace.package].version` in `Cargo.toml` is the source of truth. The release workflow updates every workspace member’s entry in `Cargo.lock` and builds all packages from that commit. Both interfaces always share it. The version appears in **Settings → Aethergate updates** and in the `--version` output of both programs. DEB and RPM filenames use the Cargo version, while their package metadata uses `~beta.N` or `~rc.N` so the package manager sorts them before the final version.

| Bump | From stable `0.2.1` | From pre-release `0.3.0-beta.2` |
| --- | --- | --- |
| Patch | Targets `0.2.2` | Continues the `0.3.0` series |
| Minor | Targets `0.3.0` | Starts the `0.4.0` series |
| Major | Targets `1.0.0` | Starts the `1.0.0` series |

Patch releases fix existing behavior, minor releases add compatible features, and major releases signal breaking changes. On a stable version, choose a bump to select the next version series. Choose **beta** for `-beta.1` or **rc** for `-rc.1`. Within a pre-release series, use **patch** to increment its counter, move beta to RC, or promote to **stable**. For example, `0.3.0-beta.2` → `0.3.0-rc.1` → `0.3.0`. Once a series has reached RC, a new beta requires a minor or major bump. GitHub marks beta and RC releases as pre-releases and keeps the latest stable release available to the in-app updater.

### Publish a release

1. Merge the changes you want to ship into the default `main` branch. Check that CI passes.
2. Open **Actions → Publish Release → Run workflow**, select **main**, and choose a bump and channel. Optional notes accept Markdown.
3. Leave **Dry run** checked for a rehearsal. It prepares a local candidate commit, runs the full check and packaging pipeline, and uploads run artifacts. The **assemble** job fails unless every package is present and matches its checksum. Review the generated notes in the source artifact and test the packages in the `aethergate-release` artifact.
4. Start a fresh run with **Dry run** unchecked to publish. If the `release` environment requires approval, review the run before approving it. The workflow pushes the verified commit and matching `v<version>` tag together, then creates a draft. It publishes after verifying the Windows executable, all three Linux packages and `SHA256SUMS` against GitHub's uploaded asset digests. A failed build of either interface stops the release.

Conventional Commit subjects and descriptive commit subjects automatically populate Added, Changed, Fixed, Security, and Removed, while empty categories are omitted. Use `!` for a breaking change. Keep build, CI, tests, and routine dependency maintenance in internal commit types or scopes. Add public notes for additional release highlights. Pre-release notes cover changes since the previous version tag. Stable notes cover changes since the previous stable tag, including changes introduced during beta and RC builds.

**CI** runs independent lint, core, GPUI, QML and Windows jobs on pushes and pull requests. **Linux release packages** and **Windows release executable** build the selected ref on demand and run on pull requests that change their packaging. They upload workflow artifacts only. To check a published Windows build, run **Windows release executable** with **Test the published executable** checked on a ref with the matching Cargo version. It verifies the checksum and opens and closes Setup and Home offline on a Windows runner. **Publish Release** builds the Linux and Windows packages in parallel from the same candidate commit and calls the same packaging actions directly, so it works even when GitHub suppresses events from a release created with `GITHUB_TOKEN`.

### Repository settings

- Enable GitHub Actions and allow the pinned GitHub checkout and artifact actions. A maintainer with repository write access can dispatch the workflow after it lands on the default branch.
- Create an environment named `release` under **Settings → Environments**. Restrict deployments to the `main` branch. Add required reviewers if your GitHub plan supports them and you want an approval gate. The publishing job uses a job-scoped `GITHUB_TOKEN` with `contents: write`. The build and CI jobs only have `contents: read`. The repository-wide token default can stay read-only.
- On an unprotected `main`, the built-in token can push the release commit and tag. If branch or tag rules restrict writes, configure the rules to authorize a dedicated release identity for the atomic update. Store its repository-scoped, Contents write credential as the `RELEASE_PUSH_TOKEN` **environment** secret. Use a bypass only for that identity where required by the rules. The workflow stops if GitHub rejects the push. A protected branch that requires every commit to arrive by PR and allows no release identity cannot use this direct-push workflow.
- You can enable immutable GitHub releases. The workflow uploads and verifies assets while the release is a draft.

### Recover a failed release

- If only the publish job failed, choose **Re-run failed jobs** first, while the artifacts of the run exist. It continues with the same commit and tag and replaces its own unfinished draft.
- If the push step failed, check whether `main` advanced or a branch or tag rule rejected the push. The Git update is atomic. Once the issue is resolved, start a fresh run from current `main` if the candidate tag is absent.
- If the candidate tag exists, use the failed run's summary and artifacts for recovery. Confirm the tag points to the candidate SHA in the summary, download its `aethergate-release` and source artifacts, and check out the tag. Run `python3 .github/scripts/release.py verify <package directory>`, which requires exactly the four packages and a matching `SHA256SUMS`. Create a draft for the existing tag if needed. Use `notes.md` from the source artifact. Upload all five files from that run. Remove incomplete uploads from the draft before re-uploading them. Verify the complete draft against the same checksums before publishing with the original channel and latest-release settings.
- If the artifact expired or the source or checksums cannot be verified, rebuild from the existing tag using **Linux release packages** and **Windows release executable** or leave the failed version unpublished and release a new version. Do not move or reuse a tag. If the release is already public, inspect its assets and channel flags before taking further action.

### Local checks

```sh
cargo build --locked -p aethergate-core
cargo build --locked -p ffxiv-native-launcher
cargo fmt --all --check
cargo clippy --locked --all-targets -- -D warnings
cargo test --locked                                  # no game, desktop, or accounts needed
cargo test --locked live_fetch -- --ignored          # optional; contacts the real public news service
cargo test --locked live_appimage_download -- --ignored  # optional; downloads and verifies the official AppImage
cargo test --locked --no-default-features             # backend only, without GPUI
bash .github/scripts/check.sh qml                     # Qt interface checks, needs the Qt 6 SDK
```

`check.sh` also takes `lint`, `core` or `gpui` and runs the same suites as CI. `lint` needs `shellcheck` and `desktop-file-validate`.

`cargo test --locked desktop_integration` covers shortcut migration, repeated replacements, interrupted updates, rollback and coexistence with native and managed entries. In an isolated desktop session, a patched 0.3.0 AppImage updated to the published 0.3.1 through Config. Direct launch and both desktop IDs opened 0.3.1, with one visible menu item. KDE and GIO resolved the shortcut, and KWin reported the Wayland app ID `aethergate`.

On Linux, the native window was smoke-tested on X11 and Wayland. **Run installer** opened the official `ffxivsetup.exe` region/language screen under Wine 11.23 in an isolated prefix. The test stopped there; it did not install the game or sign in. On a fresh prefix, Wine may first ask to install Wine Mono.

The backend tests run child processes against disposable directories and test executables. They verify arguments, file selection, Wine prefix/working directory, Flatpak selection, and config persistence; they are not a claim of an authenticated game session. See [the vendored patch note](vendor/README.md) for the GPUI transitive dependency workaround.

Unofficial project. Not affiliated with Square Enix, Valve, or the XIVLauncher team. FINAL FANTASY XIV and related marks belong to their owners. Original code and illustrations: [MIT](LICENSE); vendored sources retain their licenses.
