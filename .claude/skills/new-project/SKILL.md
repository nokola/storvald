---
name: new-project
description: Make a new game or app in an empty folder from one of Storvald's templates. Use it when a message asks for a new game or app and names a template, or when the person wants to start one from nothing.
---

# A new project from a template

The templates are folders of `templates/` in Storvald's repository:
`turbodot-app`, `turbodot-game`, `html`, `godot`, `unreal`, `other`. Each has a
`recipe.md`; the TurboDot ones are also a program that runs.

## 1. Get the template

Into a folder outside the project (`$TEMP` or `/tmp`), here `<temp>`:

```sh
git clone --depth 1 --filter=blob:none --sparse https://github.com/nokola/storvald "<temp>/storvald"
git -C "<temp>/storvald" sparse-checkout set --no-cone "/templates/<template>/"
```

Copy all of `templates/<template>` into the project, the files that start with
a dot too, but not `recipe.md`. The project may have a `.gitignore` already:
keep its lines and add the template's.

It cannot be fetched: say why, and stop. Don't write a template from memory.

## 2. Follow its `recipe.md`

Read it whole first. Where it and this file differ, it is right.

## 3. In every project

- **Ask** only what the first version depends on and the description and goals
  leave open: at most 3 questions, together, before you build. Nothing is open:
  ask nothing.
- **`CLAUDE.md`** at the top of the project: what it is; the goals in the
  person's own words, to measure each decision against; how to build, run and
  test it. Every later session reads it. No goals: ask for the one that matters
  most.
- **The first version is small and works**: one thing a person can do, from
  start to end. Try it yourself, as a person would, before you say it works.
- **`.storvald/run.txt`**: one line, the command that runs the project from its
  folder. Storvald's **Run** button starts it.
- **Git**: `git init` if there is no repository. Commit the template as it
  came, then the first version. `.gitignore` has the build's output,
  `.claude/settings.local.json` and `.claude/memory/ai/private/`. No push and no
  repository on the web before the person asks.
- **Delete** `<temp>/storvald`.

End in a few lines: what it does now, "press **Run**", and the two or three
next steps you would take.
