#!/usr/bin/env bash
# Sourced by XLM's prelaunch.d hook. Ordinary Steam starts continue through stock XLM.
aethergate_xlm_launch() {
    local arg socket=''
    for arg in "$@"; do
        case "$arg" in
            --aethergate-socket=*) socket=${arg#*=}; break ;;
        esac
    done
    [[ -n "$socket" ]] || return 0

    # The socket goes away on timeout/cancel. Never fall into the graphical
    # launcher for a request which was explicitly made in companion mode.
    if [[ ${STEAM_COMPAT_APP_ID:-} != 39210 && ${STEAM_COMPAT_APP_ID:-} != 312060 ]]; then
        exit 2
    fi
    if [[ ! -S "$socket" || ! -x "$tooldir/aethergate/xlcore/XIVLauncher.Core" ]]; then
        exit 2
    fi
    export AETHERGATE_XLCORE_SOCKET="$socket"
    export PATH="$tooldir/aethergate/xlcore:$tooldir/xlcore:$PATH"
    exec "$tooldir/xlm" --xlm-updater-disable launch --skip-update \
        --run-as-steam-compat-tool=true --install-directory "$tooldir/aethergate/xlcore"
    exit 2
}
aethergate_xlm_launch "$@"
unset -f aethergate_xlm_launch
