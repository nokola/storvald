"""Runs the tests of crates from crates.io with cargo, then in Rinko: each that passes
with cargo has to pass in Rinko.

    python3 scripts/crates-tests.py [crate]... [--part 1/3] [--jobs 4] [--keep] [--write]

Exits with 1 when one does not pass that `crates/rinko/tests/crates_not_passing.txt`
lacks, and when one of that file passes: so the file stays true. It is for Linux: some
tests are there for other systems only. `--write` writes the lines of these crates anew.

Works in `target/crates-tests`, and deletes each crate there when it is done: together
their builds take more room than a PC of GitHub has. `--keep` leaves them.
"""

import argparse
import json
import os
import pathlib
import re
import shutil
import subprocess
import sys
import tarfile
import threading
import time
import urllib.parse
import urllib.request

import known_failures

ROOT = pathlib.Path(__file__).resolve().parent.parent
KNOWN = ROOT / "crates/rinko/tests/crates_not_passing.txt"
ABOUT = "# Tests of crates that pass with cargo and not in Rinko, on Linux: `scripts/crates-tests.py`.\n"
TARGET = pathlib.Path(os.environ.get("CARGO_TARGET_DIR", ROOT / "target"))
PLACE = TARGET / "crates-tests"
RINKO = TARGET / "release" / ("rinko.exe" if os.name == "nt" else "rinko")
LIMIT_S = 1800

# Each with its version, so that next week's run is the same, and the features that
# its tests want.
CRATES = """
anyhow 1.0.103
approx 0.5.1
async-trait 0.1.92
autocfg 1.5.2
az 1.3.0
base64 0.23.1
bit-set 0.8.0
bitflags 2.13.2
boxcar 0.2.14
bytemuck 1.25.2
bytes 1.12.2
castaway 0.2.4
color 0.3.3
crossbeam-channel 0.5.17
crossbeam-deque 0.8.8
crossbeam-epoch 0.9.21
crossbeam-queue 0.3.14
crossbeam-utils 0.8.23
dashmap 6.2.1
debugid 0.8.0
either 1.19.0
fixedbitset 0.5.9
flate2 1.1.11
float-cmp 0.9.0
glam 0.34.4
hashbrown 0.17.2
heck 0.5.0
http 1.6.0
image 0.25.10
indexmap 2.15.0
itertools 0.15.0
kurbo 0.13.2
log 0.4.35
memchr 2.8.4
num-integer 0.1.47
num-traits 0.2.19
parking_lot 0.13.0
percent-encoding 2.3.2
png 0.18.1
quick-xml 0.42.0
rand 0.8.8
rand_core 0.6.4
rayon 1.12.0
rayon-core 1.13.0
regex 1.13.2
regex-syntax 0.8.12
ron 0.12.3
roxmltree 0.21.3
rustc-hash 2.1.5
scopeguard 1.2.0
semver 1.0.28
serde_json 1.0.157
shlex 2.0.1
smallvec 1.16.7
strsim 0.11.1
thiserror 2.0.24
thread_local 1.1.10
tiff 0.11.3
time 0.3.47 formatting,large-dates,local-offset,macros,parsing,quickcheck,rand,serde-human-readable,serde-well-known
tokio 1.55.0 full,test-util
toml_edit 0.25.22+spec-1.1.0
tracing 0.1.45
tracing-core 0.1.37
tracing-subscriber 0.3.24 env-filter,json
triomphe 0.1.17
ttf-parser 0.25.1
unicode-normalization 0.1.26
unicode-width 0.2.3
url 2.5.9
uuid 1.30.0 v4,v7
winnow 1.0.5
"""

# Files that a crate's tests are built with, and that its package lacks. They are empty
# here: the few tests that read them fail with cargo then, and do not count.
NOT_PACKED = {"image": "tests/images/jpg/portrait_2.jpg", "regex": "tests/fuzz/mod.rs"}


