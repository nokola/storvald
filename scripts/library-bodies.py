"""Has Rinko read every function, constant and static of the crates that Storvald uses,
and of Rust's own library: also those that no program of a test calls.

    python3 scripts/library-bodies.py [crate]... [--jobs 4] [--write]

rustc has compiled these crates, so what Rinko refuses there it reads wrong. Exits with 1
when it refuses one that `crates/rinko/tests/library_not_passing.txt` lacks, and when it
reads one of that file: so the file stays true. It is for Windows: other systems have
other crates. `--write` writes it anew.
"""

import argparse
import os
import pathlib
import subprocess
import sys

import known_failures

ROOT = pathlib.Path(__file__).resolve().parent.parent
KNOWN = ROOT / "crates/rinko/tests/library_not_passing.txt"
ABOUT = "# What Rinko does not read right in the crates that Storvald uses, on Windows: `scripts/library-bodies.py`.\n"
PLACE = pathlib.Path(os.environ.get("CARGO_TARGET_DIR", ROOT / "target")) / "library-bodies"


def main():
    asked = argparse.ArgumentParser()
    asked.add_argument("crates", nargs="*")
    asked.add_argument("--jobs", type=int, default=os.cpu_count() or 4)
    asked.add_argument("--write", action="store_true")
    asked = asked.parse_args()

    PLACE.mkdir(parents=True, exist_ok=True)
    found = PLACE / "list.txt"
    found.unlink(missing_ok=True)
    env = {
        **os.environ,
        "RINKO_SWEEP": ";".join([str(ROOT / "crates/storvald"), str(PLACE), *asked.crates]),
        "RINKO_SWEEP_LIST": str(found),
        "RAYON_NUM_THREADS": str(asked.jobs),
    }
    test = ["cargo", "test", "--release", "-p", "rinko", "--test", "build", "sweep::sweep", "--", "--ignored", "--nocapture"]
    # What it prints is long, and the list says all of it.
    with open(PLACE / "said.txt", "wb") as said:
        ended = subprocess.run(test, cwd=ROOT, env=env, stdout=said)
    if ended.returncode or not found.exists():
        print("\n".join((PLACE / "said.txt").read_text(encoding="utf-8", errors="replace").splitlines()[-30:]))
        sys.exit("The sweep did not end well.")

    failed = known_failures.read(found)
    tried = lambda name: not asked.crates or name.split("::")[0] in asked.crates
    if asked.write:
        known_failures.write(KNOWN, ABOUT, failed, tried)
    elif not known_failures.is_as_known(KNOWN, failed, tried):
        sys.exit(1)


main()
