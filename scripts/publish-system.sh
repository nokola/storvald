#!/bin/sh
# Puts Storvald's rules and skills (crates/storvald/system) into the folder
# `$2` as one file, `system.json`, signed, for the GitHub release `$1`: the
# ones of this commit, or the ones the release has when those are newer.
# Prints `new` for this commit's, `kept` for the release's.
#
# Their version is the commit's time: the program carries the ones of the
# commit it was built from, with the same number (STORVALD_SET_VERSION), and
# takes a newer set while it runs (docs/todo-updates.md/UP7).
#
# Run by scripts/publish-release.sh and .github/workflows/system.yml. Needs
# `gh`, `python3`, GH_TOKEN and STORVALD_UPDATE_KEY (scripts/sign.sh).
set -eu
channel=$1
dir=$2
version=$(git show -s --format=%ct HEAD)
mkdir -p "$dir"
published=$(gh release download "$channel" --pattern system.json --output - 2>/dev/null | python3 -c 'import json, sys; print(json.load(sys.stdin)["version"])' 2>/dev/null || true)
if [ -n "$published" ] && [ "$published" -ge "$version" ]; then
    gh release download "$channel" --pattern 'system.json*' --dir "$dir" --clobber
    echo kept
    exit 0
fi
python3 scripts/system-set.py "$version" "$dir/system.json"
sh scripts/sign.sh "$dir/system.json"
echo new