def unpacked(name, version):
    """The crate's folder, as a workspace of its own. Its own `Cargo.lock`, where it
    brings one, names the versions of what its tests use."""
    file = f"{name}-{version}.crate"
    cargo = pathlib.Path(os.environ.get("CARGO_HOME", pathlib.Path.home() / ".cargo"))
    packed = next((cargo / "registry/cache").glob(f"*/{file}"), PLACE / file)
    if not packed.exists():
        address = f"https://static.crates.io/crates/{name}/{urllib.parse.quote(file)}"
        with urllib.request.urlopen(address, timeout=60) as answer:
            packed.write_bytes(answer.read())
    folder = PLACE / f"{name}-{version}"
    shutil.rmtree(folder, ignore_errors=True)
    with tarfile.open(packed) as files:
        files.extractall(PLACE, filter="data")
    # It asks for the Rust that its authors use, which can be too old for Rinko.
    for asks in ("rust-toolchain", "rust-toolchain.toml"):
        (folder / asks).unlink(missing_ok=True)
    manifest = folder / "Cargo.toml"
    text = manifest.read_text(encoding="utf-8")
    if not re.search(r"^\[workspace\]", text, re.M):
        manifest.write_text(text + "\n[workspace]\n", encoding="utf-8", newline="\n")
    if name in NOT_PACKED:
        missing = folder / NOT_PACKED[name]
        missing.parent.mkdir(parents=True, exist_ok=True)
        missing.touch()
    return folder


def said_by(command, folder, env, stdin, stderr):
    """What a program prints until it ends, or until LIMIT_S."""
    child = subprocess.Popen(command, cwd=folder, env=env, stdin=stdin, stdout=subprocess.PIPE, stderr=stderr, text=True, encoding="utf-8", errors="replace", start_new_session=True)

    def stop():
        # The programs that it started too: they hold its output open.
        if os.name == "nt":
            subprocess.run(["taskkill", "/T", "/F", "/PID", str(child.pid)], capture_output=True)
        else:
            os.killpg(child.pid, 9)

    timer = threading.Timer(LIMIT_S, stop)
    timer.start()
    with child:
        said = child.stdout.read()
    timer.cancel()
    return said


def built_programs(folder, features, env):
    """How to name the programs with tests that cargo can build: a package can lack what
    one of them needs, and that keeps the others from running too."""
    said = said_by(["cargo", "build", "--tests", "--keep-going", "--message-format", "json", *features], folder, env, subprocess.DEVNULL, subprocess.DEVNULL)
    news = [json.loads(line) for line in said.splitlines() if line.startswith("{")]
    if news and news[-1].get("success"):
        return ["--tests"]
    built = [one["target"] for one in news if one.get("executable") and one["profile"]["test"]]
    words = [[f"--{one['kind'][0]}", one["name"]] if one["kind"][0] in ("bin", "test") else ["--lib"] for one in built]
    return sum(words, []) or ["--tests"]


def with_cargo(folder, features, jobs):
    """The tests that pass: {(source file, name)}. And what cargo says when it can't
    build them."""
    # A crate that forbids warnings meets the newer ones of this Rust.
    env = {**os.environ, "CARGO_TARGET_DIR": str(folder / "target"), "RUSTFLAGS": "--cap-lints=allow", "RUST_BACKTRACE": "0", "RUST_TEST_THREADS": str(jobs)}
    said = said_by(["cargo", "test", "--no-fail-fast", *built_programs(folder, features, env), *features], folder, env, subprocess.DEVNULL, subprocess.STDOUT)
    found, file, failed = {}, "", set()
    for line in said.splitlines():
        if at := re.match(r"\s+Running (?:unittests )?(\S+) \(", line):
            file = at[1].replace("\\", "/")
        # What a test prints itself can stand before its `ok`, or on lines between.
        elif test := re.match(r"test (\S+)(?: - should panic)? \.\.\. (.*)", line):
            found[file, test[1]] = test[2]
        elif test := re.match(r"    (\S+)$", line):
            failed.add((file, test[1]))
    passed = {test for test, word in found.items() if test not in failed and not word.startswith("ignored") and "FAILED" not in word}
    error = re.search(r"^error.*(?:\n.*){0,4}", said, re.M)
    return passed, None if passed or not error else error[0]


