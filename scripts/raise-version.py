"""Raises the version of Storvald and of the crates that share it.

    python3 scripts/raise-version.py 0.7.2

Changes `version` in Cargo.toml, every line where a crate here names another one,
the command in crates/cargo-turbodot/README.md, and Cargo.lock. CHANGELOG.md gets
a section for it when it has none.

A push of that to main has GitHub publish the crates, once a person approves
(.github/workflows/publish.yml).
"""

import pathlib
import re
import subprocess
import sys

root = pathlib.Path(__file__).resolve().parent.parent
if len(sys.argv) != 2 or not re.fullmatch(r"\d+\.\d+\.\d+", sys.argv[1]):
    sys.exit("Say the new version: python3 scripts/raise-version.py 0.7.2")
new = sys.argv[1]


def change(path, pattern, count=None):
    """Puts `new` in the place of the version that `pattern` has as its second
    group, in the file `path`. Stops unless it is there `count` times."""
    file = root / path
    text = file.read_bytes().decode("utf-8")
    changed, times = re.subn(pattern, lambda found: found[1] + new + found[3], text, flags=re.MULTILINE)
    if count is not None and times != count:
        sys.exit(f"{path}: the version is there {times} times, not {count}.")
    file.write_bytes(changed.encode("utf-8"))


old = re.search(r'^version = "([^"]+)"', (root / "Cargo.toml").read_text(encoding="utf-8"), re.MULTILINE)[1]
if [int(part) for part in new.split(".")] <= [int(part) for part in old.split(".")]:
    sys.exit(f"The version is {old} already.")
same = re.escape(old)
change("Cargo.toml", rf'^(version = ")({same})(")', 1)
for manifest in sorted(root.glob("crates/*/Cargo.toml")):
    path = manifest.relative_to(root).as_posix()
    # Another crate here, with its folder and its version in either order.
    change(path, rf'^([\w-]+ = \{{(?=[^}}]*path = "\.\./)[^}}]*version = ")({same})(")')
change("crates/cargo-turbodot/README.md", rf"(--version )({same})()$", 1)

changelog = root / "CHANGELOG.md"
text = changelog.read_bytes().decode("utf-8")
if f"\n## {new}\n" not in text:
    first = text.index("\n## ")
    changelog.write_bytes(f"{text[:first]}\n## {new}\n{text[first:]}".encode("utf-8"))
    print(f"CHANGELOG.md: write what is new under `## {new}`.")
subprocess.run(["cargo", "update", "--workspace", "--offline"], cwd=root, check=True)
print(f"{old} -> {new}")
