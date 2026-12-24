#!/bin/sh
# Puts each program in dist/ called `$1` and a system
# (`storvald-windows-x64.exe`) in a zip of its own, called `$2` and that system
# (`storvald-windows-x64.zip`), under its plain name, `storvald.exe`
# (scripts/zip-program.py). dist/ holds the zips alone then.
#
# Run by scripts/publish-release.sh and scripts/publish-rinko.sh.
set -eu
program=$1
zip=$2
# download-artifact hands each program over as it was, or in a zip.
for packed in dist/*.zip; do
    [ -e "$packed" ] || continue
    unzip -o -q "$packed" -d dist
    rm "$packed"
done
for built in "dist/$program"-*; do
    if [ ! -e "$built" ]; then
        echo "no $program for any system in dist/" >&2
        exit 1
    fi
    # storvald-windows-x64.exe: windows-x64, run as storvald.exe
    system=$(basename "$built" .exe | sed "s/^$program-//")
    case "$built" in
        *.exe) plain=$program.exe ;;
        *) plain=$program ;;
    esac
    python3 scripts/zip-program.py "$built" "$plain" "dist/$zip-$system.zip"
    rm "$built"
done
