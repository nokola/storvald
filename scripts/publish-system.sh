#!/bin/sh
# Puts this commit's rules and skills (crates/storvald/system) into the list
# of the GitHub release `$1`, signed again, when they are newer than the
# release's: every Storvald takes them while it runs, with no new program
# (docs/todo-updates.md/UP7).
#
# Their version is the commit's time: the program carries the ones of the
# commit it was built from, with the same number (STORVALD_SET_VERSION).
#
# Run by .github/workflows/system.yml. Needs `gh`, `python3`, GH_TOKEN and
# STORVALD_UPDATE_KEY (scripts/sign.sh).
set -eu
channel=$1
before=$(mktemp -d)
if ! gh release download "$channel" --pattern latest.jsonl --dir "$before"; then
    echo "::notice::$channel has no list yet: the program's publish brings the rules and skills"
    exit 0
fi
mkdir -p dist
said=$(python3 scripts/release-list.py system dist "$before/latest.jsonl" "$(git show -s --format=%ct HEAD)")
echo "$said"
[ "$said" = new ] || exit 0
sh scripts/sign.sh dist/latest.jsonl
# The list first: the numbers send a Storvald to it.
gh release upload "$channel" dist/latest.jsonl --clobber
gh release upload "$channel" dist/latest.version.txt --clobber
