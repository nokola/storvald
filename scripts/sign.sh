#!/bin/sh
# Signs the list `$1` with Storvald's update key: adds its last line,
# `{"signature":"<hex>"}`, over every byte above it. Every Storvald checks it
# before it takes anything from the list (crates/turbodot/src/updates/release.rs).
#
# To change the key, a list carries a second such line, signed with the new
# key over the same bytes: a Storvald takes a list when any of its
# signatures fits the key it knows.
#
# Needs `openssl` 3 and the key in STORVALD_UPDATE_KEY: the PEM text of an
# ed25519 key, whose public half the program carries.
set -eu
key=$(mktemp)
trap 'rm -f "$key"' EXIT
printf '%s\n' "$STORVALD_UPDATE_KEY" > "$key"
signature=$(openssl pkeyutl -sign -inkey "$key" -rawin -in "$1" | od -An -v -tx1 | tr -d ' \n')
# 64 bytes, as every ed25519 signature: the pipe above hides an `openssl`
# that failed.
if [ "${#signature}" -ne 128 ]; then
    echo "$1 could not be signed" >&2
    exit 1
fi
printf '{"signature":"%s"}\n' "$signature" >> "$1"