def in_rinko(folder, features, jobs):
    """{(source file, name): (what became of it, why)}"""
    env = {**os.environ, "CARGO_TARGET_DIR": str(folder / "target"), "RINKO_BUILD": str(PLACE / "rinko"), "RUST_BACKTRACE": "0"}
    # It ends when nobody can write to it any more, so it gets a pipe.
    said = said_by([str(RINKO), "test", str(folder), "--once", "--talk", "--test-threads", str(jobs), *features], folder, env, subprocess.PIPE, subprocess.DEVNULL)
    tests, found, troubles, seconds = [], {}, [], {}
    for line in said.splitlines():
        try:
            news = json.loads(line)
        except ValueError:
            continue
        if not isinstance(news, dict):
            continue
        tests = news.get("tests", tests)
        if one := news.get("tested"):
            found[key_of(tests[one["test"]])] = ended(one["outcome"])
            seconds[tests[one["test"]]["name"]] = one["seconds"]
        if (one := news.get("ran")) and one["made_seconds"] + one["ran_seconds"] > 60:
            longest = sorted(seconds, key=seconds.get)[-3:][::-1]
            print(f"    Slow: made in {one['made_seconds']:.0f} s, ran in {one['ran_seconds']:.0f} s. " + ", ".join(f"{name} {seconds[name]:.0f} s" for name in longest))
        if "failed" in news:
            troubles.append(f"    Rinko says: {news['failed']}")
        for mistake in news.get("mistakes", {}).get("all", []):
            place = pathlib.Path(mistake["file"])
            place = place.relative_to(folder) if place.is_relative_to(folder) else place
            troubles.append(f"    Rinko says: {place.as_posix()}:{mistake['line']}: {mistake['text']}")
    # Those of a program that cargo can't build either are among them.
    if troubles:
        print(known_failures.shown(troubles, 8))
    return {**{key_of(test): ("not run", "") for test in tests}, **found}


def key_of(test):
    # `itertools src/lib.rs`: the package, then the file.
    return test["program"].split(" ", 1)[-1], test["name"]


def ended(outcome):
    if outcome == "passed":
        return "passed", ""
    failure = outcome["failed"]
    why = failure.get("why") or ""
    text = " ".join([why, (failure.get("panic") or {}).get("message", "")]).strip()
    kind = "wrong"
    if why.startswith("it crashed"):
        kind = "crashed"
    elif "ran longer" in why:
        kind = "too long"
    elif "Rinko can't run" in text or "does not compile" in text:
        kind = "refused"
    return kind, " | ".join(text.split("\n")).replace("\t", " ")[:200]


def compared(crate, asked):
    """The tests of this crate that pass with cargo alone: {name: (what became of it, why)}."""
    name, version, *features = crate.split()
    features = ["--features", features[0]] if features else []
    folder = unpacked(name, version)
    started = time.time()
    passed, error = with_cargo(folder, features, asked.jobs)
    cargo_s, started = time.time() - started, time.time()
    if error:
        print(f"{name} {version}: cargo can't build its tests: {error}")
        return {name: ("not built", " | ".join(error.split("\n"))[:200])}
    failed = None
    # Twice when one fails: a test that waits for a time can fail on a busy PC.
    for _ in range(2):
        ran = in_rinko(folder, features, asked.jobs)
        now = {test: ran.get(test, ("missing", "")) for test in passed if ran.get(test, ("missing", ""))[0] != "passed"}
        failed = now if failed is None else {test: said for test, said in now.items() if test in failed}
        if not failed:
            break
    print(f"{name} {version}: {len(passed)} pass with cargo, {len(passed) - len(failed)} in Rinko, {cargo_s:.0f} s and {time.time() - started:.0f} s", flush=True)
    if not asked.keep:
        shutil.rmtree(folder, ignore_errors=True)
    return {f"{name} {file} {test}": said for (file, test), said in failed.items()}


def main():
    asked = argparse.ArgumentParser()
    asked.add_argument("crates", nargs="*")
    asked.add_argument("--part", default="1/1")
    asked.add_argument("--jobs", type=int, default=os.cpu_count() or 4)
    asked.add_argument("--keep", action="store_true")
    asked.add_argument("--write", action="store_true")
    asked = asked.parse_args()
    part, parts = map(int, asked.part.split("/"))
    crates = [one for one in CRATES.strip().splitlines() if not asked.crates or one.split()[0] in asked.crates][part - 1 :: parts]

    subprocess.run(["cargo", "build", "--release", "-p", "rinko", "--bin", "rinko"], cwd=ROOT, check=True)
    PLACE.mkdir(parents=True, exist_ok=True)
    failed = {}
    for crate in crates:
        failed.update(compared(crate, asked))
    # Of a crate that cargo can't build, no test was tried.
    here = {crate.split()[0] for crate in crates} - {name for name, (kind, _) in failed.items() if kind == "not built"}
    tried = lambda name: name.split()[0] in here
    if asked.write:
        known_failures.write(KNOWN, ABOUT, failed, tried)
    elif not known_failures.is_as_known(KNOWN, failed, tried):
        sys.exit(1)


main()
