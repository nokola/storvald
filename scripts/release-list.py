"""Writes what a Storvald reads of a release to find its updates
(crates/turbodot/src/updates/release.rs, docs/todo-updates.md/UP9), into the
folder `<dist>` with the release's files:

    latest.version.txt    program: 428
                          system: 7

    latest.jsonl          {"version":"0.6.0","build":428,"commit":"...","changes":{...},"programs":{...}}
                          {"system":{"version":7,"rules":{...},"skills":{...}}}

`programs` says each system's zip, and `changes` the changelog and its
section for this version. `system` is Storvald's rules and skills
(crates/storvald/system), with the count of their changes as their version
(scripts/system-version.sh).
scripts/sign.sh adds the last line of `latest.jsonl`: its signature.

Fields and lines are only ever added: every Storvald out there reads these,
and passes over what it does not know.

    python3 scripts/release-list.py program <dist> <before> <build> <commit> <system version>
    python3 scripts/release-list.py system <dist> <before> <system version>
    python3 scripts/release-list.py notes <dist> <file> <first words>

`<before>` is the `latest.jsonl` of the release this one replaces, which may
be missing for `program`: rules and skills newer than this commit's stay.
`system` replaces them alone, and prints `new`; or `kept`, and writes
nothing, when the release has them already. `notes` writes the release's
text for GitHub's page: what changed, from the changelog.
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


def section_of(changelog: str, version: str) -> str:
    """What the changelog says under `## <version>`."""
    parts = re.split(r"^## (.*)$", changelog.replace("\r\n", "\n"), flags=re.M)
    text = dict(zip(parts[1::2], parts[2::2])).get(version, "").strip()
    if not text:
        sys.exit(f'{CHANGELOG} says nothing under "## {version}"')
    return text


def carried_system(version: int) -> str:
    """The line with this commit's rules and skills.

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
    return line_of({"system": {"version": version, "rules": rules, "skills": skills}})


def lines_of(list_file: pathlib.Path) -> tuple[str | None, str | None]:
    """The lines of a list that say its programs, and its rules and skills."""
    if not list_file.is_file():
        return None, None
    lines = read(list_file).split("\n")
    return lines[0], next((line for line in lines if line.startswith('{"system":')), None)


def write(dist: pathlib.Path, programs: str, system: str) -> None:
    (dist / "latest.jsonl").write_bytes(f"{programs}\n{system}\n".encode("utf-8"))
    numbers = f"program: {json.loads(programs)['build']}\nsystem: {json.loads(system)['system']['version']}\n"
    (dist / "latest.version.txt").write_bytes(numbers.encode("ascii"))


def as_new_as(system: str | None, version: int) -> str | None:
    """The line `system`, when its set is of `version` or newer."""
    return system if system and version <= json.loads(system)["system"]["version"] < FIRST_TIME else None


def main(what: str, dist: pathlib.Path, *rest: str) -> None:
    if what == "program":
        before, build, commit, set_version = pathlib.Path(rest[0]), int(rest[1]), rest[2], int(rest[3])
        version = of_workspace("version")
        section_of(read(ROOT / CHANGELOG), version)
        shutil.copyfile(ROOT / CHANGELOG, dist / CHANGELOG)
        zips = {file.stem.removeprefix("storvald-"): file_entry(file) for file in sorted(dist.glob("storvald-*.zip"))}
        if not zips:
            sys.exit(f"no storvald-*.zip in {dist}")
        changes = {"section": version, **file_entry(dist / CHANGELOG)}
        programs = line_of({"version": version, "build": build, "commit": commit, "changes": changes, "programs": zips})
        write(dist, programs, as_new_as(lines_of(before)[1], set_version) or carried_system(set_version))
    elif what == "system":
        programs, system = lines_of(pathlib.Path(rest[0]))
        if programs is None or as_new_as(system, int(rest[1])):
            print("kept")
            return
        write(dist, programs, carried_system(int(rest[1])))
        print("new")
    elif what == "notes":
        programs = json.loads(lines_of(dist / "latest.jsonl")[0])
        version = programs["version"]
        # The place GitHub gives a heading: `## 0.6.0` is `#060`.
        place = re.sub(r"[^\w\- ]", "", version.lower()).replace(" ", "-")
        page = f"{of_workspace('repository')}/blob/{programs['commit']}/{CHANGELOG}#{place}"
        text = f"{rest[1]}\n\n## What changed\n\n{section_of(read(dist / CHANGELOG), version)}\n\n[{CHANGELOG}]({page})\n"
        pathlib.Path(rest[0]).write_bytes(text.encode("utf-8"))
    else:
        sys.exit(__doc__)


if __name__ == "__main__":
    main(sys.argv[1], pathlib.Path(sys.argv[2]), *sys.argv[3:])
