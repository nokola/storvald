#!/bin/sh
# Prints how many commits on main changed one of the folders "$@": the version
# of a part of a release that comes from them. A part with a larger one is
# newer.
#
# Needed as one number that every workflow gets from the same commit. It stays
# while nothing in the folders changes: every Storvald takes a new number as a
# new part.
#
# Needs every commit (`fetch-depth: 0`): in a checkout of the last one alone it
# would be 1.
#
# WARNING: it must never go down. If main's history is ever made anew, add the
# last number published.
set -eu
cut_at=$(git rev-parse --git-path shallow)
if [ -f "$cut_at" ] && git rev-list --max-parents=0 HEAD | grep -qxFf "$cut_at"; then
    echo "scripts/count-changes.sh: commits are missing from this checkout (fetch-depth: 0)" >&2
    exit 1
fi
git rev-list --count --first-parent HEAD -- "$@"
