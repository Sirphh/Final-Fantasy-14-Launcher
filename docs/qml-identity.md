# Qt Quick and shared launcher identity

The Qt client calls `update::Updater::for_qml(offline)` before loading the
window. `for_gpui` and `Installation::detect()` retain the GPUI defaults.
The new QML installation variants carry the frontend through release selection,
verification, replacement, shortcut repair and diagnostic reports. Downstream
exhaustive matches on `Installation` must account for the new variants.
Use the installation from the same updater for `Release::action`. Both action
selection and download reject the other frontend's package.

| Identifier | Qt Quick value |
| --- | --- |
| Executable, desktop ID and icon | `aethergate-qml` |
| Native package marker | `share/aethergate-qml/package-format` |
| User desktop entry | `applications/aethergate-qml.desktop` |
| Stable AppImage link under the user data root | `aethergate-qml/appimage/aethergate-qml` |
| AppImage | `Aethergate-QML-{version}-x86_64.AppImage` |
| Windows (reserved, not published) | `Aethergate-QML-{version}-windows-x86_64.exe` |
| Debian | `aethergate-qml_{version}-1_amd64.deb` |
| RPM | `aethergate-qml-{version}-1.x86_64.rpm` |

The existing GitHub releases and SHA256SUMS are the source for both clients.
A source build can check stable releases and display notes. In-place updates
require a recognized AppImage and a matching published asset with its checksum.
[Release jobs](packaging.md) build the Linux packages above beside the GPUI ones.

On Linux use `setup::companion::Request::install_for_qml()` after reviewing
the exact source and destination. The existing `install()` targets GPUI.
Both executables handle `--steam-bridge` using `steam_sign_in::hold_entry`.
Both use the existing companion protocol and Steam compatibility tool. An
existing working bridge is shared. If its frontend is moved or removed,
setup reports the bridge as missing and links the current frontend.
Configure or install components from one frontend at a time.

Settings use checked saves against the same snapshot with no new TOML keys.
The session controller owns one launcher, and the companion owns its existing
exclusive sign-in lock. Simultaneous external Play requests from two processes
are not serialized. Use one active launcher for Play and setup.
