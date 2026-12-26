"""Has Rinko read every function, constant and static of Storvald, of the crates that it
uses and of Rust's own library: also those that no program calls. Then has it make all
code of a Storvald with Rinko in it, as for a live run, and runs nothing of that.

    python3 scripts/library-bodies.py [crate]... [--jobs 4] [--write]

`live` as a crate: the second part alone.

rustc has compiled all this, so what Rinko refuses there it reads wrong. Exits with 1
when it refuses something that `crates/rinko/tests/library_not_passing.txt` lacks, and
when it refuses no more what that file has: so the file stays true. It is for Windows:
other systems have other crates. `--write` writes it anew.
"""

import argparse
import os
import pathlib
import subprocess
import sys

import known_failures

ROOT = pathlib.Path(__file__).resolve().parent.parent
KNOWN = ROOT / "crates/rinko/tests/library_not_passing.txt"
ABOUT = "# What Rinko does not read right in Storvald and the crates that it uses, on Windows: `scripts/library-bodies.py`.\n"
PLACE = pathlib.Path(os.environ.get("CARGO_TARGET_DIR", ROOT / "target")) / "library-bodies"


def main():
    asked = argparse.ArgumentParser()
    asked.add_argument("crates", nargs="*")
    asked.add_argument("--jobs", type=int, default=os.cpu_count() or 4)
    asked.add_argument("--write", action="store_true")
    asked = asked.parse_args()

    failed = {}
    for part in ["sweep", "live"]:
        crates = [name for name in asked.crates if (name == "live") == (part == "live")]
        if crates or not asked.crates:
            failed.update(found_by(part, [] if part == "live" else crates, asked.jobs))
    tried = lambda name: not asked.crates or name.split("::")[0] in asked.crates
    if asked.write:
        known_failures.write(KNOWN, ABOUT, failed, tried)
    elif not known_failures.is_as_known(KNOWN, failed, tried):
        sys.exit(1)


def found_by(part, crates, jobs):
    """What this test of `crates/rinko/tests/build/sweep.rs` lists."""
    PLACE.mkdir(parents=True, exist_ok=True)
    found, said = PLACE / f"{part}.txt", PLACE / f"{part}-said.txt"
    found.unlink(missing_ok=True)
    env = {
        **os.environ,
        "RINKO_SWEEP": ";".join([str(ROOT / "crates/storvald"), str(PLACE), *crates]),
        "RINKO_SWEEP_LIST": str(found),
        "RAYON_NUM_THREADS": str(jobs),
        "CARGO_BUILD_JOBS": str(jobs),
    }
    test = ["cargo", "test", "--release", "-p", "rinko", "--test", "build", f"sweep::{part}", "--", "--ignored", "--nocapture"]
    # What it prints is long, and the list says all of it.
    with open(said, "wb") as file:
        ended = subprocess.run(test, cwd=ROOT, env=env, stdout=file)
    if ended.returncode or not found.exists():
        print("\n".join(said.read_text(encoding="utf-8", errors="replace").splitlines()[-30:]))
        sys.exit(f"`sweep::{part}` did not end well.")
    return known_failures.read(found)


main()
