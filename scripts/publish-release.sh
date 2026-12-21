#!/bin/sh
# Publishes the programs in dist/ as the GitHub release `$1` (`edge`), build
# number `$2`: each in a zip of its own under its plain name, `storvald.exe`
# in `storvald-windows-x64.zip` (scripts/zip-program.py), with `latest.json`,
# which says each zip's size and SHA-256, and its signature `latest.json.sig`.
# Every Storvald reads these two to find its updates
# (crates/storvald/src/update_check.rs, docs/todo-updates.md/UP2, UP9). The
# rules and skills go in too (`system.json`, scripts/publish-system.sh), and
# the list names their version: a Storvald downloads them only when newer.
#
# Run by .github/workflows/test.yml once every test passed. Needs `gh`,
# `openssl` 3, `python3`, GH_TOKEN, and the signing key in STORVALD_UPDATE_KEY
# (scripts/sign.sh). With no key it publishes nothing: an unsigned release is
# one no Storvald takes.
#
# A release with a build of the same number or a newer one stays: a push
# whose tests ended later than the next one's publishes nothing.
set -eu
channel=$1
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

published=$(gh release download "$channel" --pattern latest.json --output - 2>/dev/null | sed -n 's/.*"build":\([0-9]*\).*/\1/p' || true)
if [ -n "$published" ] && [ "$published" -ge "$build" ]; then
    echo "::notice::$channel has build $published already: build $build is not published"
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

# The rules and skills, which a release made again would lose: this commit's,
# or the release's when those are newer.
run sh scripts/publish-system.sh "$channel" dist
set_version=$(python3 -c 'import json, sys; print(json.load(open(sys.argv[1]))["version"])' dist/system.json)

version=$(sed -n 's/^version = "\(.*\)"$/\1/p' Cargo.toml | head -n 1)
{
    printf '{"version":"%s","build":%s,"commit":"%s","set_version":%s,"zips":{' "$version" "$build" "$GITHUB_SHA" "$set_version"
    first=1
    for zip in dist/storvald-*.zip; do
        name=$(basename "$zip")
        system=$(echo "$name" | sed 's/^storvald-//; s/\.zip$//')
        [ "$first" = 1 ] || printf ','
        first=0
        printf '"%s":{"name":"%s","size":%s,"sha256":"%s"}' "$system" "$name" "$(wc -c < "$zip" | tr -d ' ')" "$(sha256sum "$zip" | cut -d ' ' -f 1)"
    done
    printf '}}'
} > dist/latest.json

run sh scripts/sign.sh dist/latest.json

gh release delete "$channel" --yes --cleanup-tag 2>&1 || true
run gh release create "$channel" dist/* --target "$GITHUB_SHA" --prerelease \
    --title "Edge: build $build" \
    --notes "Storvald $version, build $build, from $GITHUB_SHA: each push to main whose tests pass. Storvald updates itself from here when \"Early versions\" is on in its settings."
