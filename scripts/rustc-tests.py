"""Runs rustc's own small programs with Rinko: those of its `tests/ui` that have to
run and end well, about 2500.

    python3 scripts/rustc-tests.py [words in the name] [--jobs 4] [--from <folder>] [--live] [--write]

`--live`: Rinko runs a Rinko, and that one the programs. The largest program there is to
try it on, and any wrong value in it shows as another list.

Exits with 1 when one does not pass that `crates/rinko/tests/rustc_not_passing.txt`
lacks, and when one of that file passes: so the file stays true. It is for Linux:
other systems have other programs. `--write` writes it anew.

Gets the programs of the installed Rust from its repository, once, into
`target/rustc-tests`. `--from`: a `tests/ui` that is here already.
"""

import argparse
import os
import pathlib
import subprocess
import sys

import known_failures

ROOT = pathlib.Path(__file__).resolve().parent.parent
KNOWN = ROOT / "crates/rinko/tests/rustc_not_passing.txt"
ABOUT = "# rustc's own programs that Rinko does not run right, on Linux: `scripts/rustc-tests.py`.\n"
TARGET = pathlib.Path(os.environ.get("CARGO_TARGET_DIR", ROOT / "target"))
PLACE = TARGET / "rustc-tests"
RELEASE = TARGET / "release"
END = ".exe" if os.name == "nt" else ""


def programs():
    """The folder with the programs of the installed Rust."""
    said = subprocess.run(["rustc", "--version"], cwd=ROOT, check=True, capture_output=True, text=True).stdout
    version = said.split()[1]
    # A beta has no tag of its own.
    branch = "beta" if "beta" in version else version
    folder = PLACE / version
    if not (folder / "tests/ui").exists():
        # Only these files of the newest commit: the whole repository is gigabytes.
        get = ["git", "clone", "--quiet", "--depth", "1", "--branch", branch, "--filter=blob:none", "--sparse"]
        subprocess.run([*get, "https://github.com/rust-lang/rust", str(folder)], check=True)
        subprocess.run(["git", "-C", str(folder), "sparse-checkout", "set", "tests/ui", "tests/auxiliary"], check=True)
    return folder / "tests/ui"


def main():
    asked = argparse.ArgumentParser()
    asked.add_argument("words", nargs="*")
    asked.add_argument("--jobs", type=int, default=os.cpu_count() or 4)
    asked.add_argument("--from", dest="folder")
    asked.add_argument("--live", action="store_true")
    asked.add_argument("--write", action="store_true")
    asked = asked.parse_args()

    folder = asked.folder or programs()
    PLACE.mkdir(parents=True, exist_ok=True)
    found = PLACE / "list.txt"
    found.unlink(missing_ok=True)
    program = "rinko" if asked.live else "rinko-check"
    subprocess.run(["cargo", "build", "--release", "-p", "rinko", "--bin", program], cwd=ROOT, check=True)
    check = [str(RELEASE / (program + END)), *(["run", str(ROOT / "crates/rinko"), "--bin", "rinko-check", "--"] if asked.live else [])]
    # It ends with 1 when any program does not pass: what counts is the list.
    subprocess.run([*check, str(folder), *asked.words, "--checked", "--jobs", str(asked.jobs), "--list", str(found)], cwd=ROOT)
    if not found.exists():
        sys.exit("rinko-check wrote no list")

    failed, names = {}, set()
    for line in found.read_text(encoding="utf-8").splitlines():
        kind, name, *why, _ = line.split("\t")
        names.add(name)
        if kind != "passed":
            failed[name] = (kind, " ".join(why))
    print(f"{len(names)} programs, {len(names) - len(failed)} pass")
    tried = lambda name: not asked.words or name in names
    if asked.write:
        known_failures.write(KNOWN, ABOUT, failed, tried)
    elif not known_failures.is_as_known(KNOWN, failed, tried):
        sys.exit(1)


main()
