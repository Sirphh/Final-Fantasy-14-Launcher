#!/usr/bin/env bash
set -euo pipefail

if [[ $# != 5 ]]; then
    printf 'Usage: %s {gpui|qml} {debian|rpm} VERSION GUI_BINARY OUTPUT_DIR\n' "$0" >&2
    exit 2
fi

frontend=$1
format=$2
version=$3
binary=$(realpath "$4")
mkdir -p "$5"
output=$(realpath "$5")
repo=$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")/.." && pwd)
work=$(mktemp -d)
trap 'rm -rf -- "$work"' EXIT

# The updater identifies installed packages and release assets by these names.
case "$frontend" in
    gpui)
        id=aethergate executable=ffxiv-native-launcher product=Aethergate
        summary='Native FINAL FANTASY XIV launcher front end'
        ;;
    qml)
        id=aethergate-qml executable=aethergate-qml product=Aethergate-QML
        summary='Experimental Qt Quick front end for FINAL FANTASY XIV'
        ;;
    *) printf 'Unknown frontend: %s\n' "$frontend" >&2; exit 2 ;;
esac

if [[ ! $version =~ ^[0-9]+\.[0-9]+\.[0-9]+(-[0-9A-Za-z]+([.-][0-9A-Za-z]+)*)?$ ]]; then
    printf 'Unsupported package version: %s\n' "$version" >&2
    exit 2
fi

