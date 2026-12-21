#!/bin/sh
# Prints the version of this commit's rules and skills
# (crates/storvald/system): how many commits on main changed them. A set with
# a larger one is newer.
#
# Needed as one number that the program (STORVALD_SET_VERSION) and both
# workflows that publish a set get from the same commit. It stays while no rule
# and no skill changes: every Storvald takes a new number as a new set.
#
# Needs every commit (`fetch-depth: 0`): in a checkout of the last one alone it
# would be 1.
#
# WARNING: it must never go down. If main's history is ever made anew, add the
# last number published.
set -eu
cut_at=$(git rev-parse --git-path shallow)
if [ -f "$cut_at" ] && git rev-list --max-parents=0 HEAD | grep -qxFf "$cut_at"; then
    echo "scripts/system-version.sh: commits are missing from this checkout (fetch-depth: 0)" >&2
    exit 1
fi
git rev-list --count --first-parent HEAD -- crates/storvald/system
