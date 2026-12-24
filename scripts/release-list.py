"""Writes what a Storvald reads of a release to find its updates
(crates/turbodot/src/updates/release.rs, docs/todo-updates.md/UP9), into the
folder `<dist>` with the release's files:

    latest.version.txt    program: 428
                          system: 7
                          rinko: 12

    latest.jsonl          {"version":"0.6.0","build":428,"commit":"...","changes":{...},"programs":{...}}
                          {"system":{"version":7,"rules":{...},"skills":{...}}}
                          {"rinko":{"version":12,"programs":{...}}}

The first line's `programs` says each system's zip, and `changes` the
changelog and its section for this version. The lines below it are the
release's parts, each with a version of its own: the count of its changes
(scripts/count-changes.sh). `system` is Storvald's rules and skills
(crates/storvald/system), `rinko` the program that runs a project live
(crates/rinko), a zip a system. scripts/sign.sh adds the last line of
`latest.jsonl`: its signature.

Fields and lines are only ever added: every Storvald out there reads these,
and passes over what it does not know.

    python3 scripts/release-list.py program <dist> <before> <build> <commit> <system version>
    python3 scripts/release-list.py system <dist> <before> <system version>
    python3 scripts/release-list.py rinko <dist> <before> <rinko version>
    python3 scripts/release-list.py rinko-zips <dist>
    python3 scripts/release-list.py check <dist>
    python3 scripts/release-list.py notes <dist> <file> <first words>

`<before>` is the `latest.jsonl` of the release this one replaces, which may
be missing for `program`: its parts stay, but for rules and skills older than
this commit's. `system` and `rinko` replace that part alone, and print `new`; or
`kept`, and write nothing, when the release has it already. `rinko` adds a
system that was missing to the version that is there.

`rinko-zips` prints the names of Rinko's zips in the list, a line each. `check`
stops when a file the list names is not there as it says. `notes` writes the
release's text for GitHub's page: what changed, from the changelog.
"""

import hashlib
import json
import pathlib
import re
import shutil
import sys

ROOT = pathlib.Path(__file__).resolve().parent.parent
SYSTEM = ROOT / "crates" / "storvald" / "system"
CHANGELOG = "CHANGELOG.md"
# The first sets published had the time of their commit for a version, in
# seconds. Each is older than every set that is counted.
FIRST_TIME = 1_000_000_000


def read(file: pathlib.Path) -> str:
    # As the file is: the program carries its bytes (`include_str!`).
    with open(file, encoding="utf-8", newline="") as f:
        return f.read()


def line_of(value: dict) -> str:
    return json.dumps(value, ensure_ascii=False, separators=(",", ":"))


def of_workspace(name: str) -> str:
    """The workspace's `version` or `repository`, from Cargo.toml."""
    return re.search(rf'^{name} = "(.*)"$', read(ROOT / "Cargo.toml"), re.M).group(1)


def file_entry(file: pathlib.Path) -> dict:
    data = file.read_bytes()
    return {"name": file.name, "size": len(data), "sha256": hashlib.sha256(data).hexdigest()}


def zips_in(dist: pathlib.Path, start: str) -> dict:
    """The entry of each zip whose name starts with `start`, by its system."""
    zips = {file.stem.removeprefix(start): file_entry(file) for file in sorted(dist.glob(f"{start}*.zip"))}
    if not zips:
        sys.exit(f"no {start}*.zip in {dist}")
    return zips


def section_of(changelog: str, version: str) -> str:
    """What the changelog says under `## <version>`."""
    parts = re.split(r"^## (.*)$", changelog.replace("\r\n", "\n"), flags=re.M)
    text = dict(zip(parts[1::2], parts[2::2])).get(version, "").strip()
    if not text:
        sys.exit(f'{CHANGELOG} says nothing under "## {version}"')
    return text


def carried_system(version: int) -> dict:
    """This commit's rules and skills.

    A skill is its `SKILL.md` alone, as the program carries it. Refuses a
    rule that is not a Markdown file with a title, and a skill whose head
    does not name it: Claude Code would skip either, in every Storvald.
    """
    rules = {file.name: read(file) for file in sorted((SYSTEM / "rules").iterdir())}
    skills = {folder.name: read(folder / "SKILL.md") for folder in sorted((SYSTEM / "skills").iterdir())}
    wrong = [f"rules/{name}: not a Markdown file with a title" for name, text in rules.items() if not name.endswith(".md") or not text.startswith("# ")]
    wrong += [f"skills/{name}/SKILL.md: its head does not name it" for name, text in skills.items() if not text.startswith(f"---\nname: {name}\n")]
    if wrong:
        sys.exit("\n".join(wrong))
    return {"version": version, "rules": rules, "skills": skills}