# Native package managers sort versions containing ~ before the final release.
# RPM reserves hyphens for separating its Version and Release fields.
native_version=${version/-/\~}
native_version=${native_version//-/.}

stage_files() {
    local root=$1
    install -Dm755 "$binary" "$root/usr/bin/$executable"
    install -Dm644 "$repo/packaging/$id.desktop" "$root/usr/share/applications/$id.desktop"
    install -Dm644 "$repo/assets/crystal.svg" "$root/usr/share/icons/hicolor/scalable/apps/$id.svg"
}

build_deb() {
    local root="$work/deb" dependencies recommends
    stage_files "$root"
    install -d "$root/usr/share/$id"
    printf 'deb\n' > "$root/usr/share/$id/package-format"
    install -Dm644 "$repo/LICENSE" "$root/usr/share/doc/$id/copyright"
    mkdir -p "$work/debian" "$root/DEBIAN"
    cat > "$work/debian/control" <<EOF
Source: $id

Package: $id
Architecture: amd64
Description: $summary
EOF
    dependencies=$(cd "$work" && dpkg-shlibdeps -O -e"$root/usr/bin/$executable")
    [[ $dependencies == shlibs:Depends=?* ]]
    dependencies=${dependencies#shlibs:Depends=}
    if [[ $frontend == gpui ]]; then
        dependencies+=', libfontconfig1, libvulkan1, libwayland-client0'
        recommends='curl, xdg-desktop-portal, xkb-data'
    else
        # QML imports and platform plugins load at runtime, so dpkg-shlibdeps
        # cannot see them. The file dialogs need folderlistmodel without a portal.
        dependencies+=', qml6-module-qt-labs-folderlistmodel, qml6-module-qtqml-workerscript'
        dependencies+=', qml6-module-qtquick, qml6-module-qtquick-controls, qml6-module-qtquick-dialogs'
        dependencies+=', qml6-module-qtquick-layouts, qml6-module-qtquick-templates'
        dependencies+=', qml6-module-qtquick-window, qt6-wayland'
        recommends='curl, xdg-utils'
    fi
    cat > "$root/DEBIAN/control" <<EOF
Package: $id
Version: $native_version-1
Architecture: amd64
Maintainer: Aethergate contributors
Section: games
Priority: optional
Depends: $dependencies
Recommends: $recommends
Homepage: https://github.com/Sirphh/Final-Fantasy-14-Launcher
Description: $summary
 Starts the game through your configured external launcher.
EOF
    dpkg-deb --root-owner-group --build "$root" "$output/${id}_${version}-1_amd64.deb"
}

library_path() {
    local found
    found=$(ldconfig -p | awk -v soname="$1" '$1 == soname && /x86-64/ && !found++ {print $NF}')
    [[ -n $found ]] || { printf 'Cannot bundle missing library %s\n' "$1" >&2; return 1; }
    printf '%s\n' "$found"
}

bundle_gpui() {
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
exec "$loader" --library-path "$appdir/usr/lib${LD_LIBRARY_PATH:+:$LD_LIBRARY_PATH}" "$binary" "$@"
EOF

    mkdir -p "$root/usr/lib"
    for soname in "${!bundled_libraries[@]}"; do
        package=${bundled_libraries[$soname]}
        install -m644 "$(library_path "$soname")" "$root/usr/lib/$soname"
        install -Dm644 "/usr/share/doc/$package/copyright" "$root/usr/share/doc/$package/copyright"
    done
}

# Bundle Qt, the QML modules the launcher imports and the display plugins.
# Relative run paths and qt.conf keep Steam, Wine and other children from
# inheriting any library or plugin search path.
bundle_qml() {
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
        platformthemes/libqxdgdesktopportal.so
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

    local queue=("$root/usr/bin/$executable") sources=()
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

    # Debian records licenses per package. Qt is used under the LGPL.
    for file in "${sources[@]}"; do
        [[ -e $file ]] || continue
        # The merged /usr leaves some files registered under /lib.
        package=$({ dpkg -S "$(realpath "$file")" || dpkg -S "${file#/usr}"; } 2>/dev/null | head -n1 | cut -d: -f1)
        [[ -n $package ]] || { printf 'No package owns %s\n' "$file" >&2; exit 1; }
        install -Dm644 "/usr/share/doc/$package/copyright" "$root/usr/share/doc/$package/copyright"
    done

    printf '[Paths]\nPrefix = ..\nPlugins = plugins\nQmlImports = qml\n' > "$root/usr/bin/qt.conf"
    cat > "$root/AppRun" <<'EOF'
#!/bin/sh
exec "$(dirname -- "$(readlink -f -- "$0")")/usr/bin/aethergate-qml" "$@"
EOF
}

build_appimage() {
    local root="$work/$product.AppDir"
    local tool="$work/appimagetool" runtime="$work/runtime-x86_64"

    stage_files "$root"
    install -Dm644 "$repo/LICENSE" "$root/usr/share/doc/$id/LICENSE"
    cp "$root/usr/share/applications/$id.desktop" "$root/$id.desktop"
    cp "$repo/assets/crystal.png" "$root/$id.png"
    "bundle_$frontend" "$root"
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
    ARCH=x86_64 APPIMAGE_EXTRACT_AND_RUN=1 VERSION="$version" "$tool" \
        --runtime-file "$runtime" "$root" "$output/$product-$version-x86_64.AppImage"
}

build_rpm() {
    local top="$work/rpm" root="$work/rpm-files"
    stage_files "$root"
    install -d "$root/usr/share/$id"
    printf 'rpm\n' > "$root/usr/share/$id/package-format"
    install -Dm644 "$repo/LICENSE" "$root/usr/share/licenses/$id/LICENSE"
    rpmbuild -bb --target x86_64 \
        --define "_topdir $top" \
        --define "aethergate_id $id" \
        --define "aethergate_executable $executable" \
        --define "aethergate_summary $summary" \
        --define "aethergate_version $native_version" \
        --define "aethergate_files $root" "$repo/packaging/aethergate.spec"
    cp "$top/RPMS/x86_64/$id-$native_version-1.x86_64.rpm" "$output/$id-$version-1.x86_64.rpm"
}

case "$format" in
    debian) build_deb; build_appimage ;;
    rpm) build_rpm ;;
    *) printf 'Unknown package format: %s\n' "$format" >&2; exit 2 ;;
esac
