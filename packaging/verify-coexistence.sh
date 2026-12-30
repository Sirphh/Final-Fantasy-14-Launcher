#!/usr/bin/env bash
# Install both frontends together as root in a disposable container, then
# remove each one and confirm the other keeps working.
set -euo pipefail

if [[ $# != 3 ]]; then
    printf 'Usage: %s {deb|rpm} VERSION PACKAGES_DIR\n' "$0" >&2
    exit 2
fi

format=$1
version=$2
packages=$(realpath "$3")
export DEBIAN_FRONTEND=noninteractive

case "$format" in
    deb)
        gpui="$packages/aethergate_$version-1_amd64.deb"
        qml="$packages/aethergate-qml_$version-1_amd64.deb"
        install_packages() { apt-get install -y --no-install-recommends "$@"; }
        remove_package() { apt-get remove -y "$1"; }
        owned_files() { dpkg -L "$1" | while read -r path; do [[ -d $path ]] || printf '%s\n' "$path"; done; }
        apt-get update
        ;;
    rpm)
        gpui="$packages/aethergate-$version-1.x86_64.rpm"
        qml="$packages/aethergate-qml-$version-1.x86_64.rpm"
        install_packages() { dnf -y --setopt=install_weak_deps=False install "$@"; }
        remove_package() { dnf -y remove "$1"; }
        owned_files() { rpm -ql "$1"; }
        ;;
    *) printf 'Unknown package format: %s\n' "$format" >&2; exit 2 ;;
esac

check_gpui() {
    [[ $(ffxiv-native-launcher --version) == "Aethergate $version" ]]
    grep -qx 'Exec=ffxiv-native-launcher' /usr/share/applications/aethergate.desktop
    [[ $(cat /usr/share/aethergate/package-format) == "$format" ]]
    test -f /usr/share/icons/hicolor/scalable/apps/aethergate.svg
}

check_qml() {
    [[ $(aethergate-qml --version) == "Aethergate QML $version" ]]
    grep -qx 'Exec=aethergate-qml' /usr/share/applications/aethergate-qml.desktop
    [[ $(cat /usr/share/aethergate-qml/package-format) == "$format" ]]
    test -f /usr/share/icons/hicolor/scalable/apps/aethergate-qml.svg
}

# GPUI must install and run without bringing in Qt.
install_packages "$gpui"
check_gpui
if grep -q libQt6 <<<"$(ldconfig -p)"; then
    printf 'The GPUI package installed Qt.\n' >&2
    exit 1
fi

install_packages "$qml"
check_gpui
check_qml
shared=$(comm -12 <(owned_files aethergate | sort) <(owned_files aethergate-qml | sort))
if [[ -n $shared ]]; then
    printf 'Both packages own:\n%s\n' "$shared" >&2
    exit 1
fi

remove_package aethergate
check_qml
test ! -e /usr/bin/ffxiv-native-launcher
test ! -e /usr/share/applications/aethergate.desktop

install_packages "$gpui"
remove_package aethergate-qml
check_gpui
test ! -e /usr/bin/aethergate-qml
test ! -e /usr/share/applications/aethergate-qml.desktop
printf 'Both %s packages coexist\n' "$format"
