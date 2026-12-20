"""Writes Storvald's rules and skills (crates/storvald/system) into one JSON
file, for a Storvald that runs to take them (docs/todo-updates.md/UP7):

    {"rules": {"ui-text.md": "# ..."}, "skills": {"doc": "---\\nname: doc\\n..."},
     "version": 1766300000}

A skill is its `SKILL.md` alone, as the program carries it.

Refuses a rule that is not a Markdown file with a title, and a skill whose
head does not name it: Claude Code would skip either, in every Storvald.

    python3 scripts/system-set.py <version> <file>
"""

import json
import pathlib
import sys

SYSTEM = pathlib.Path(__file__).resolve().parent.parent / "crates" / "storvald" / "system"


def read(file: pathlib.Path) -> str:
    # As the file is: the program carries its bytes (`include_str!`).
    with open(file, encoding="utf-8", newline="") as f:
        return f.read()


def main() -> int:
    version, out = int(sys.argv[1]), pathlib.Path(sys.argv[2])
    rules = {file.name: read(file) for file in sorted((SYSTEM / "rules").iterdir())}
    skills = {folder.name: read(folder / "SKILL.md") for folder in sorted((SYSTEM / "skills").iterdir())}
    wrong = [f"rules/{name}: not a Markdown file with a title" for name, text in rules.items() if not name.endswith(".md") or not text.startswith("# ")]
    wrong += [f"skills/{name}/SKILL.md: its head does not name it" for name, text in skills.items() if not text.startswith(f"---\nname: {name}\n")]
    if wrong:
        print("\n".join(wrong), file=sys.stderr)
        return 1
    text = json.dumps({"version": version, "rules": rules, "skills": skills}, ensure_ascii=False, sort_keys=True, separators=(",", ":"))
    out.write_bytes(text.encode("utf-8"))
    return 0


if __name__ == "__main__":
    sys.exit(main())
