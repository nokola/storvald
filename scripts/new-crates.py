"""Prints the crates of this repository whose version is not on crates.io yet, as
`cargo publish` takes them: `-p gogo-ui -p turbodot`. Nothing: all are there.

Says when crates.io has no version of a crate at all: its first one takes a token,
so a person publishes it (CONTRIBUTING.md). Until then this stops when others are
new, because they may need it.

Stops too when others are new and a crate with a version of its own has changed
since that was published: they would get the old one.

    python3 scripts/new-crates.py [<index> <packages>]

`<index>` and `<packages>` are the addresses of crates.io's index and of its
packages, or folders like them in a test.
"""

import io
import json
import pathlib
import subprocess
import sys
import tarfile
import tomllib
import urllib.error
import urllib.request

index, packages = sys.argv[1:] or ("https://index.crates.io", "https://static.crates.io/crates")


def place_of(name):
    """Where the index has the crate `name`: `tu/rb/turbodot`."""
    if len(name) <= 2:
        return f"{len(name)}/{name}"
    if len(name) == 3:
        return f"3/{name[0]}/{name}"
    return f"{name[:2]}/{name[2:4]}/{name}"


def fetch(place):
    """What is at this address or in this file, or None when nothing is."""
    if not place.startswith("https:"):
        file = pathlib.Path(place)
        return file.read_bytes() if file.exists() else None
    try:
        with urllib.request.urlopen(place, timeout=30) as answer:
            return answer.read()
    except urllib.error.HTTPError as why:
        if why.code != 404:
            raise
        return None


def published(name):
    """The versions of the crate `name` that are on crates.io. Those marked as
    not to use are there too: no version is ever free again."""
    lines = fetch(f"{index}/{place_of(name)}") or b""
    return [json.loads(line)["vers"] for line in lines.splitlines()]


def code_in(folder):
    """The files of a crate's folder that a build reads."""
    files = [folder / "Cargo.toml", *(file for file in folder.glob("src/**/*") if file.is_file())]
    return {file.relative_to(folder).as_posix(): file.read_bytes() for file in files}


def code_published(name, version):
    """The same, of the package that is on crates.io."""
    package = fetch(f"{packages}/{name}/{name}-{version}.crate")
    with tarfile.open(fileobj=io.BytesIO(package)) as files:
        code = {file.name.split("/", 1)[1]: files.extractfile(file).read() for file in files if file.isfile()}
    # Cargo writes a `Cargo.toml` of its own into it.
    code["Cargo.toml"] = code["Cargo.toml.orig"]
    return {path: text for path, text in code.items() if path == "Cargo.toml" or path.startswith("src/")}


shared = tomllib.loads(pathlib.Path("Cargo.toml").read_text(encoding="utf-8"))["workspace"]["package"]["version"]
about = subprocess.run(["cargo", "metadata", "--no-deps", "--format-version", "1"], check=True, capture_output=True).stdout
new, first, changed = [], [], []
for crate in sorted(json.loads(about)["packages"], key=lambda crate: crate["name"]):
    if crate["publish"] == []:
        continue
    versions = published(crate["name"])
    if not versions:
        first.append(crate["name"])
    elif crate["version"] not in versions:
        new.append(f"-p {crate['name']}")
    elif crate["version"] != shared and code_in(pathlib.Path(crate["manifest_path"]).parent) != code_published(crate["name"], crate["version"]):
        changed.append(crate)
for name in first:
    print(f"`{name}` is not on crates.io. Publish its first version yourself: `cargo publish -p {name}`.", file=sys.stderr)
if new:
    for crate in changed:
        print(f"`{crate['name']}` {crate['version']} is on crates.io with other code. Raise `version` in its Cargo.toml.", file=sys.stderr)
if new and (first or changed):
    sys.exit(1)
print(" ".join(new))
