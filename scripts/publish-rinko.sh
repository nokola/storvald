#!/bin/sh
# Puts the Rinkos in dist/ (`rinko-windows-x64.exe`) into the GitHub release
# `$1`, each in a zip of its own as Storvald's programs are, and into its
# signed list: a Storvald gets the one for its system when a person first runs
# a project live, and newer ones while it runs (crates/storvald/src/kept_rinko.rs).
#
# A system whose Rinko is not in dist/ holds nothing up: its Storvalds keep the
# one they have. Run again at the same commit, this adds it.
#
# A zip has the version in its name (`rinko-12-windows-x64.zip`). Needed because
# a Storvald that has read the list from before a publish would else download a
# zip with another sum.
#
# Run by .github/workflows/rinko.yml. Needs `gh`, `openssl` 3, `python3`,
# GH_TOKEN, and the signing key in STORVALD_UPDATE_KEY (scripts/sign.sh). With no
# key it publishes nothing.
set -eu
release=$1
if [ -z "${STORVALD_UPDATE_KEY:-}" ]; then
    echo "::notice::No STORVALD_UPDATE_KEY secret: nothing is published"
    exit 0
fi
before=$(mktemp -d)
if ! gh release download "$release" --pattern latest.jsonl --dir "$before"; then
    echo "::error::$release has no list yet. Run this again once a push to main has published it."
    exit 1
fi
version=$(sh scripts/rinko-version.sh)
if ! why=$(sh scripts/zip-programs.sh rinko "rinko-$version" 2>&1); then
    echo "::error::$why"
    exit 1
fi
said=$(python3 scripts/release-list.py rinko dist "$before/latest.jsonl" "$version")
echo "$said"
[ "$said" = new ] || exit 0
sh scripts/sign.sh dist/latest.jsonl
python3 scripts/release-list.py rinko-zips "$before" > "$before/zips.txt"
python3 scripts/release-list.py rinko-zips dist > "$before/new-zips.txt"
# The zips first, then the list, then the numbers: each sends a Storvald to the
# one before it. The zips of the version before go last.
grep -vxFf "$before/zips.txt" "$before/new-zips.txt" | while read -r zip; do
    gh release upload "$release" "dist/$zip" --clobber
done
gh release upload "$release" dist/latest.jsonl --clobber
gh release upload "$release" dist/latest.version.txt --clobber
grep -vxFf "$before/new-zips.txt" "$before/zips.txt" | while read -r zip; do
    gh release delete-asset "$release" "$zip" --yes
done
