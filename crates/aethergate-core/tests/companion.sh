#!/bin/sh
set -eu
if [ "$1" = "--IsAutologin=false" ]; then
    : > "$HOME/asked"
    shift
fi
[ "$1" = "--aethergate-stdin" ]
account='{"type":"account","id":37}'
capabilities='"login","patch","cancel_prompt"'
if [ "$AETHERGATE_TEST_CASE" = "close_while_signing_out" ]; then
    # The window is closed meanwhile. Only a later build can remove an account.
    /bin/sleep 0.6
    if [ -e "$HOME/closed-once" ]; then capabilities="$capabilities"',"sign_out"'; fi
    : > "$HOME/closed-once"
fi
if [ "$AETHERGATE_TEST_CASE" = "sign_out_and_switch" ]; then
    account='{"type":"account","id":37,"can_save":true}'
    # The first build cannot remove an account. It is updated after the first launch.
    if [ -e "$HOME/asked" ]; then capabilities="$capabilities"',"sign_out"'; fi
fi
printf '%s\n' '{"type":"hello","version":2,"capabilities":['"$capabilities"']}' >&0
IFS= read -r start
if [ "$start" = '{"type":"sign_out","version":2}' ]; then
    : > "$HOME/signed-out"
    printf '%s\n' '{"type":"signed_out"}' >&0
    exit 0
fi
printf '%s\n' "$account" >&0
IFS= read -r account
if [ "$account" = '{"type":"cancel"}' ]; then
    printf '%s\n' '{"type":"cancelled"}' >&0
    exit 0
fi
case "$account" in *'"id":37'*'"fixture-user"'*'"fixture-password"'*) ;; *) exit 1 ;; esac
if [ "$AETHERGATE_TEST_CASE" = "cancel_and_retry_externally" ]; then
    if [ ! -e "$HOME/updating" ]; then
        : > "$HOME/updating"
        printf '%s\n' '{"type":"patch","progress":0.25,"can_cancel":true}' >&0
        IFS= read -r cancel
        [ "$cancel" = '{"type":"cancel"}' ]
        # The patch that it is installing finishes first.
        printf '%s\n' '{"type":"patch","progress":0.5,"can_cancel":true}' >&0
        /bin/sleep 0.6
        printf '%s\n' '{"type":"cancelled"}' >&0
        exit 0
    fi
    printf '%s\n' '{"type":"error","code":"login"}' >&0
    exit 0
fi
if [ "$AETHERGATE_TEST_CASE" = "sign_out_and_switch" ]; then
    case "$account" in *'"save":true'*) ;; *) exit 1 ;; esac
    printf '%s\n' '{"type":"game_started"}' >&0
    /bin/sleep 0.8
    printf '%s\n' '{"type":"finished"}' >&0
    exit 0
fi
case "$account" in *'"save"'*) exit 1 ;; esac
printf '%s\n' '{"type":"otp","id":42}' >&0
IFS= read -r otp
[ "$otp" = '{"type":"otp","id":42,"code":"123456"}' ]
printf '%s\n' '{"type":"patch","progress":0.5,"bytes_per_second":4096,"remaining_bytes":8192}' >&0
/bin/sleep 0.65
printf '%s\n' '{"type":"patch","remaining_bytes":0}' '{"type":"game_started"}' >&0
/bin/sleep 0.65
printf '%s\n' '{"type":"finished"}' >&0
