#!/usr/bin/env bash
# Install-test one built package as root in a disposable container.
set -euo pipefail

if [[ $# != 4 ]]; then
    printf 'Usage: %s {gpui|qml} {appimage|deb|rpm} VERSION PACKAGES_DIR\n' "$0" >&2
    exit 2
fi

frontend=$1
format=$2
version=$3
packages=$(realpath "$4")
work=$(mktemp -d)
trap 'rm -rf -- "$work"' EXIT
native_version=${version/-/\~}
native_version=${native_version//-/.}
case "$frontend" in
    gpui) id=aethergate executable=ffxiv-native-launcher product=Aethergate title=Aethergate ;;
    qml) id=aethergate-qml executable=aethergate-qml product=Aethergate-QML title='Aethergate QML' ;;
    *) printf 'Unknown frontend: %s\n' "$frontend" >&2; exit 2 ;;
esac
export DEBIAN_FRONTEND=noninteractive

fail() { printf '%s\n' "$*" >&2; exit 1; }

check_cli() {
    local help
    [[ $("$@" --version) == "$title $version" ]] || fail "Incorrect version output from $*"
    help=$("$@" --help)
    [[ $help == *--offline* ]] || fail "Missing --offline help from $*"
}

check_installed_files() {
    local entry="/usr/share/applications/$id.desktop"
    test -f "$entry"
    grep -qx "Icon=$id" "$entry"
    grep -qx "Exec=$executable" "$entry"
    test -f "/usr/share/icons/hicolor/scalable/apps/$id.svg"
    [[ $(cat "/usr/share/$id/package-format") == "$format" ]] || fail 'Incorrect updater package marker'
    # Fedora may list the same merged directory as /usr/sbin first.
    [[ $(command -v "$executable") -ef /usr/bin/$executable ]] || fail "$executable is not on PATH"
}

# The process exits early if any imported QML module or the platform plugin is
# missing. Warnings from its own pages are failures too.
check_window() {
    local platform=$1 log="$work/$1.log" status=0
    shift
    mkdir -p "$work/home" "$work/runtime"
    chmod 700 "$work/runtime"
    env -u QT_QPA_PLATFORMTHEME HOME="$work/home" XDG_CONFIG_HOME="$work/home/config" \
        XDG_CACHE_HOME="$work/home/cache" XDG_DATA_HOME="$work/home/data" \
        XDG_RUNTIME_DIR="${XDG_RUNTIME_DIR:-$work/runtime}" QT_FORCE_STDERR_LOGGING=1 \
        QT_QUICK_BACKEND=software QT_QPA_PLATFORM="$platform" \
        timeout 8 "$@" --offline 2> "$log" || status=$?
    cat "$log" >&2
    [[ $status == 124 ]] || fail "$* exited with $status on $platform"
    ! grep -E 'qrc:/|is not installed|Cannot (load|mix)|cannot open shared|Could not' "$log" ||
        fail "QML errors on $platform"
    printf '%s window opened on %s\n' "$title" "$platform"
}

check_windows() {
    check_window offscreen "$@"

    # Installed after the first check so they cannot satisfy a missing dependency.
    if command -v apt-get >/dev/null; then
        apt-get install -y --no-install-recommends weston xauth xvfb
    else
        dnf -y --setopt=install_weak_deps=False install weston xorg-x11-server-Xvfb
    fi
    Xvfb :77 -screen 0 1280x800x24 >/dev/null 2>&1 &
    local xvfb=$! runtime="$work/wayland"
    install -d -m700 "$runtime"
    for _ in {1..50}; do [[ -S /tmp/.X11-unix/X77 ]] && break; sleep 0.1; done
    DISPLAY=:77 check_window xcb "$@"

    # Nested in X11, weston offers an input seat. Its headless backend has none,
    # which Qt 6.4 cannot handle and no desktop session does.
    DISPLAY=:77 XDG_RUNTIME_DIR="$runtime" weston --backend=x11-backend.so --use-pixman \
        --socket=aethergate --idle-time=0 >"$work/weston.log" 2>&1 &
    local weston=$!
    for _ in {1..50}; do [[ -S $runtime/aethergate ]] && break; sleep 0.1; done
    [[ -S $runtime/aethergate ]] || { cat "$work/weston.log" >&2; fail 'weston did not start'; }
    XDG_RUNTIME_DIR="$runtime" WAYLAND_DISPLAY=aethergate check_window wayland "$@"
    kill "$weston" "$xvfb"
}

