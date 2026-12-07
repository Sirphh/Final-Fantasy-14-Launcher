#!/usr/bin/env bash
# Sourced by XLM. Ordinary Steam launches follow its normal startup path.
aethergate_xlm_launch() {
    local arg socket=''
    for arg in "$@"; do
        case "$arg" in
            --aethergate-steam-bridge=*) socket=${arg#*=}; break ;;
        esac
    done
    [[ -n "$socket" ]] || return 0
    case "${STEAM_COMPAT_APP_ID:-}" in
        39210|312060) ;;
        *) exit 2 ;;
    esac
    exec "$tooldir/aethergate/steam-bridge" --steam-bridge "$socket"
    exit 2
}
aethergate_xlm_launch "$@"
unset -f aethergate_xlm_launch
