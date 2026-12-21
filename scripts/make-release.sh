#!/bin/sh
# Makes the GitHub release `$1` anew, at commit `$2` and titled `$3`, from the
# files in dist/ and the text in notes.md. What follows is for
# `gh release create`: `--prerelease`, `--latest`.
#
# GitHub refuses a workflow a release at a commit whose workflow files are not
# those of main now ("Resource not accessible by integration"): a push that
# came meanwhile changed one. By then the old release is deleted. The new one is
# then made at main's newest commit, with the same files: which commit they were
# built from, `latest.jsonl` says.
#
# Run by scripts/publish-release.sh and .github/workflows/stable.yml. Needs
# `gh` and GH_TOKEN.
set -eu
release=$1
commit=$2
title=$3
shift 3
gh release delete "$release" --yes --cleanup-tag 2>/dev/null || true
if why=$(gh release create "$release" dist/* --target "$commit" --title "$title" --notes-file notes.md "$@" 2>&1); then
    printf '%s\n' "$why"
    exit 0
fi
echo "::notice::$release is made at main's newest commit, not at $commit: $(printf '%s' "$why" | tail -n 5 | tr '\n' ' ')"
gh release delete "$release" --yes --cleanup-tag 2>/dev/null || true
gh release create "$release" dist/* --title "$title" --notes-file notes.md "$@"
