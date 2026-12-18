# Treat every repository as public

A private repository can be made public at any time, and its whole
history comes with it. Treat each one as public, whatever it is today:
"this repository is private" is never a reason to commit something.

Keep these out of committed files, commit messages and pull requests:

- passwords, keys and tokens
- the person's name, email and other contact details
- their PC: full paths, drive letters, device names
- their accounts: account, store and order ids

The exception is what the person asks for or the code needs, such as an
author line, a license or an app's store id.

A fact you need later that holds one of these goes into
`.claude/memory/ai/private/`, which Git ignores. Passwords, keys and
tokens go into no memory at all.

If you find one of these already committed, tell the person. Deleting
it in a new commit leaves it in the history.
