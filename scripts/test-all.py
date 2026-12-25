"""Runs every test but Rinko's own, several test programs at once.

Needed because `cargo test` runs the test programs one after another: 168 s on
a PC with 16 cores, for the same tests.

    python3 scripts/test-all.py

Builds first, then runs the programs as cargo does: each in its crate's
folder. The docs' examples (`cargo test --doc`) run beside them. A program
still running after LIMIT_S is stopped, and counts as failed. Those that took
longest in the run before start first, so none runs on alone at the end.

GPU tests (`#[ignore]`) stay out: many devices at once have frozen a run.
For those: `cargo test --no-fail-fast -- --include-ignored`.

Writes what each program said to `target/test-all.log`. Exits with 1 when a
test failed, a program was stopped, or nothing was built.
"""

import json
import os
import re
import shutil
import subprocess
import sys
import threading
import time
from concurrent.futures import ThreadPoolExecutor

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
LOG = os.path.join(ROOT, "target", "test-all.log")
CORES = os.cpu_count() or 4
# Together they ask for as many threads as `cargo test` gives one program.
THREADS_EACH = 4
AT_ONCE = max(1, CORES // THREADS_EACH)
# Storvald's has most of the tests: with four threads it runs on alone at the end.
# The player's tests share one stop signal, so they run one after another.
THREADS_OF = {"storvald/suite": CORES, "rinko-player/rinko_player": 1}
LIMIT_S = 180

lock = threading.Lock()


def run(name, command, folder, env, log):
    """Runs one test program to its end, or stops it after LIMIT_S.

    Returns its name, whether it passed, its seconds, and its tests that
    passed, failed and were ignored."""
    start = time.time()
    child = subprocess.Popen(command, cwd=folder, env=env, stdin=subprocess.DEVNULL, stdout=subprocess.PIPE, stderr=subprocess.STDOUT, text=True, encoding="utf-8", errors="replace")
    was_stopped = False
    try:
        text = child.communicate(timeout=LIMIT_S)[0]
    except subprocess.TimeoutExpired:
        was_stopped = True
        if os.name == "nt":
            # The programs it started too: they hold its output open.
            subprocess.run(["taskkill", "/T", "/F", "/PID", str(child.pid)], capture_output=True)
        else:
            child.kill()
        text = child.communicate()[0] + f"\nSTOPPED after {LIMIT_S} s\n"
    seconds = time.time() - start
    sums = [[int(count) for count in found] for found in re.findall(r"^test result: \w+\. (\d+) passed; (\d+) failed; (\d+) ignored", text, re.M)]
    did_pass = child.returncode == 0 and not was_stopped and bool(sums)
    with lock:
        log.write(f"--- {name}, {seconds:.1f} s\n{text}\n")
        if not did_pass:
            # From cargo's list of what failed on, not the hundreds that passed.
            said = text[text.find("\nfailures:\n") + 1:] if "\nfailures:\n" in text else text[-4000:]
            print(f"FAILED {name}\n{said}", flush=True)
    return (name, did_pass, seconds, *(sum(counts[at] for counts in sums) for at in range(3)))


def seconds_before():
    """Reads how long each program took in the run before.

    Returns seconds by name, empty when there was no run."""
    try:
        with open(LOG, encoding="utf-8") as log:
            return {name: float(seconds) for name, seconds in re.findall(r"^--- (.+), ([\d.]+) s$", log.read(), re.M)}
    except FileNotFoundError:
        return {}


def main():
    env = dict(os.environ)
    if os.name == "nt":
        # Many Direct3D 12 devices at once have frozen a test run.
        env.setdefault("WGPU_BACKEND", "vulkan")
    start = time.time()
    built = subprocess.run(["cargo", "test", "--no-run", "--message-format=json-render-diagnostics"], cwd=ROOT, env=env, stdout=subprocess.PIPE, text=True, encoding="utf-8")
    programs = []
    for line in built.stdout.splitlines():
        row = json.loads(line) if line.startswith("{") else {}
        if row.get("reason") == "compiler-artifact" and row.get("executable") and row["profile"]["test"]:
            folder = os.path.dirname(row["manifest_path"])
            programs.append((f"{os.path.basename(folder)}/{row['target']['name']}", row["executable"], folder))
    print(f"built {len(programs)} test programs in {time.time() - start:.0f} s", flush=True)
    if built.returncode or not programs:
        sys.exit(1)

    before = seconds_before()
    # A new program first too: nobody knows how long it takes.
    programs.sort(key=lambda program: -before.get(program[0], LIMIT_S))
    start = time.time()
    cargo = shutil.which("cargo")
    with open(LOG, "w", encoding="utf-8", newline="\n") as log:
        with ThreadPoolExecutor(1) as beside, ThreadPoolExecutor(AT_ONCE) as pool:
            docs = beside.submit(run, "docs' examples", ["cargo", "test", "--doc", "--no-fail-fast"], ROOT, env, log)
            # As cargo starts them: it names itself and the crate's folder.
            ran = list(pool.map(lambda program: run(program[0], [program[1], f"--test-threads={THREADS_OF.get(program[0], THREADS_EACH)}"], program[2], dict(env, CARGO=cargo, CARGO_MANIFEST_DIR=program[2]), log), programs))
            ran.append(docs.result())
    failed = [name for name, did_pass, *_ in ran if not did_pass]
    slowest = sorted(ran, key=lambda one: -one[2])[:5]
    print("slowest: " + ", ".join(f"{one[0]} {one[2]:.0f} s" for one in slowest))
    print(f"ran in {time.time() - start:.0f} s, one after another {sum(one[2] for one in ran):.0f} s")
    print(f"{sum(one[3] for one in ran)} passed, {sum(one[4] for one in ran)} failed, {sum(one[5] for one in ran)} ignored" + (f"; FAILED: {', '.join(failed)}" if failed else ""))
    sys.exit(1 if failed else 0)


if __name__ == "__main__":
    main()
