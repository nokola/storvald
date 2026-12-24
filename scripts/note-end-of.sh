#!/bin/sh
# Writes the last lines of each of the files "$@" that is there as an error note
# on the run's page: anyone can read a run's notes, only admins its log.
set -eu
for file in "$@"; do
    [ -f "$file" ] || continue
    text=$(tail -n 45 "$file" | tr -d '\r' | sed 's/%/%25/g' | awk '{ printf "%s%%0A", $0 }')
    echo "::error title=$(basename "$file")::$text"
done
