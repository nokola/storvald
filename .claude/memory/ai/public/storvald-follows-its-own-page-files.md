---
name: storvald-follows-its-own-page-files
description: a save of a file in crates/storvald/ui reaches the Storvald that runs from this folder at once
metadata:
  type: project
---

A Storvald that runs from this repository follows the page files in `crates/storvald/ui/`: each save of a `.gogo` file there shows in its open windows at once. An agent that works in Storvald's own chat or terminal runs inside that program.

**Why:** on 2026-12-29 a save of `ui/settings_page.gogo` without its `TitleBar` ended the running Storvald (a defect in TurboDot, since fixed: `docs/todo-windows.md`, WN18), and the agent's session with it, in the middle of an edit. The running program is the build from before the change, so it meets the new file with the old code.

**How to apply:**
- A save there is a change in the person's open program. So is `git stash`, `git checkout` or `git restore` of those files: each writes them.
- Before a change of a page's structure (a title bar, a box other code reads by name), say so, and make it in as few saves as possible.
- When a session ends in the middle of a tool call, look for `crash.txt` or `crash.before.txt` in Storvald's data folder first, then at `git status` for what reached the files.
- To see a test fail, break Rust code, not a file in `ui/`.
