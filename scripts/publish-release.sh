#!/bin/sh
# Publishes the programs in dist/ as the GitHub release `$1` (`pre-release`),
# build number `$2`: each in a zip of its own under its plain name, `storvald.exe`
# in `storvald-windows-x64.zip` (scripts/zip-program.py), with the two files
# every Storvald finds its updates by (scripts/release-list.py,
# crates/storvald/src/update_check.rs, docs/todo-updates.md/UP2, UP9):
# `latest.version.txt`, the newest numbers, and `latest.jsonl`, the signed
# list of the zips, with the rules and skills. `CHANGELOG.md` goes in too,
# and its section for this version is the release's text on GitHub.
#
# Run by .github/workflows/test.yml once every test passed. Needs `gh`,
# `openssl` 3, `python3`, GH_TOKEN, and the signing key in STORVALD_UPDATE_KEY
# (scripts/sign.sh). With no key it publishes nothing: an unsigned release is
# one no Storvald takes.
#
# A release with a build of the same number or a newer one stays: a push
# whose tests ended later than the next one's publishes nothing.
set -eu
release=$1
build=$2

# Runs "$@" and shows what it printed. When it fails, says why as an error
# on the run's page, which anyone can read without signing in (a job's log
# needs a sign-in), and stops.
run() {
    if ! output=$("$@" 2>&1); then
        printf '%s\n' "$output"
        echo "::error::$1 $2 $3 failed: $(printf '%s' "$output" | tail -n 5 | tr '\n' ' ')"
        exit 1
    fi
    printf '%s\n' "$output"
}

if [ -z "${STORVALD_UPDATE_KEY:-}" ]; then
    echo "::notice::No STORVALD_UPDATE_KEY secret: nothing is published"
    exit 0
fi

# download-artifact hands each program over as it was, or in a zip.
for zip in dist/*.zip; do
    [ -e "$zip" ] || continue
    unzip -o -q "$zip" -d dist
    rm "$zip"
done

# The release this one replaces: with none yet, both files are missing.
before=$(mktemp -d)
gh release download "$release" --pattern latest.version.txt --pattern latest.jsonl --dir "$before" 2>/dev/null || true
published=$(sed -n 's/^program: //p' "$before/latest.version.txt" 2>/dev/null || true)
if [ -n "$published" ] && [ "$published" -ge "$build" ]; then
    echo "::notice::$release has build $published already: build $build is not published"
    exit 0
fi

for program in dist/storvald-*; do
    name=$(basename "$program")
    # storvald-windows-x64.exe: windows-x64, run as storvald.exe
    system=$(echo "$name" | sed 's/^storvald-//; s/\.exe$//')
    case "$name" in
        *.exe) plain=storvald.exe ;;
        *) plain=storvald ;;
    esac
    run python3 scripts/zip-program.py "$program" "$plain" "dist/storvald-$system.zip"
    rm "$program"
done

if ! system_version=$(sh scripts/system-version.sh 2>&1); then
    echo "::error::$system_version"
    exit 1
fi
run python3 scripts/release-list.py program dist "$before/latest.jsonl" "$build" "$GITHUB_SHA" "$system_version"
run sh scripts/sign.sh dist/latest.jsonl
run python3 scripts/release-list.py notes dist notes.md \
    "Build $build, made from each push to main whose tests pass. Storvald updates itself from here with **Pre-release** picked in Settings, **Updates**."

gh release delete "$release" --yes --cleanup-tag 2>&1 || true
run gh release create "$release" dist/* --target "$GITHUB_SHA" --prerelease \
    --title "Pre-release: build $build" --notes-file notes.md
