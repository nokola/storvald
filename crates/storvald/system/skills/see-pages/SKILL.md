---
name: see-pages
description: See a `.gogo` page as a picture, or list the mistakes of `.gogo` pages. ONLY when the person asks to see, draw, look at or check a page - never by yourself after a change.
---

# See pages

Storvald's program does both. Its path is in the variable `STORVALD`: write
`"$STORVALD"` in Bash, `& $env:STORVALD` in PowerShell.

A picture costs 500 to 1,500 tokens. Draw what the person asked about, and
again only what you changed since. For "does it still build?", check: it
costs a few words.

## Check

```sh
"$STORVALD" check-pages                # every page of this folder
"$STORVALD" check-pages ui/menu.gogo   # this file, or a folder
```

Prints each mistake with its file and line. Exits 1 when there is one.

## Draw

```sh
"$STORVALD" draw-page ui/menu.gogo --size phone
```

Prints the picture's path: read that file to see the page.

- `--size`: `phone` (412x915), `tablet` (800x1280), `window` (1000x700, when
  you name none) or your own, such as `600x400`. Pick the screen the page is
  for. A long list: a taller one, `412x2000`.
- `--landscape`: a phone or tablet on its side.
- `--theme <name>`, `--arrangement <name>`: draw prints those the page has.
- `--rows <count>`: made-up rows in each list, 3 when you name none.
- `--out <file.png>`: to keep a picture from before a change beside the one
  after. Without it, the same page at the same size takes the last one's place.

The program's code does not run: a list has made-up rows, a text that code
writes is empty, and what code hides may show. Say so when it matters, and
don't repair it.

`STORVALD` is empty, or it knows no such command: tell the person that this
needs Storvald, or a newer one.
