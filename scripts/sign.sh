#!/bin/sh
# Signs `$1` with Storvald's update key: writes `$1.sig`, which every Storvald
# checks before it takes `$1` (crates/storvald/src/update_check.rs).
#
# Needs `openssl` 3 and the key in STORVALD_UPDATE_KEY: the PEM text of an
# ed25519 key, whose public half the program carries.
set -eu
key=$(mktemp)
printf '%s\n' "$STORVALD_UPDATE_KEY" > "$key"
openssl pkeyutl -sign -inkey "$key" -rawin -in "$1" -out "$1.sig"
rm -f "$key"
