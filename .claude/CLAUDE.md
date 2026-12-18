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
- `memory/ai/public/`: facts for everyone who works here, committed.

When two disagree, the person's wins.

Treat this repository as public, whatever it is today. A fact belongs in
`memory/ai/public/`, with a line in its `MEMORY.md`, unless it holds a
key, the person's name or email, their PC (paths, drives, serial
numbers), their accounts or a customer. Then leave that part out, or
keep the fact in `private/`. The person's own words are fine to quote.
Write it for someone who starts today and has only this repository.

@memory/human/MEMORY.md
@memory/ai/public/MEMORY.md
