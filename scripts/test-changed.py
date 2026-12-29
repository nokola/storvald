"""Runs the tests that your changes can break, and no others.

    python3 scripts/test-changed.py

Your changes are what differs from `origin/main`: committed or not, new files
too. Needed because Rinko's own tests take most of an hour, and most changes
can break few of them.

Before you send a change, run every test (CONTRIBUTING.md): TESTS below is
written by hand, and can leave one out.
"""

import os
import subprocess
import sys
import time

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))

MADE_CODE = ["rinko --lib", "rinko --test same_as_rustc", "rinko --test build"]
RUNS_LIVE = ["rinko --lib", "rinko --test live"]
# TurboDot's part of a program that runs live. scripts/test-all.py does not
# build these tests: they need the feature `live`, which no crate here turns
# on. GitHub runs them in a step of their own (.github/workflows/test.yml).
LIVE_LOOP = "turbodot --features live --lib -- live::"

# What a path starts with, and the tests for it: words after `cargo test -p`.
# The first line that fits counts. A path that fits none: scripts/test-all.py.
TESTS = [
    ("crates/rinko/src/shorten", MADE_CODE),
    ("crates/rinko/src/code", MADE_CODE),
    ("crates/rinko/src/build_folder", RUNS_LIVE),
    ("crates/rinko/src/build", MADE_CODE),
    ("crates/rinko/src/steps", MADE_CODE),
    ("crates/rinko/src/world", MADE_CODE),
    ("crates/rinko/src/layouts", MADE_CODE),
    ("crates/rinko/src/project", RUNS_LIVE),
    ("crates/rinko/src/session", RUNS_LIVE),
    ("crates/rinko/src/ask", ["rinko --lib", "rinko --test ask"]),
    ("crates/rinko/src/testing", ["rinko --lib", "rinko --test testing"]),
    ("crates/rinko/src/player_", RUNS_LIVE + ["rinko --test player_build"]),
    *[(f"crates/rinko/tests/{name}/", [f"rinko --test {name}"]) for name in ("ask", "build", "circles", "live", "player_build", "project_open", "same_as_rustc", "speed", "testing")],
    ("crates/rinko/README.md", []),
    ("crates/rinko/", ["rinko"]),
    # One after another: they share one stop signal.
    ("crates/rinko-player/", ["rinko-player -- --test-threads=1", "rinko --test live"]),
    ("crates/rinko-talk/", ["rinko-talk", "rinko --test live", "storvald"]),
    ("crates/gogo-edit/", ["gogo-edit", "gogo-ui", "turbodot", "storvald"]),
    ("crates/gogo-ui/", ["gogo-ui", "gogo-text", "gogo-wgpu", "turbodot", "storvald"]),
    ("crates/storvald/", ["storvald"]),
    ("crates/turbodot/src/live", [LIVE_LOOP, "scripts/test-all.py"]),
    ("crates/turbodot/src/program/live_change.rs", [LIVE_LOOP, "scripts/test-all.py"]),
    ("docs/todo-", []),
    # TurboDot with Storvald: that turns on the feature this test needs.
    ("docs/", ["gogo-ui --test docs_examples --test docs_tables", "turbodot -p storvald --test asset_errors", "storvald --test suite -- docs_copy:: catalog_copy::"]),
    ("README.md", ["gogo-ui --test docs_examples", "storvald --test suite -- examples::"]),
    ("CHANGELOG.md", ["storvald --test suite -- changelog::"]),
    ("CONTRIBUTING.md", []),
    (".claude/", ["storvald --test suite -- agent_copies::"]),
    ("templates/", ["storvald --test suite -- templates::"]),
    (".github/", []),
    ("website/", []),
]
EVERYTHING = "scripts/test-all.py"


def changed_files():
    """Lists the files that differ from `origin/main`, deleted ones too."""
    changed = ["git", "diff", "--name-only", "--no-renames", "--merge-base", "origin/main"]
    new = ["git", "ls-files", "--others", "--exclude-standard"]
    return [file for command in (changed, new) for file in subprocess.run(command, cwd=ROOT, check=True, stdout=subprocess.PIPE, text=True, encoding="utf-8").stdout.splitlines()]


def tests_of(file):
    return next((tests for start, tests in TESTS if file.startswith(start)), [EVERYTHING])


def is_part_of(one, other):
    """`rinko --lib` is a part of `rinko`, and everything has all but Rinko's own
    and those that need a feature."""
    return one != other and (one.startswith(other + " ") or other == EVERYTHING and one.split()[0] != "rinko" and "--features" not in one)


def run(tests):
    """Returns whether they passed."""
    words = [sys.executable, EVERYTHING] if tests == EVERYTHING else ["cargo", "test", "--no-fail-fast", "-p", *tests.split()]
    print(f"\n== {' '.join(words)}", flush=True)
    # GitHub makes 100 random edits in a test of Rinko's, which takes minutes.
    return subprocess.run(words, cwd=ROOT, env={"RINKO_EDITS": "10", **os.environ}).returncode == 0


def main():
    files_of = {}
    for file in changed_files():
        for tests in tests_of(file):
            files_of.setdefault(tests, []).append(file)
    needed = [one for one in files_of if not any(is_part_of(one, other) for other in files_of)]
    for tests in needed:
        first, *others = files_of[tests]
        print(f"{tests}: for {first}" + (f" and {len(others)} more" if others else ""))
    if not needed:
        print("No test covers what you changed.")
        return
    # Whole crates together: one by one, cargo would build what they share for each.
    crates = [one for one in needed if " " not in one and one != EVERYTHING]
    runs = [one for one in needed if one not in crates] + ([" -p ".join(crates)] if crates else [])
    start = time.time()
    failed = [tests for tests in runs if not run(tests)]
    print(f"\nran in {time.time() - start:.0f} s, " + (f"FAILED: {', '.join(failed)}" if failed else "all passed"))
    sys.exit(1 if failed else 0)


if __name__ == "__main__":
    main()
