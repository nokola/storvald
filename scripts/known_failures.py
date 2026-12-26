"""What does not pass today, in a file: a line for each, with its name, what becomes
of it and why, and a tab between. Used by `rustc-tests.py`,
`crates-tests.py` and `library-bodies.py`.

`failed`: {name: (what became of it, why)}. `tried`: says of a name whether this run
was to run it.
"""

import pathlib


def read(file):
    """{name: (what becomes of it, why)}"""
    lines = file.read_text(encoding="utf-8").splitlines() if file.exists() else []
    parts = [line.split("\t") for line in lines if line and not line.startswith("#")]
    return {name: (kind, why) for name, kind, why in parts}


def write(file: pathlib.Path, about, failed, tried):
    """`about`: the first line. Lines that this run did not try stay."""
    kept = {name: said for name, said in read(file).items() if not tried(name)}
    lines = [f"{name}\t{kind}\t{why}\n" for name, (kind, why) in sorted({**kept, **failed}.items())]
    file.write_text(about + "".join(lines), encoding="utf-8", newline="\n")


def shown(lines, most):
    """These lines, or the first of them and how many there are more."""
    lines = [line[:300] for line in lines]
    return "\n".join(lines if len(lines) <= most else [*lines[: most - 1], f"... and {len(lines) - most + 1} more"])


def is_as_known(file: pathlib.Path, failed, tried):
    """Prints how this run differs from the file. Returns whether it does not.

    In 40 lines at most, because of a run on GitHub everyone can read only its end.
    """
    known = read(file)
    # A refused program that now gives a wrong answer is worse than before.
    new = {name: said for name, said in failed.items() if name not in known or known[name][0] != said[0]}
    gone = [name for name in known if tried(name) and name not in failed]
    if gone:
        print(f"{len(gone)} pass or are gone. Delete their lines in {file.name}:")
        print(shown(sorted(gone), 12))
    if new:
        print(f"{len(new)} do not pass and {file.name} does not say so. A fault to fix, or a line for it:")
        print(shown([f"{name}\t{kind}\t{why}" for name, (kind, why) in sorted(new.items())], 25))
    return not new and not gone
