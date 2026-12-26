#!/bin/sh
# Waits until the workflow `test` has ended for the commit `$1`, and stops unless
# all its tests passed. A Mac GitHub had none of holds nothing up, as in that
# workflow's job `publish`.
#
#     sh scripts/wait-for-tests.sh <commit>
#
# Run by .github/workflows/publish.yml, for up to two hours. Needs `gh`.
set -eu
tries=${TRIES:-240}
not_there=0
while :; do
    run=$(gh run list --workflow test.yml --commit "$1" --limit 1 --json databaseId,status --jq '.[] | "\(.databaseId) \(.status)"')
    case "$run" in *" completed") break ;; esac
    # GitHub needs a moment to start a run, and some pushes start none.
    [ -n "$run" ] && not_there=0 || not_there=$((not_there + 1))
    if [ "$not_there" -ge "${NOT_THERE:-10}" ]; then
        echo "::error::No tests ran for $1: a push of website pages or trackers alone starts none. Actions, \"test\", \"Run workflow\", then run this one again."
        exit 1
    fi
    tries=$((tries - 1))
    if [ "$tries" -le 0 ]; then
        echo "::error::The tests of $1 have not ended."
        exit 1
    fi
    sleep "${PAUSE:-30}"
done
# `publish` puts Storvald on the releases page, and tests nothing.
bad=$(gh run view "${run% *}" --json jobs --jq '.jobs[] | "\(.conclusion) \(.name)"' | grep -Ev '^(success|skipped) |^cancelled [a-z]+-mac|^[a-z_]* publish$' || true)
if [ -n "$bad" ]; then
    echo "::error::Not published, because tests did not pass: $(echo "$bad" | tr '\n' ';')"
    exit 1
fi
