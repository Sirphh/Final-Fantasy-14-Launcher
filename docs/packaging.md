# Packages and releases

Aethergate has one version and one GitHub release for two frontends. Each frontend has its own packages. **GPUI is the stable launcher. QML is experimental.**

| | GPUI (stable) | QML (experimental) |
| --- | --- | --- |
| Menu name | Aethergate | Aethergate QML |
| Executable | `ffxiv-native-launcher` | `aethergate-qml` |
| Package, application and icon ID | `aethergate` | `aethergate-qml` |
| AppImage | `Aethergate-<version>-x86_64.AppImage` | `Aethergate-QML-<version>-x86_64.AppImage` |
| DEB | `aethergate_<version>-1_amd64.deb` | `aethergate-qml_<version>-1_amd64.deb` |
| RPM | `aethergate-<version>-1.x86_64.rpm` | `aethergate-qml-<version>-1.x86_64.rpm` |
| Windows x64 | `Aethergate-<version>-windows-x86_64.exe` | Not available |

The GPUI names predate the second frontend. Released launchers look for exactly these files, so they have no `GPUI` label. Do not rename them.

The packages own no common files. Install both, update either one, or remove either one. They share settings, setup state and caches, and [can be open together](shared-core.md#coordination-between-launchers).

## Updater contract

[release-assets.toml](../packaging/release-assets.toml) lists every published file except `SHA256SUMS`. It is the single source for release assembly and publication.

- The updater in `aethergate-core` builds the same names. The test `updater_names_match_the_published_release_assets` compares both sides for stable and prerelease versions.
- Each updater selects one asset by frontend and installed format, and finds its line in the one `SHA256SUMS`. It ignores the other frontend's files. If its own file is missing it reports that no package is available and offers nothing else.
- DEB and RPM installations are recognized by `/usr/share/<package ID>/package-format` next to the expected executable.
- [aethergate.desktop](../packaging/aethergate.desktop) and [aethergate-qml.desktop](../packaging/aethergate-qml.desktop) are used by the packages and by AppImage shortcut repair.

To add a package, extend the list, the updater and a build job together. The tests fail if only one of them changes.

## Runtime dependencies

Both frontends are built on Debian 12, with glibc 2.36, and run on that release or newer. The RPM contains the same binary.

**GPUI** needs a Vulkan driver, Wayland or X11, and Fontconfig. No package or build step uses Qt.

**QML** needs Qt 6.4 or later, OpenGL or EGL, and Wayland or X11.

- The **DEB** declares the Qt libraries, the QML modules the launcher imports, `folderlistmodel` for file dialogs without a desktop portal, and `qt6-wayland`. It is tested with Qt 6.4 on Debian 12 and Ubuntu 24.04, Qt 6.8 on Debian 13, and Qt 6.10 on Ubuntu 26.04. On Ubuntu the modules come from the **universe** repository.
- The **RPM** requires `qt6-qtbase-gui`, `qt6-qtdeclarative` and `qt6-qtwayland`, using Fedora's package names. It is tested on Fedora 44 with Qt 6.11.
- The **AppImage** bundles Debian's Qt 6.4 libraries, those QML modules with the Basic style, JPEG support, input methods, the portal theme plugin, and the Wayland and X11 plugins. Graphics drivers, fonts, GLib, FreeType, HarfBuzz and the X11 and Wayland client libraries come from the host. Qt is located through relative run paths and `qt.conf`, not environment variables, so Steam, Wine and other programs started from the launcher never see it. License texts are under `usr/share/doc`.

## Build packages locally

`cargo build --locked --release` builds GPUI. Add `-p aethergate-qml` to build only QML. [package-linux.sh](../packaging/package-linux.sh) then packages an existing binary.

```sh
# In Debian 12, with the packages listed in .github/actions/linux-packages
bash packaging/package-linux.sh qml debian 0.5.0 target/release/aethergate-qml dist
# In Fedora, with rpm-build
bash packaging/package-linux.sh qml rpm 0.5.0 target/release/aethergate-qml dist
```

Use `gpui` and `target/release/ffxiv-native-launcher` for the other frontend. The `debian` step writes a DEB and an AppImage and downloads the pinned AppImage tools.

The verification scripts install packages as root. Run them only in a disposable container.

```sh
docker run --rm -v "$PWD:/src:ro" -v "$PWD/dist:/packages:ro" debian:12-slim \
  bash /src/packaging/verify-linux.sh qml deb 0.5.0 /packages
docker run --rm -v "$PWD:/src:ro" -v "$PWD/dist:/packages:ro" debian:12-slim \
  bash /src/packaging/verify-coexistence.sh deb 0.5.0 /packages
```

`verify-linux.sh` checks metadata, the menu entry, the icon, the updater marker and the command line. For QML it also opens the window offscreen, on X11 and on Wayland, and fails on a missing module or a QML error. The AppImage check requires a container without Qt.

## Automation

| Workflow | Jobs |
| --- | --- |
| **CI** | `lint`, `core`, `gpui`, `qml` with Qt 6.4 and with Fedora's current Qt, and `windows`. Each runs independently. The core and GPUI runners have no Qt. Run a suite locally with `.github/scripts/check.sh {lint\|core\|gpui\|qml}`. |
| **Linux release packages** | Builds and verifies `gpui` and `qml` separately, then installs both together. Runs on demand and for pull requests that touch packaging. |
| **Windows release executable** | Builds or checks the GPUI executable. |
| **Publish Release** | Runs the suites and all three package builds from one candidate commit, assembles them, and publishes only if this is not a dry run. |

A release is all or nothing.

1. Each package job writes checksums for its own files, such as `SHA256SUMS.qml-linux`.
2. The **assemble** job needs every package job. It checks for missing, empty, altered and unexpected files, then writes the single `SHA256SUMS` and uploads `aethergate-release-<attempt>`. It also runs in a dry run.
3. The **publish** job needs every suite and the assembled set. It verifies the set again before pushing, and compares GitHub's digests with it while the release is still a draft.

An experimental QML failure therefore also stops a GPUI release. This is deliberate. A release without the QML files would leave QML installations without an update. To ship GPUI alone, remove `qml` from the asset list and the updater in a reviewed change.

The release notes list the files per frontend with their status, taken from `status` in the asset list.

## Known limitations

- **QML has no Windows package.** The updater expects one executable, but Qt needs its libraries and modules beside it. It has been cross-compiled and opened under Wine, but not on real Windows. The Windows updater reports that no QML package is available.
- **Only x86-64 Linux is packaged.**
- **The QML AppImage uses Qt 6.4.** Newer Qt features and fixes reach the DEB and RPM through the distribution, not the AppImage.
- **The RPM uses Fedora's names.** Other RPM distributions name the Qt packages differently. Use the AppImage there.
- **Packages are unsigned.** `SHA256SUMS` detects a damaged download, not a compromised release.
- **Automated windows use software rendering** and contain no game, account or Steam session.

## Before the first release with QML

Automated checks cannot replace these.

- [ ] Run CI and **Linux release packages** on GitHub. Then run **Publish Release** as a dry run from `main` and review the `aethergate-release` artifact and notes.
- [ ] Install both sets of packages on a real desktop. Check both menu entries, their Play and Offline actions, icons and window grouping on Wayland and X11.
- [ ] Update a GPUI 0.5.0 AppImage, DEB and RPM to the new release and confirm each stays on GPUI.
- [ ] After publishing, update a QML AppImage from a build with a lower version. Check the download, checksum, replacement, backup and shortcut. No earlier QML release exists to test this in advance.
- [ ] Complete the [QML manual checks](../apps/qml/README.md#manual-verification-before-distribution).
