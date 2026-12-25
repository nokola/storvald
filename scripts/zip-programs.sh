#!/bin/sh
# Puts each system's program in dist/ (`storvald-windows-x64.exe`) in a zip of
# its own (`storvald-windows-x64.zip`), under its plain name, `storvald.exe`
# (scripts/zip-program.py). dist/ holds the zips alone then.
#
# Run by scripts/publish-release.sh.
set -eu
# download-artifact hands each program over as it was, or in a zip.
for packed in dist/*.zip; do
    [ -e "$packed" ] || continue
    unzip -o -q "$packed" -d dist
    rm "$packed"
done
for built in dist/storvald-*; do
    if [ ! -e "$built" ]; then
        echo "no program for any system in dist/" >&2
        exit 1
    fi
    case "$built" in
        *.exe) plain=storvald.exe ;;
        *) plain=storvald ;;
    esac
    python3 scripts/zip-program.py "$built" "$plain" "dist/$(basename "$built" .exe).zip"
    rm "$built"
done
