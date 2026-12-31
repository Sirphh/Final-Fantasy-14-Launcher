# Packages and releases

Aethergate has one version, one GitHub release and one package per format. **Every Linux package contains both interfaces.** The standard GPUI one is the default. The Qt one is experimental, and the player [switches between them](shared-core.md#switching-interfaces) in Settings.

| Format | File | Interfaces |
| --- | --- | --- |
| AppImage | `Aethergate-<version>-x86_64.AppImage` | Both |
| DEB | `aethergate_<version>-1_amd64.deb` | Both |
| RPM | `aethergate-<version>-1.x86_64.rpm` | Both |
| Windows x64 | `Aethergate-<version>-windows-x86_64.exe` | Standard |

Released launchers look for exactly these names. Do not rename them.

Each Linux package installs two programs in the same folder, with one menu entry, icon and window class named `aethergate`.

| Program | Purpose |
| --- | --- |
| `ffxiv-native-launcher` | The entry point for the menu, Steam and the command line, and the standard interface. It opens the Qt interface if the player chose it. It must keep working on a system without Qt. |
| `aethergate-qml` | The Qt interface. |

## Updater contract

[release-assets.toml](../packaging/release-assets.toml) lists every published file except `SHA256SUMS`. It is the single source for release assembly and publication.

- The updater in `aethergate-core` builds the same names. The test `updater_names_match_the_published_release_assets` compares both sides for stable and prerelease versions.
- The updater selects one file by installed format and finds its line in `SHA256SUMS`. If that file is missing, it reports that no package is available and offers nothing else. An update always replaces both interfaces together.
- DEB and RPM installations are recognized by `/usr/share/aethergate/package-format` next to either program.
- [aethergate.desktop](../packaging/aethergate.desktop) is used by the packages and by AppImage shortcut repair.

To add a package, extend the list, the updater and a build job together. The tests fail if only one of them changes.

## Runtime dependencies

Both programs are built on Debian 12, with glibc 2.36, and run on that release or newer. The RPM contains the same binaries.

**The standard interface** needs a Vulkan driver, Wayland or X11, and Fontconfig. It is built in a container without Qt, and only its libraries are hard requirements of the packages.

**The Qt interface** needs Qt 6.4 or later, OpenGL or EGL, and Wayland or X11. The DEB and RPM *recommend* Qt. APT and DNF install recommended packages by default. A player who opts out can still use the standard interface, and choosing Qt then returns to it with a notice.

- The **DEB** recommends the Qt libraries, the QML modules the launcher imports, `folderlistmodel` for file dialogs without a desktop portal, and `qt6-wayland`. It is tested with Qt 6.4 on Debian 12 and Ubuntu 24.04, Qt 6.8 on Debian 13, and Qt 6.10 on Ubuntu 26.04. On Ubuntu the modules come from the **universe** repository.
- The **RPM** recommends `qt6-qtbase-gui`, `qt6-qtdeclarative` and `qt6-qtwayland`, using Fedora's package names. It is tested on Fedora 44 with Qt 6.11.
- Both also recommend CA certificates, `xdg-open`, the desktop portal and keyboard layout data.
- The **AppImage** bundles Debian's Qt 6.4 libraries, those QML modules with the Basic style, JPEG support, input methods, and the Wayland and X11 plugins. Graphics drivers, fonts, GLib, FreeType, HarfBuzz and the X11 and Wayland client libraries come from the host. Qt is located through relative run paths and `qt.conf`, not environment variables, so Steam, Wine and other programs started from the launcher never see it. A few libraries that a desktop can lack are in `usr/lib/fallback`, and `AppRun` uses them for the standard interface only if the host has none. License texts are under `usr/share/doc`. Qt uses the ICU library only to sort names in its own file dialog, so the packaging script keeps the sorting rules of all languages and removes the other 28 MB of ICU's data.

## Build packages locally

[package-linux.sh](../packaging/package-linux.sh) packages existing binaries. Give it the folder that contains both programs.

```sh
cargo build --locked --release
cargo build --locked --release -p aethergate-qml
# In Debian 12, with the packages listed in .github/actions/linux-packages
bash packaging/package-linux.sh debian 0.5.0 target/release dist
# In Fedora, with rpm-build
bash packaging/package-linux.sh rpm 0.5.0 target/release dist
```

The `debian` step writes a DEB and an AppImage and downloads the pinned AppImage tools. Set `SOURCE_DATE_EPOCH` to a fixed time to get identical packages from identical programs. The same source gives identical programs if `CONST_RANDOM_SEED` has the workflow's value while the standard interface is compiled, and if every file has the same time as before, because Qt stores these times in its program. The workflow uses the time of the commit for all of them, as `git archive` does.

`cargo build -p aethergate-qml` may link with GNU gold, which is no longer maintained. Releases use the linker that comes with Rust: `RUSTFLAGS=-Clink-arg=-fuse-ld=lld`.

The verification script installs packages as root. Run it only in a disposable container. Use `appimage` or `rpm` with a matching image for the other formats.

```sh
docker run --rm -v "$PWD:/src:ro" -v "$PWD/dist:/packages:ro" debian:12-slim \
  bash /src/packaging/verify-linux.sh deb 0.5.0 /packages
```

[verify-linux.sh](../packaging/verify-linux.sh) starts without Qt. It checks the metadata, menu entry, icon, updater marker and command line, and confirms that a failed Qt interface returns to the standard one. Then it adds the recommended packages and opens both interfaces, the Qt one offscreen, on X11 and on Wayland. A missing module or a QML error fails the check. For the AppImage it also looks for libraries and modules missing from the bundle, on a system that never gets Qt.

## Automation

| Workflow | Jobs |
| --- | --- |
| **CI** | `lint`, `core`, `gpui`, `qml` with Qt 6.4 and with Fedora's current Qt, and `windows`. Each runs independently. The core and GPUI runners have no Qt. Run a suite locally with `.github/scripts/check.sh {lint\|core\|gpui\|qml}`. |
| **Linux release packages** | Builds each interface in its own container, packages them together and verifies every format on each supported system. Runs on demand and for pull requests that touch packaging. |
| **Windows release executable** | Builds or checks the executable. |
| **Dependency audit** | Checks `Cargo.lock` against [deny.toml](../deny.toml) each week and when either file changes: known vulnerabilities, withdrawn versions, licenses and sources. It is separate, so a new advisory never stops a release. Run it locally with `cargo deny check`. |
| **Publish Release** | Runs the suites and both package builds from one candidate commit, assembles them, and publishes only if this is not a dry run. |

**Publish Release** lists the commits since the last release under the notes you enter. If your notes have `###` sections of their own, they replace that list.

The two images that build and package the programs are pinned by digest in [linux-packages](../.github/actions/linux-packages/action.yml). The images that only test packages follow their tag, so they show problems with system updates.

A release is all or nothing.

1. Each package job writes checksums for its own files, `SHA256SUMS.linux` or `SHA256SUMS.windows`.
2. The **assemble** job needs both package jobs. It checks for missing, empty, altered and unexpected files, then writes the single `SHA256SUMS` and uploads `aethergate-release-<attempt>`. It also runs in a dry run.
3. The **publish** job needs every suite and the assembled set. It verifies the set again before pushing, including a digest of `SHA256SUMS` that the assemble job hands over directly, and compares GitHub's digests with it while the release is still a draft.

If the publish job fails, for example because GitHub is unavailable, choose **Re-run failed jobs**. It continues with the same commit and tag and replaces the unfinished draft. It never touches a published release or a draft that someone else created.

A failure in the experimental Qt interface therefore also stops a release. This is deliberate. A package without it would take the interface away from players who chose it.

## Known limitations

- **The Qt interface is not available on Windows.** The updater expects one executable, but Qt needs its libraries and modules beside it. It has been cross-compiled and opened under Wine, but not on real Windows. Settings there shows no interface choice.
- **Only x86-64 Linux is packaged.**
- **The AppImage is about 41 MB**, up from 18 MB in 0.5.0, because it contains Qt.
- **The AppImage uses Qt 6.4.** Newer Qt features and fixes reach the DEB and RPM through the distribution, not the AppImage.
- **The RPM uses Fedora's names.** Other RPM distributions name the Qt packages differently. The standard interface works there. Install Qt yourself or use the AppImage for the Qt one.
- **Packages are unsigned.** `SHA256SUMS` detects a damaged download, not a compromised release.
- **Automated windows use software rendering** and contain no game, account or Steam session.

## Checks on real systems

`1.0.0` is the first stable release with the Qt interface. Automated checks cannot replace these, and the open ones still need doing.

- [x] Run CI on GitHub. Then run **Publish Release** as a dry run from `main` and review the `aethergate-release` artifact and notes.
- [ ] Install each package on a real desktop. Switch interfaces both ways. Check the menu entry, its Play and Offline actions, the icon and window grouping on Wayland and X11 with each one.
- [x] Update a 0.5.0 AppImage to 1.0.0. In an isolated session it downloaded, verified and replaced itself, kept a backup, and opened the standard interface with its settings intact.
- [ ] Update a 0.5.0 DEB and RPM in the same way.
- [x] Update an AppImage from within the Qt interface. `0.6.0-beta.1` updated itself to 1.0.0 in an isolated session and reopened in Qt.
- [ ] Check that a desktop shortcut still works after an update.
- [ ] Complete the [Qt manual checks](../apps/qml/README.md#manual-verification-before-distribution).
