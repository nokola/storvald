#!/bin/sh
# Publishes the programs in dist/ as the GitHub release `$1` (`edge`), build
# number `$2`: with `latest.json`, which says each program's size and SHA-256,
# and its signature `latest.json.sig`. Every Storvald reads these two to
# find its updates (crates/storvald/src/update_check.rs,
# docs/todo-updates.md/UP2, UP9). The rules and skills go in too
# (`system.json`, scripts/publish-system.sh).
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

version=$(sed -n 's/^version = "\(.*\)"$/\1/p' Cargo.toml | head -n 1)
{
    printf '{"version":"%s","build":%s,"commit":"%s","files":{' "$version" "$build" "$GITHUB_SHA"
    first=1
    for file in dist/storvald-*; do
        name=$(basename "$file")
        # storvald-windows-x64.exe: windows-x64
        system=$(echo "$name" | sed 's/^storvald-//; s/\.exe$//')
        [ "$first" = 1 ] || printf ','
        first=0
        printf '"%s":{"name":"%s","size":%s,"sha256":"%s"}' "$system" "$name" "$(wc -c < "$file" | tr -d ' ')" "$(sha256sum "$file" | cut -d ' ' -f 1)"
    done
    printf '}}'
} > dist/latest.json

sh scripts/sign.sh dist/latest.json
# The rules and skills too, which a release made again would lose.
sh scripts/publish-system.sh "$channel" dist

gh release delete "$channel" --yes --cleanup-tag 2>/dev/null || true
gh release create "$channel" dist/* --target "$GITHUB_SHA" --prerelease \
    --title "Edge: build $build" \
    --notes "Storvald $version, build $build, from $GITHUB_SHA: each push to main whose tests pass. Storvald updates itself from here when \"Early versions\" is on in its settings."