check_appimage() {
    local image="$packages/$product-$version-x86_64.AppImage" root="$work/squashfs-root" missing
    (cd "$work" && "$image" --appimage-extract >/dev/null)
    test -x "$root/AppRun"
    test -f "$root/$id.desktop"
    test -f "$root/$id.png"
    [[ $(find "$root" -maxdepth 1 -name '*.desktop' | wc -l) == 1 ]]

    if [[ $frontend == gpui ]]; then
        # Exercise the bundled-library fallback in this minimal container.
        if /lib64/ld-linux-x86-64.so.2 --list "$root/usr/bin/$executable" >/dev/null 2>&1; then
            fail 'AppImage fallback test requires a host without the launcher libraries.'
        fi
        APPIMAGE_EXTRACT_AND_RUN=1 check_cli "$image"
        return
    fi

    # Only the libraries every graphical desktop provides may come from the host.
    apt-get update
    apt-get install -y --no-install-recommends libegl1 libfontconfig1 libfreetype6 libgl1 \
        libglib2.0-0 libgpg-error0 libharfbuzz0b libopengl0 libsm6 libwayland-client0 libx11-6 libx11-xcb1
    if grep -q libQt6 <<<"$(ldconfig -p)"; then
        fail 'The AppImage test requires a host without Qt.'
    fi
    missing=$(find "$root/usr" \( -name '*.so*' -o -path "*/bin/$executable" \) -exec ldd {} + | grep 'not found' || true)
    [[ -z $missing ]] || fail "Libraries missing from the AppImage: $missing"
    # A module that is only imported on demand fails here and not during startup.
    missing=$(cd "$root/usr/qml" &&
        grep -rhoE --include='*.qml' '^import Qt[A-Za-z.]+' . | sort -u | cut -d' ' -f2 | tr . / |
        while read -r module; do [[ -f $module/qmldir ]] || printf '%s\n' "$module"; done)
    # SelectionRectangle is the only bundled control that draws shapes. No page uses it.
    [[ $missing == QtQuick/Shapes || -z $missing ]] || fail "QML modules missing from the AppImage: $missing"

    export APPIMAGE_EXTRACT_AND_RUN=1
    check_cli "$image"
    check_windows "$image"

    # Opening the window registers this image without claiming the GPUI entry.
    local data="$work/home/data"
    [[ $(readlink "$data/aethergate-qml/appimage/aethergate-qml") == "$image" ]]
    grep -qx 'Name=Aethergate QML' "$data/applications/aethergate-qml.desktop"
    test ! -e "$data/applications/aethergate.desktop"
}

case "$format" in
    appimage)
        check_appimage
        ;;
    deb)
        package="$packages/${id}_$version-1_amd64.deb"
        [[ $(dpkg-deb -f "$package" Package) == "$id" ]]
        [[ $(dpkg-deb -f "$package" Version) == "$native_version-1" ]]
        dpkg-deb --info "$package"
        dpkg-deb --contents "$package"
        apt-get update
        apt-get install -y --no-install-recommends "$package"
        check_installed_files
        check_cli "$executable"
        [[ $frontend == gpui ]] || check_windows "$executable"
        ;;
    rpm)
        package="$packages/$id-$version-1.x86_64.rpm"
        [[ $(rpm -qp --qf '%{NAME} %{VERSION}-%{RELEASE}' "$package") == "$id $native_version-1" ]]
        rpm -qip "$package"
        rpm -qlp "$package"
        dnf -y --setopt=install_weak_deps=False install "$package"
        check_installed_files
        check_cli "$executable"
        [[ $frontend == gpui ]] || check_windows "$executable"
        ;;
    *) printf 'Unknown package format: %s\n' "$format" >&2; exit 2 ;;
esac
printf '%s %s passed\n' "$title" "$format"
