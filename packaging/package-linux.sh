#!/usr/bin/env bash
set -euo pipefail

if [[ $# != 4 ]]; then
    printf 'Usage: %s {debian|rpm} VERSION BINARY_DIR OUTPUT_DIR\n' "$0" >&2
    exit 2
fi

format=$1
version=$2
binaries=$(realpath "$3")
mkdir -p "$4"
output=$(realpath "$4")
repo=$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")/.." && pwd)
work=$(mktemp -d)
trap 'rm -rf -- "$work"' EXIT

# The first program opens both interfaces. It must keep working without Qt.
executables=(ffxiv-native-launcher aethergate-qml)

if [[ ! $version =~ ^[0-9]+\.[0-9]+\.[0-9]+(-[0-9A-Za-z]+([.-][0-9A-Za-z]+)*)?$ ]]; then
    printf 'Unsupported package version: %s\n' "$version" >&2
    exit 2
fi

# Native package managers sort versions containing ~ before the final release.
# RPM reserves hyphens for separating its Version and Release fields.
native_version=${version/-/\~}
native_version=${native_version//-/.}

stage_files() {
    local root=$1 executable
    for executable in "${executables[@]}"; do
        install -Dm755 "$binaries/$executable" "$root/usr/bin/$executable"
    done
    install -Dm644 "$repo/packaging/aethergate.desktop" "$root/usr/share/applications/aethergate.desktop"
    install -Dm644 "$repo/assets/crystal.svg" "$root/usr/share/icons/hicolor/scalable/apps/aethergate.svg"
}

build_deb() {
    local root="$work/deb" found depends recommends
    stage_files "$root"
    install -d "$root/usr/share/aethergate"
    printf 'deb\n' > "$root/usr/share/aethergate/package-format"
    install -Dm644 "$repo/LICENSE" "$root/usr/share/doc/aethergate/copyright"
    mkdir -p "$work/debian" "$root/DEBIAN"
    cat > "$work/debian/control" <<EOF
Source: aethergate

Package: aethergate
Architecture: amd64
Description: FINAL FANTASY XIV launcher
EOF
    # APT installs Qt by default, and the standard interface works without it.
    found=$(cd "$work" && dpkg-shlibdeps -O -dDepends -e"$root/usr/bin/ffxiv-native-launcher" \
        -dRecommends -e"$root/usr/bin/aethergate-qml")
    depends=$(sed -n 's/^shlibs:Depends=//p' <<<"$found")
    recommends=$(sed -n 's/^shlibs:Recommends=//p' <<<"$found")
    [[ -n $depends && $depends != *qt6* && $recommends == *qt6* ]]
    depends+=', libfontconfig1, libvulkan1, libwayland-client0'
    # QML imports and platform plugins load at runtime, so dpkg-shlibdeps
    # cannot see them. The file dialogs need folderlistmodel without a portal.
    recommends+=', qml6-module-qt-labs-folderlistmodel, qml6-module-qtqml-workerscript'
    recommends+=', qml6-module-qtquick, qml6-module-qtquick-controls, qml6-module-qtquick-dialogs'
    recommends+=', qml6-module-qtquick-layouts, qml6-module-qtquick-templates'
    recommends+=', qml6-module-qtquick-window, qt6-wayland'
    recommends+=', ca-certificates, xdg-desktop-portal, xdg-utils, xkb-data'
    cat > "$root/DEBIAN/control" <<EOF
Package: aethergate
Version: $native_version-1
Architecture: amd64
Maintainer: Aethergate contributors
Section: games
Priority: optional
Depends: $depends
Recommends: $recommends
Homepage: https://github.com/Sirphh/Final-Fantasy-14-Launcher
Description: Native FINAL FANTASY XIV launcher front end
 Starts the game through your configured external launcher.
EOF
    dpkg-deb --root-owner-group -Zxz -z9 -Sextreme --build "$root" "$output/aethergate_${version}-1_amd64.deb"
}

library_path() {
    local found
    found=$(ldconfig -p | awk -v soname="$1" '$1 == soname && /x86-64/ && !found++ {print $NF}')
    [[ -n $found ]] || { printf 'Cannot bundle missing library %s\n' "$1" >&2; return 1; }
    printf '%s\n' "$found"
}

# The standard interface normally uses the host's libraries. Bundle the few that a
# desktop can lack, apart from the libraries of the Qt interface.
bundle_fallback() {
    local root=$1 soname package
    local -A bundled_libraries=(
        [libbsd.so.0]=libbsd0
        [libmd.so.0]=libmd0
        [libXau.so.6]=libxau6
        [libXdmcp.so.6]=libxdmcp6
        [libxcb.so.1]=libxcb1
        [libxcb-xkb.so.1]=libxcb-xkb1
        [libxkbcommon.so.0]=libxkbcommon0
        [libxkbcommon-x11.so.0]=libxkbcommon-x11-0
    )
    cat > "$root/AppRun" <<'EOF'
#!/bin/sh
set -eu

appdir=$(dirname -- "$(readlink -f -- "$0")")
binary="$appdir/usr/bin/ffxiv-native-launcher"
loader=/lib64/ld-linux-x86-64.so.2

# The host libraries can interpret the host's keyboard and Compose data.
if "$loader" --list "$binary" >/dev/null 2>&1; then
    exec "$binary" "$@"
fi

# Use the bundled libraries for this process without changing the environment of its children.
exec "$loader" --library-path "$appdir/usr/lib/fallback${LD_LIBRARY_PATH:+:$LD_LIBRARY_PATH}" "$binary" "$@"
EOF

    mkdir -p "$root/usr/lib/fallback"
    for soname in "${!bundled_libraries[@]}"; do
        package=${bundled_libraries[$soname]}
        install -m644 "$(library_path "$soname")" "$root/usr/lib/fallback/$soname"
        install -Dm644 "/usr/share/doc/$package/copyright" "$root/usr/share/doc/$package/copyright"
    done
}

# Qt needs ICU only to sort names, in its own file dialog. Keep the sorting rules of every
# language and drop 28 MB of translated units, currencies and time zones, character sets and
# dictionaries.
reduce_icu_data() {
    local library=$1 libraries soname icu data="$work/icu"
    libraries=$(dirname "$library")
    soname=$(basename "$library")
    icu=${soname##*.}
    mkdir -p "$data/reduced"
    objcopy -O binary --only-section=.rodata "$library" "$data/icudt${icu}l.dat"
    icupkg --list "$data/icudt${icu}l.dat" | grep -v '^coll/' > "$data/remove.txt"
    # The items inside are named after the file, so it needs the original name.
    icupkg --remove "$data/remove.txt" "$data/icudt${icu}l.dat" "$data/reduced/icudt${icu}l.dat"
    gcc -shared -nostdlib -Wl,-soname,"$soname" -x assembler -o "$library" - <<EOF
.section .rodata
.balign 16
.globl icudt${icu}_dat
.type icudt${icu}_dat, @object
icudt${icu}_dat:
.incbin "$data/reduced/icudt${icu}l.dat"
.size icudt${icu}_dat, . - icudt${icu}_dat
.section .note.GNU-stack, "", @progbits
EOF
    # Without its data, ICU opens no collator. Swedish sorts these letters unlike German.
    gcc -o "$data/check" -x c - -x none "$libraries/libicui18n.so.$icu" -Wl,-rpath,"$libraries" <<EOF
void *ucol_open_$icu(const char *, int *);
int ucol_strcoll_$icu(const void *, const __CHAR16_TYPE__ *, int, const __CHAR16_TYPE__ *, int);
static int order(const char *locale) {
    int error = 0;
    void *collator = ucol_open_$icu(locale, &error);
    return error > 0 || !collator ? 0 : ucol_strcoll_$icu(collator, u"\u00e4", 1, u"z", 1);
}
int main(void) { return order("de") >= 0 || order("sv") <= 0; }
EOF
    "$data/check" || { printf 'The reduced ICU data cannot sort names\n' >&2; return 1; }
    chmod 644 "$library"
}

# Bundle Qt, the QML modules the launcher imports and the display plugins.
# Relative run paths and qt.conf keep Steam, Wine and other children from
# inheriting any library or plugin search path.
bundle_qt() {
    local root=$1 qt_plugins qt_qml file relative soname source package
    qt_plugins=$(qmake6 -query QT_INSTALL_PLUGINS)
    qt_qml=$(qmake6 -query QT_INSTALL_QML)
    local plugins=(
        imageformats/libqjpeg.so
        platforminputcontexts/libcomposeplatforminputcontextplugin.so
        platforminputcontexts/libibusplatforminputcontextplugin.so
        platforms/libqoffscreen.so
        platforms/libqwayland-egl.so
        platforms/libqwayland-generic.so
        platforms/libqxcb.so
        wayland-decoration-client/libbradient.so
        wayland-graphics-integration-client/libqt-plugin-wayland-egl.so
        wayland-shell-integration/libxdg-shell.so
        xcbglintegrations/libqxcb-egl-integration.so
        xcbglintegrations/libqxcb-glx-integration.so
    )
    # Module directories without their nested modules, which are listed separately.
    local modules=(
        Qt/labs/folderlistmodel
        QtQml
        QtQml/WorkerScript
        QtQuick
        QtQuick/Controls
        QtQuick/Controls/Basic
        QtQuick/Controls/Basic/impl
        QtQuick/Controls/impl
        QtQuick/Dialogs
        QtQuick/Dialogs/quickimpl
        QtQuick/Dialogs/quickimpl/qml
        QtQuick/Layouts
        QtQuick/Templates
        QtQuick/Window
    )
    # The host graphics drivers, fonts and C runtime use these libraries. A
    # second, older copy would break them. Based on the AppImage excludelist,
    # plus GLib for the host's HarfBuzz.
    local host_libraries=' ld-linux-x86-64.so.2 libc.so.6 libdl.so.2 libm.so.6 libpthread.so.0
        libresolv.so.2 librt.so.1 libgcc_s.so.1 libstdc++.so.6 libcom_err.so.2 libexpat.so.1
        libfontconfig.so.1 libfreetype.so.6 libglib-2.0.so.0 libgpg-error.so.0 libharfbuzz.so.0
        libz.so.1 libdrm.so.2 libEGL.so.1 libGL.so.1 libGLX.so.0 libGLdispatch.so.0 libOpenGL.so.0
        libICE.so.6 libSM.so.6 libuuid.so.1 libX11.so.6 libX11-xcb.so.1 libxcb.so.1
        libwayland-client.so.0 '
    host_libraries=${host_libraries//$'\n'/ }

    local queue=("$root/usr/bin/aethergate-qml") sources=()
    for file in "${plugins[@]}"; do
        install -Dm644 "$qt_plugins/$file" "$root/usr/plugins/$file"
        queue+=("$root/usr/plugins/$file")
        sources+=("$qt_plugins/$file")
    done
    for relative in "${modules[@]}"; do
        mkdir -p "$root/usr/qml/$relative"
        find "$qt_qml/$relative" -mindepth 1 -maxdepth 1 ! -type d ! -name '*.qmltypes' \
            -exec cp -L -t "$root/usr/qml/$relative" {} +
        sources+=("$qt_qml/$relative/qmldir")
    done
    while IFS= read -r file; do
        queue+=("$file")
    done < <(find "$root/usr/qml" -name '*.so')

    mkdir -p "$root/usr/lib"
    while ((${#queue[@]})); do
        file=${queue[0]}
        queue=("${queue[@]:1}")
        relative=$(realpath --relative-to="$(dirname "$file")" "$root/usr/lib")
        for soname in $(patchelf --print-needed "$file"); do
            if [[ $host_libraries == *" $soname "* || -e $root/usr/lib/$soname ]]; then
                continue
            fi
            source=$(library_path "$soname")
            install -m644 "$source" "$root/usr/lib/$soname"
            queue+=("$root/usr/lib/$soname")
            sources+=("$source")
        done
        patchelf --set-rpath "\$ORIGIN/$relative" "$file"
    done
    reduce_icu_data "$root"/usr/lib/libicudata.so.*

    # Debian records licenses per package. Qt is used under the LGPL.
    for file in "${sources[@]}"; do
        [[ -e $file ]] || continue
        # The merged /usr leaves some files registered under /lib.
        package=$({ dpkg -S "$(realpath "$file")" || dpkg -S "${file#/usr}"; } 2>/dev/null | head -n1 | cut -d: -f1)
        [[ -n $package ]] || { printf 'No package owns %s\n' "$file" >&2; exit 1; }
        install -Dm644 "/usr/share/doc/$package/copyright" "$root/usr/share/doc/$package/copyright"
    done

    printf '[Paths]\nPrefix = ..\nPlugins = plugins\nQmlImports = qml\n' > "$root/usr/bin/qt.conf"
}

build_appimage() {
    local root="$work/Aethergate.AppDir"
    local tool="$work/appimagetool" runtime="$work/runtime-x86_64"

    stage_files "$root"
    install -Dm644 "$repo/LICENSE" "$root/usr/share/doc/aethergate/LICENSE"
    cp "$root/usr/share/applications/aethergate.desktop" "$root/aethergate.desktop"
    cp "$repo/assets/crystal.png" "$root/aethergate.png"
    bundle_fallback "$root"
    bundle_qt "$root"
    chmod 755 "$root/AppRun"

    curl --fail --silent --show-error --location --retry 3 -o "$tool" \
        https://github.com/AppImage/appimagetool/releases/download/1.9.1/appimagetool-x86_64.AppImage
    curl --fail --silent --show-error --location --retry 3 -o "$runtime" \
        https://github.com/AppImage/type2-runtime/releases/download/20251108/runtime-x86_64
    sha256sum --check <<EOF
ed4ce84f0d9caff66f50bcca6ff6f35aae54ce8135408b3fa33abfc3cb384eb0  $tool
2fca8b443c92510f1483a883f60061ad09b46b978b2631c807cd873a47ec260d  $runtime
EOF
    chmod +x "$tool"
    ARCH=x86_64 APPIMAGE_EXTRACT_AND_RUN=1 VERSION="$version" "$tool" --runtime-file "$runtime" \
        --mksquashfs-opt -Xcompression-level --mksquashfs-opt 22 \
        "$root" "$output/Aethergate-$version-x86_64.AppImage"
}

build_rpm() {
    local top="$work/rpm" root="$work/rpm-files"
    stage_files "$root"
    install -d "$root/usr/share/aethergate"
    printf 'rpm\n' > "$root/usr/share/aethergate/package-format"
    install -Dm644 "$repo/LICENSE" "$root/usr/share/licenses/aethergate/LICENSE"
    # The window of level 22 spans both programs, which contain the same artwork.
    # The header would otherwise name the moment of the build and its container.
    rpmbuild -bb --target x86_64 \
        --define "_topdir $top" \
        --define "_binary_payload w22.zstdio" \
        --define "use_source_date_epoch_as_buildtime 1" \
        --define "_buildhost reproducible" \
        --define "aethergate_version $native_version" \
        --define "aethergate_files $root" "$repo/packaging/aethergate.spec"
    cp "$top/RPMS/x86_64/aethergate-$native_version-1.x86_64.rpm" "$output/aethergate-$version-1.x86_64.rpm"
}

case "$format" in
    debian) build_deb; build_appimage ;;
    rpm) build_rpm ;;
    *) printf 'Unknown package format: %s\n' "$format" >&2; exit 2 ;;
esac