def read_list(file: pathlib.Path) -> tuple[dict | None, dict]:
    """What the list `file` says of the programs, and its parts by their names.

    With no such file there is neither.
    """
    if not file.is_file():
        return None, {}
    programs, *lines = [json.loads(line) for line in read(file).split("\n") if line]
    parts = {name: said for line in lines for name, said in line.items() if name != "signature"}
    return programs, parts


def write(dist: pathlib.Path, programs: dict, parts: dict) -> None:
    lines = [programs, *({name: said} for name, said in parts.items())]
    (dist / "latest.jsonl").write_bytes("".join(f"{line_of(line)}\n" for line in lines).encode("utf-8"))
    numbers = {"program": programs["build"], **{name: said["version"] for name, said in parts.items()}}
    (dist / "latest.version.txt").write_bytes("".join(f"{name}: {number}\n" for name, number in numbers.items()).encode("ascii"))


def has(system: dict | None, version: int) -> bool:
    """Whether `system` is a set of `version` or newer."""
    return system is not None and version <= system["version"] < FIRST_TIME


def with_new_rinko(published: dict | None, version: int, dist: pathlib.Path) -> dict | None:
    """Rinko's part with the zips in `dist`, of `version`.

    None when `published`, the part of the release, has all of them or is
    newer. A zip that is there stays: Storvalds have its sum.
    """
    zips = zips_in(dist, f"rinko-{version}-")
    if published and published["version"] == version:
        zips |= published["programs"]
    is_older = published is not None and version < published["version"]
    part = {"version": version, "programs": zips}
    return None if is_older or part == published else part


def check(dist: pathlib.Path) -> None:
    programs, parts = read_list(dist / "latest.jsonl")
    entries = [programs["changes"], *programs["programs"].values(), *parts.get("rinko", {}).get("programs", {}).values()]
    for entry in entries:
        file = dist / entry["name"]
        if not file.is_file():
            sys.exit(f"{entry['name']} is missing")
        if file_entry(file)["sha256"] != entry["sha256"]:
            sys.exit(f"{entry['name']} is not the one the list names")


def main(what: str, dist: pathlib.Path, *rest: str) -> None:
    if what == "program":
        build, commit, set_version = int(rest[1]), rest[2], int(rest[3])
        version = of_workspace("version")
        section_of(read(ROOT / CHANGELOG), version)
        shutil.copyfile(ROOT / CHANGELOG, dist / CHANGELOG)
        changes = {"section": version, **file_entry(dist / CHANGELOG)}
        programs = {"version": version, "build": build, "commit": commit, "changes": changes, "programs": zips_in(dist, "storvald-")}
        _, parts = read_list(pathlib.Path(rest[0]))
        if not has(parts.get("system"), set_version):
            parts["system"] = carried_system(set_version)
        write(dist, programs, parts)
    elif what in ("system", "rinko"):
        programs, parts = read_list(pathlib.Path(rest[0]))
        version = int(rest[1])
        if what == "system":
            new = None if has(parts.get("system"), version) else carried_system(version)
        else:
            new = with_new_rinko(parts.get("rinko"), version, dist)
        if programs is None or new is None:
            print("kept")
            return
        write(dist, programs, {**parts, what: new})
        print("new")
    elif what == "rinko-zips":
        _, parts = read_list(dist / "latest.jsonl")
        for zip in parts.get("rinko", {}).get("programs", {}).values():
            print(zip["name"])
    elif what == "check":
        check(dist)
    elif what == "notes":
        programs, _ = read_list(dist / "latest.jsonl")
        version = programs["version"]
        # The place GitHub gives a heading: `## 0.6.0` is `#060`.
        place = re.sub(r"[^\w\- ]", "", version.lower()).replace(" ", "-")
        page = f"{of_workspace('repository')}/blob/{programs['commit']}/{CHANGELOG}#{place}"
        text = f"{rest[1]}\n\n## What changed\n\n{section_of(read(dist / CHANGELOG), version)}\n\n[{CHANGELOG}]({page})\n"
        pathlib.Path(rest[0]).write_bytes(text.encode("utf-8"))
    else:
        sys.exit(__doc__)


if __name__ == "__main__":
    # A shell reads what it prints: no `\r` at a line's end, on Windows too.
    sys.stdout.reconfigure(newline="\n")
    main(sys.argv[1], pathlib.Path(sys.argv[2]), *sys.argv[3:])
