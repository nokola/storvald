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
- `memory/ai/`: your memory.

When two disagree, the person's wins.

This repository is public. A fact about the person (their name, email
or words), their PC (paths, drives, devices) or their accounts (account
and store ids) goes into a file whose name ends in `.private.md`, which
Git ignores. Facts about the code are public.

@memory/human/MEMORY.md
