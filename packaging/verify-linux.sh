#!/usr/bin/env bash
# Install-test one built package as root in a disposable container. Both interfaces
# must open, and the launcher must still work on a system without Qt.
set -euo pipefail

if [[ $# != 3 ]]; then
    printf 'Usage: %s {appimage|deb|rpm} VERSION PACKAGES_DIR\n' "$0" >&2
    exit 2
fi

format=$1
version=$2
packages=$(realpath "$3")
work=$(mktemp -d)
trap 'rm -rf -- "$work"' EXIT
native_version=${version/-/\~}
native_version=${native_version//-/.}
export DEBIAN_FRONTEND=noninteractive

fail() { printf '%s\n' "$*" >&2; exit 1; }

require_no_qt() {
    if grep -q libQt6 <<<"$(ldconfig -p)"; then
        fail "$1"
    fi
}

check_cli() {
    local help
    [[ $("$@" --version) == "Aethergate $version" ]] || fail "Incorrect version output from $*"
    help=$("$@" --help)
    [[ $help == *--offline* && $help == *--interface* ]] || fail "Missing options in the help from $*"
}

check_installed_files() {
    local entry=/usr/share/applications/aethergate.desktop executable
    grep -qx 'Icon=aethergate' "$entry"
    grep -qx 'Exec=ffxiv-native-launcher' "$entry"
    test -f /usr/share/icons/hicolor/scalable/apps/aethergate.svg
    [[ $(cat /usr/share/aethergate/package-format) == "$format" ]] || fail 'Incorrect updater package marker'
    for executable in ffxiv-native-launcher aethergate-qml; do
        # Fedora may list the same merged directory as /usr/sbin first.
        [[ $(command -v "$executable") -ef /usr/bin/$executable ]] || fail "$executable is not on PATH"
    done
}

launch() {
    local platform=$1
    shift
    mkdir -p "$work/home" "$work/runtime"
    chmod 700 "$work/runtime"
    env -u QT_QPA_PLATFORMTHEME HOME="$work/home" XDG_CONFIG_HOME="$work/home/config" \
        XDG_CACHE_HOME="$work/home/cache" XDG_DATA_HOME="$work/home/data" \
        XDG_RUNTIME_DIR="${XDG_RUNTIME_DIR:-$work/runtime}" QT_FORCE_STDERR_LOGGING=1 \
        QT_QUICK_BACKEND=software QT_QPA_PLATFORM="$platform" timeout 8 "$@" --offline
}

# Without its libraries, the Qt interface must hand over to the standard one. That one
# has no display to open on here.
check_fallback() {
    local log="$work/fallback.log"
    launch xcb "$@" --interface qt 2> "$log" || true
    cat "$log" >&2
    grep -q 'aethergate-qml stopped' "$log" || fail "$* did not try the Qt interface"
    grep -q 'DISPLAY' "$log" || fail "$* did not return to the standard interface"
}

# The process exits early if a library, an imported QML module or the platform plugin is
# missing. Returning to the other interface and warnings from our pages are failures too.
check_window() {
    local name=$1 platform=$2 log="$work/window.log" status=0
    shift 2
    launch "$platform" "$@" --interface "$name" 2> "$log" || status=$?
    cat "$log" >&2
    [[ $status == 124 ]] || fail "The $name interface exited with $status on $platform"
    ! grep -E 'aethergate-qml stopped|qrc:/|is not installed|Cannot (load|mix)|cannot open shared|Could not' "$log" ||
        fail "Errors from the $name interface on $platform"
    printf 'The %s interface opened on %s\n' "$name" "$platform"
}

check_windows() {
    check_window qt offscreen "$@"

    # Installed after the first check so they cannot satisfy a missing dependency.
    if command -v apt-get >/dev/null; then
        apt-get install -y --no-install-recommends mesa-vulkan-drivers weston xauth xvfb
    else
        dnf -y --setopt=install_weak_deps=False install mesa-vulkan-drivers weston xorg-x11-server-Xvfb
    fi
    Xvfb :77 -screen 0 1280x800x24 >/dev/null 2>&1 &
    local xvfb=$! runtime="$work/wayland"
    install -d -m700 "$runtime"
    for _ in {1..50}; do [[ -S /tmp/.X11-unix/X77 ]] && break; sleep 0.1; done
    DISPLAY=:77 check_window standard xcb "$@"
    DISPLAY=:77 check_window qt xcb "$@"

    # Nested in X11, weston offers an input seat. Its headless backend has none,
    # which Qt 6.4 cannot handle and no desktop session does.
    DISPLAY=:77 XDG_RUNTIME_DIR="$runtime" weston --backend=x11-backend.so --use-pixman \
        --socket=aethergate --idle-time=0 >"$work/weston.log" 2>&1 &
    local weston=$!
    for _ in {1..50}; do [[ -S $runtime/aethergate ]] && break; sleep 0.1; done
    [[ -S $runtime/aethergate ]] || { cat "$work/weston.log" >&2; fail 'weston did not start'; }
    XDG_RUNTIME_DIR="$runtime" WAYLAND_DISPLAY=aethergate check_window qt wayland "$@"
    kill "$weston" "$xvfb"
}

check_appimage() {
    local image="$packages/Aethergate-$version-x86_64.AppImage" root="$work/squashfs-root" missing data
    (cd "$work" && "$image" --appimage-extract >/dev/null)
    test -x "$root/AppRun"
    test -f "$root/aethergate.desktop"
    test -f "$root/aethergate.png"
    [[ $(find "$root" -maxdepth 1 -name '*.desktop' | wc -l) == 1 ]]
    export APPIMAGE_EXTRACT_AND_RUN=1

    # Exercise the bundled-library fallback in this minimal container.
    if /lib64/ld-linux-x86-64.so.2 --list "$root/usr/bin/ffxiv-native-launcher" >/dev/null 2>&1; then
        fail 'The AppImage fallback test requires a host without the launcher libraries.'
    fi
    check_cli "$image"
    check_fallback "$image"

    # Only the libraries every graphical desktop provides may come from the host.
    apt-get update
    apt-get install -y --no-install-recommends libegl1 libfontconfig1 libfreetype6 libgl1 \
        libglib2.0-0 libgpg-error0 libharfbuzz0b libopengl0 libsm6 libvulkan1 libwayland-client0 \
        libx11-6 libx11-xcb1
    require_no_qt 'The AppImage test requires a host without Qt.'
    missing=$(find "$root/usr" -name fallback -prune -o \( -name '*.so*' -o -path '*/bin/aethergate-qml' \) \
        -exec ldd {} + | grep 'not found' || true)
    [[ -z $missing ]] || fail "Libraries missing from the AppImage: $missing"
    # A module that is only imported on demand fails here and not during startup.
    missing=$(cd "$root/usr/qml" &&
        grep -rhoE --include='*.qml' '^import Qt[A-Za-z.]+' . | sort -u | cut -d' ' -f2 | tr . / |
        while read -r module; do [[ -f $module/qmldir ]] || printf '%s\n' "$module"; done)
    # SelectionRectangle is the only bundled control that draws shapes. No page uses it.
    [[ $missing == QtQuick/Shapes || -z $missing ]] || fail "QML modules missing from the AppImage: $missing"
    check_windows "$image"

    # Opening a window registers this image in the application menu.
    data="$work/home/data"
    [[ $(readlink "$data/ffxiv-native-launcher/appimage/aethergate") == "$image" ]]
    grep -qx 'Name=Aethergate' "$data/applications/aethergate.desktop"
}

case "$format" in
    appimage)
        check_appimage
        ;;
    deb)
        package="$packages/aethergate_$version-1_amd64.deb"
        [[ $(dpkg-deb -f "$package" Package) == aethergate ]]
        [[ $(dpkg-deb -f "$package" Version) == "$native_version-1" ]]
        dpkg-deb --info "$package"
        dpkg-deb --contents "$package"
        apt-get update
        apt-get install -y --no-install-recommends "$package"
        require_no_qt 'The package must not require Qt.'
        check_installed_files
        check_cli ffxiv-native-launcher
        check_fallback ffxiv-native-launcher
        apt-get satisfy -y --no-install-recommends "$(dpkg-deb -f "$package" Recommends)"
        check_windows ffxiv-native-launcher
        ;;
    rpm)
        package="$packages/aethergate-$version-1.x86_64.rpm"
        [[ $(rpm -qp --qf '%{NAME} %{VERSION}-%{RELEASE}' "$package") == "aethergate $native_version-1" ]]
        rpm -qip "$package"
        rpm -qlp "$package"
        dnf -y --setopt=install_weak_deps=False install "$package"
        require_no_qt 'The package must not require Qt.'
        check_installed_files
        check_cli ffxiv-native-launcher
        check_fallback ffxiv-native-launcher
        mapfile -t recommended < <(rpm -qp --recommends "$package")
        dnf -y --setopt=install_weak_deps=False install "${recommended[@]}"
        check_windows ffxiv-native-launcher
        ;;
    *) printf 'Unknown package format: %s\n' "$format" >&2; exit 2 ;;
esac
printf 'Aethergate %s passed\n' "$format"
