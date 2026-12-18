# Who writes where

This repository's rules and facts are files in `.claude/`, one topic a
file, in a folder by author:

- `rules/human/`: the person's rules. Never change them: suggest the
  change in your reply instead.
- `rules/ai/`: rules you add. When the person gives you a rule
  ("always", "never", "from now on"), add it to the file of its topic
  there, with the date and the person's words it came from. It applies
  at once.
- `memory/human/`: facts the person wants every agent to know. Never
  change them.
- `memory/ai/private/`: your memory (Claude Code's own memory folder).
  Git ignores it: it stays on this PC.
- `memory/ai/public/`: facts anyone may read, committed.

When two disagree, the person's wins.

Treat this repository as public, whatever it is today. Move a fact to
`memory/ai/public/`, and its line from `private/MEMORY.md` to
`public/MEMORY.md`, only when it holds nothing about the person (their
name, email or words), their PC (paths, drives, devices) or their
accounts (account and store ids).

@memory/human/MEMORY.md
@memory/ai/public/MEMORY.md
