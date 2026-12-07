#!/usr/bin/env bash
set -euo pipefail

if [[ $# != 4 ]]; then
    printf 'Usage: %s {debian|rpm} VERSION GUI_BINARY OUTPUT_DIR\n' "$0" >&2
    exit 2
fi

format=$1
version=$2
binary=$(realpath "$3")
mkdir -p "$4"
output=$(realpath "$4")
repo=$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")/.." && pwd)
work=$(mktemp -d)
trap 'rm -rf -- "$work"' EXIT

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
    install -Dm755 "$binary" "$root/usr/bin/ffxiv-native-launcher"
    install -Dm644 "$repo/packaging/aethergate.desktop" "$root/usr/share/applications/aethergate.desktop"
    install -Dm644 "$repo/assets/crystal.svg" "$root/usr/share/icons/hicolor/scalable/apps/aethergate.svg"
}

build_deb() {
    local root="$work/deb" dependencies
    stage_files "$root"
    install -d "$root/usr/share/aethergate"
    printf 'deb\n' > "$root/usr/share/aethergate/package-format"
    install -Dm644 "$repo/LICENSE" "$root/usr/share/doc/aethergate/copyright"
    mkdir -p "$work/debian" "$root/DEBIAN"
    cat > "$work/debian/control" <<'EOF'
Source: aethergate

Package: aethergate
Architecture: amd64
Description: Native FINAL FANTASY XIV launcher front end
EOF
    dependencies=$(cd "$work" && dpkg-shlibdeps -O -e"$root/usr/bin/ffxiv-native-launcher")
    [[ $dependencies == shlibs:Depends=?* ]]
    cat > "$root/DEBIAN/control" <<EOF
Package: aethergate
Version: $native_version-1
Architecture: amd64
Maintainer: Aethergate contributors
Section: games
Priority: optional
Depends: ${dependencies#shlibs:Depends=}, libfontconfig1, libvulkan1, libwayland-client0
Recommends: curl, xdg-desktop-portal, xkb-data
Homepage: https://github.com/Sirphh/Final-Fantasy-14-Launcher
Description: Native FINAL FANTASY XIV launcher front end
 Starts the game through your configured external launcher.
EOF
    dpkg-deb --root-owner-group --build "$root" "$output/aethergate_${version}-1_amd64.deb"
}

build_appimage() {
    local root="$work/Aethergate.AppDir" lib package soname
    local tool="$work/appimagetool" runtime="$work/runtime-x86_64"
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

    stage_files "$root"
    install -Dm644 "$repo/LICENSE" "$root/usr/share/doc/aethergate/LICENSE"
    cp "$root/usr/share/applications/aethergate.desktop" "$root/aethergate.desktop"
    cp "$repo/assets/crystal.png" "$root/aethergate.png"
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
    chmod 755 "$root/AppRun"

    mkdir -p "$root/usr/lib"
    for soname in "${!bundled_libraries[@]}"; do
        package=${bundled_libraries[$soname]}
        lib=$(ldconfig -p | awk -v soname="$soname" '$1 == soname && !found++ {print $NF}')
        install -m644 "$lib" "$root/usr/lib/$soname"
        install -Dm644 "/usr/share/doc/$package/copyright" "$root/usr/share/doc/$package/copyright"
    done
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
        --runtime-file "$runtime" "$root" "$output/Aethergate-$version-x86_64.AppImage"
}

build_rpm() {
    local top="$work/rpm" root="$work/rpm-files"
    stage_files "$root"
    install -d "$root/usr/share/aethergate"
    printf 'rpm\n' > "$root/usr/share/aethergate/package-format"
    install -Dm644 "$repo/LICENSE" "$root/usr/share/licenses/aethergate/LICENSE"
    rpmbuild -bb --target x86_64 \
        --define "_topdir $top" \
        --define "aethergate_version $native_version" \
        --define "aethergate_files $root" "$repo/packaging/aethergate.spec"
    cp "$top/RPMS/x86_64/aethergate-$native_version-1.x86_64.rpm" "$output/aethergate-$version-1.x86_64.rpm"
}

case "$format" in
    debian) build_deb; build_appimage ;;
    rpm) build_rpm ;;
    *) printf 'Unknown package format: %s\n' "$format" >&2; exit 2 ;;
esac
