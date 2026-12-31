#!/usr/bin/env bash
# Run one independent check suite from the repository root.
set -euo pipefail

fail() { printf '%s\n' "$*" >&2; exit 1; }

# Each package must build without the other frontend's toolkit.
reject_dependencies() {
    local package=$1 pattern=$2 tree
    tree=$(cargo tree --locked -p "$package" -e normal,build --prefix none)
    if grep -E "$pattern" <<<"$tree"; then
        fail "$package must not depend on the packages above."
    fi
}

check_package() {
    cargo clippy --locked -p "$1" --all-targets -- -D warnings
    cargo test --locked -p "$1"
    cargo build --locked -p "$1"
}

case "${1:-}" in
    lint)
        python3 .github/scripts/release.py check
        python3 -B -m unittest discover -s .github/scripts
        shellcheck .github/scripts/*.sh packaging/*.sh
        desktop-file-validate packaging/*.desktop
        cargo fmt --all --check
        ;;
    core)
        reject_dependencies aethergate-core '^(gpui|cxx-qt|winit|wayland-client|x11rb)'
        check_package aethergate-core
        RUSTDOCFLAGS='-D warnings' cargo doc --locked -p aethergate-core --no-deps
        ;;
    gpui)
        reject_dependencies ffxiv-native-launcher '^(cxx-qt|qt-build)'
        check_package ffxiv-native-launcher
        # These draw the interface without a display. The feature never reaches a release.
        cargo clippy --locked -p ffxiv-native-launcher --all-targets --features ui-tests -- -D warnings
        cargo test --locked -p ffxiv-native-launcher --features ui-tests
        cargo test --locked -p ffxiv-native-launcher --no-default-features
        ;;
    qml)
        reject_dependencies aethergate-qml '^gpui'
        version=$(qmake6 -query QT_VERSION)
        printf 'Using Qt %s\n' "$version"
        check_package aethergate-qml
        # Older linters lack the type information to understand Qt's own modules.
        if [[ $(printf '%s\n' 6.8 "$version" | sort -V | head -n1) == 6.8 ]]; then
            "$(qmake6 -query QT_INSTALL_BINS)/qmllint" -W 0 -I apps/qml/tooling \
                -i apps/qml/ui/qmldir apps/qml/ui/*.qml
        fi
        ;;
    *) fail "Usage: $0 {lint|core|gpui|qml}" ;;
esac
