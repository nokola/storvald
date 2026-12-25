"""Prints the crates of this repository whose version is not on crates.io yet, as
`cargo publish` takes them: `-p gogo-ui -p turbodot`. Nothing: all are there.

Says when crates.io has no version of a crate at all: its first one takes a token,
so a person publishes it (CONTRIBUTING.md). Until then this stops when others are
new, because they may need it.

    python3 scripts/new-crates.py [<index>]

`<index>` is the address of crates.io's index, or a folder like it in a test.
"""

import json
import pathlib
import subprocess
import sys
import urllib.error
import urllib.request

index = sys.argv[1] if len(sys.argv) > 1 else "https://index.crates.io"


def place_of(name):
    """Where the index has the crate `name`: `tu/rb/turbodot`."""
    if len(name) <= 2:
        return f"{len(name)}/{name}"
    if len(name) == 3:
        return f"3/{name[0]}/{name}"
    return f"{name[:2]}/{name[2:4]}/{name}"


def published(name):
    """The versions of the crate `name` that are on crates.io. Those marked as
    not to use are there too: no version is ever free again."""
    place = f"{index}/{place_of(name)}"
    if not index.startswith("https:"):
        file = pathlib.Path(place)
        lines = file.read_text(encoding="utf-8") if file.exists() else ""
    else:
        try:
            with urllib.request.urlopen(place, timeout=30) as answer:
                lines = answer.read().decode("utf-8")
        except urllib.error.HTTPError as why:
            if why.code != 404:
                raise
            lines = ""
    return [json.loads(line)["vers"] for line in lines.splitlines()]


about = subprocess.run(["cargo", "metadata", "--no-deps", "--format-version", "1"], check=True, capture_output=True).stdout
new, first = [], []
for crate in sorted(json.loads(about)["packages"], key=lambda crate: crate["name"]):
    if crate["publish"] == []:
        continue
    versions = published(crate["name"])
    if not versions:
        first.append(crate["name"])
    elif crate["version"] not in versions:
        new.append(f"-p {crate['name']}")
for name in first:
    print(f"`{name}` is not on crates.io. Publish its first version yourself: `cargo publish -p {name}`.", file=sys.stderr)
if first and new:
    sys.exit(1)
print(" ".join(new))
