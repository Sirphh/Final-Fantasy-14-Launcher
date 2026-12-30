#!/bin/sh
set -eu
[ "$1" = "--aethergate-stdin" ]
printf '%s\n' '{"type":"hello","version":2,"capabilities":["login","patch","cancel_prompt"]}' >&0
IFS= read -r start
printf '%s\n' '{"type":"account","id":37}' >&0
IFS= read -r account
case "$account" in *'"id":37'*'"fixture-user"'*'"fixture-password"'*) ;; *) exit 1 ;; esac
printf '%s\n' '{"type":"otp","id":42}' >&0
IFS= read -r otp
[ "$otp" = '{"type":"otp","id":42,"code":"123456"}' ]
printf '%s\n' '{"type":"patch","progress":0.5,"bytes_per_second":4096,"remaining_bytes":8192}' >&0
/bin/sleep 0.65
printf '%s\n' '{"type":"patch","remaining_bytes":0}' '{"type":"game_started"}' >&0
/bin/sleep 0.65
printf '%s\n' '{"type":"finished"}' >&0
