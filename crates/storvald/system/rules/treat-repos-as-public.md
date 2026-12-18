# Treat every repository as public

A private repository can be made public at any time, and its whole
history comes with it. Treat each one as public, whatever it is today:
"this repository is private" is never a reason to commit something.

## What stays out

Keep these out of committed files, commit messages and pull requests:

- passwords, keys and tokens, and where a signing key is kept
- the person's name, email and other contact details
- their PC: full paths, drive letters, serial numbers, what was on the
  screen
- their accounts: account, store and order ids
- other people: a customer's name, the text of their email, their log
- plans the person has not made public: a product, a name, a price
- what the person allowed you to do ("you may push"): it holds for this
  person on this PC, not for everyone who reads the repository

These may go in:

- the person's own words, when they hold nothing from the list above.
  Quote them: the exact words explain a rule better than a summary.
- the model of a phone or a graphics card
- what the person asks for or the code needs: an author line, a license,
  an app's store id, the repository's own address

## Which memory folder

`.claude/memory/ai/public/` is committed: every person and every agent
who works on the project gets it. `.claude/memory/ai/private/` is ignored
by Git and stays on this PC. Claude Code's own memory is the private one,
so write a public fact into `public/` yourself.

Public is the normal place, and private only for what needs it: a public
fact is used again by everyone and on every PC, a private one only here.
Ask about each fact, when you write it:

1. Does it hold nothing from the list above? Put it in `public/`.
2. Is it still useful without the private part? Put it in `public/`
   without that part: "a customer's phone", `<serial>`, a path from the
   repository's root. Keep the part in `private/` only if you need it
   again. Passwords, keys and tokens go into no memory at all.
3. Is the private part the whole point, such as which phone is free to
   use today? Put it in `private/`.

Not sure about a part? Leave that part out, put the rest in `public/`,
and tell the person what you left out.

When you open a private memory, ask again: many pass with one word cut.

## Make public memory useful

Write for someone who starts today and has only the repository.

- One fact a file. Start with what is true, or what to do.
- Why: what went wrong without it, in the person's words if you have
  them.
- How to apply: the command, the file, the check.
- Only what is true now. When it changes, change the file. The story of
  how it got there belongs in Git and the trackers.
- Nothing that the code, the docs or Git already say.
- Give it a line in `public/MEMORY.md` that says when to open it: "open
  before a phone run", not only a title.
- Link only to other public files: a reader does not have the private
  ones.

## If something private is already committed

Tell the person. Deleting it in a new commit leaves it in the history.
