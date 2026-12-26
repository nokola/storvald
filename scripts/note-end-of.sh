#!/bin/sh
# Writes the last lines of each of the files "$@" that is there as an error note
# on the run's page: anyone can read a run's notes, only admins its log.
set -eu
for file in "$@"; do
    [ -f "$file" ] || continue
    # GitHub keeps 4,096 characters of a note, and the end says how it went.
    text=$(tail -n 45 "$file" | tail -c 4000 | tr -d '\r' | sed 's/%/%25/g' | awk '{ printf "%s%%0A", $0 }')
    # Not `echo`: that of `sh` ends the note at a `\n` in the text.
    printf '::error title=%s::%s\n' "$(basename "$file")" "$text"
done
