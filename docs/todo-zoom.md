# Zoom with Ctrl + wheel — each part of Storvald at its own size (2026-12-21)

This file exists because the user asked for it on 2026-12-21 (their words
are below), and it needs new words in gogo, which the user agrees to before
they are built. It serves the rule that a design point goes into a tracker
the turn it is said.

How it was produced: from a read of the code (`gogo-ui`'s lay-out, draw,
input and scroll bars; TurboDot's `PageFit` and `Program::wheel`; Storvald's
pages). Nothing was run or measured for it. Every design here is Claude's, and
the user said yes to it on 2026-12-22: "build both" (zoom and the scroll bar of
a strip of tabs, MP33).

Sources of truth it sums up: [REFERENCE.md](REFERENCE.md) (`scale=`,
`on:wheel=`), [todo-storvald-masterplan.md](todo-storvald-masterplan.md) MP32
and MP33, [todo-gogo-tools.md](todo-gogo-tools.md) GT75 (Ctrl over the
preview).

Statuses: <span style='color:red'>TODO</span> /
<span style='color:lightgreen'>DONE</span> /
<span style='color:deepskyblue'>DECIDED</span> /
<span style='color:orange'>LATER</span> (deliberate future work) /
<span style='color:gray'>CUT</span> (decided against).
Flip TODO→DONE keeping the original text; the resolution goes in an indented
sub-line.

## The user's words (2026-12-21)

> - Ctrl+mouse to zoom in things:
>   - if over text, zoom all text in all editors (plain text or markdown)
>   - if over left tree view - zoom the treeview.
>   - if over gogo preview - zoom all gogo previews
>   - same for tab - zoom all tabs
>   - etc etc.
>   - settings - have zoom level for: Text, Project Tree, Tabs, UI Preview,
>     Markdown Preview, Terminal, AI Sessions. I want smooth zoom and
>     fractional font sizes.

## Overview

| id | What the person gets | Status |
|---|---|---|
| ZM1 | gogo: `zoom=` on a box, and `on:zoom=` for Ctrl + wheel over it | <span style='color:red'>TODO</span> DECIDED 2026-12-22 |
| ZM2 | Text, Markdown Preview, Project Tree, Tabs and AI Sessions zoom, each kind everywhere at once, kept between runs | <span style='color:red'>TODO</span> DECIDED 2026-12-22, after ZM1 |
| ZM3 | Terminal zooms, and its program gets the new number of columns once | <span style='color:red'>TODO</span> DECIDED 2026-12-22, after ZM1 |
| ZM4 | UI Preview zooms as a picture does: the page keeps its layout, and pans when it is larger than its pane | <span style='color:red'>TODO</span> DECIDED 2026-12-22 |
| ZM5 | Settings: a "Zoom" part with the seven levels | <span style='color:red'>TODO</span> DECIDED 2026-12-22, after ZM1 |

## What exists today

- Letters keep the fraction of their size, to a quarter pixel (`font_px` in
  `gogo-text`): 13 at 110 % is drawn at 14.25 pixels on a screen at 100 %, not
  at 14.
- Ctrl + wheel scrolls, as the wheel does alone.
- `scale=` makes a box's picture larger and moves nothing around it. It is
  for an animation: the box keeps its room, so its text would be cut.
- A child page can be laid out at a size of its own and drawn smaller, never
  larger (`PageFit`): the preview's Phone, Tablet and Window.

## The points

- <span style='color:red'>TODO</span> **ZM1: `zoom=` and `on:zoom=`.**
  One word on a box makes all in it larger, and the box is laid out again:
  letters, icons, padding, gaps, row heights, corners.
  ```gogo
  Tree lists zoom=1.25, on:zoom=TreeZoomed
  ```
  - `zoom=`: 1 is the size as written. Lines wrap anew and rows get taller,
    as on a screen of another scale. A box in a zoomed box multiplies.
  - `on:zoom=`: the box takes Ctrl + wheel, and hands its page's code the new
    zoom, worked out: a notch is 10 %, a touchpad moves it bit by bit
    (Windows sends a pinch as Ctrl + wheel), 1 is hit exactly on the way, 0.5
    and 3 are the ends. Ctrl+0 with the mouse over the box gives 1. The code
    writes `zoom` where it wants it, so many boxes can share one.
  - It glides to the new size in about 0.1 s, with true letters at each
    step. To measure on a long file: each step makes the letters in view at
    a new size.
  - What is under the mouse stays under the mouse, in a box that scrolls.
  - How: a length is multiplied where it is read (`Resolved::prop`), and so
    are the sizes gogo has of its own (a Button's padding, a Slider's knob).
    Lay-out, draw and input read the same number, so a press lands on what is
    drawn. A page with no `zoom=` does one compare more.
  - Check: each page of the examples with `zoom=2` in a window gives the
    pixels it gives with no zoom in half that window on a screen with twice
    the pixels.
  - Not chosen: a `font_size` for each kind of text. A row would keep its
    height and its icon, and each page would need a line of code for each
    text.
  - BUILT 2026-12-22: `zoom=` and `on:zoom=` as above (`gogo-ui/src/zoom.rs`).
    TurboDot sends Ctrl + wheel, Ctrl+0 and a Mac's pinch (`Program::zoom`), a
    page in a `ChildPage` shows at its box's zoom, and
    `host.ui.set_dock_strips` writes a property on every strip of tabs a
    `Dock` makes. The check is `every_page_zooms`: 565 pages of the docs, the
    examples and Storvald at `zoom=2` draw, and answer presses and drags, as
    they do in half the window at twice the pixels. A page with no zoom counts
    the same work as before (`perf/expected_counts.txt` did not change).
    Not zoomed: how near a finger must be to a Splitter or a small button,
    and an `AdBanner`'s banner. PENDING - how long a step of the glide takes
    on a long file.
- <span style='color:red'>TODO</span> **ZM2: What zooms in Storvald.**
  | Zoom | What it holds |
  |---|---|
  | Text | every file shown as text, a Markdown file as it is written too, with its line numbers and the list of words that opens as one types |
  | Markdown Preview | every Markdown file as it reads |
  | Project Tree | the side pane, the project's name over the tree too |
  | Tabs | the tabs in the title bar and the tabs of files, their strips as high as they need |
  | AI Sessions | the whole chat: what was said, what Claude asks, the box one writes in |

  Over anything else, Ctrl + wheel scrolls, as it does today.
- <span style='color:red'>TODO</span> **ZM3: Terminal.**
  Its letters are drawn by code at one size (`FONT_SIZE` in
  `terminal_draw.rs`). The letters follow the zoom at once; the program in it
  hears of its new columns and rows when the zoom rests, once.
- <span style='color:red'>TODO</span> **ZM4: UI Preview.**
  A zoom to look closer must not change what one looks at, so the page keeps
  its layout and is drawn larger, its letters sharp. 100 % is as today: the
  page fits its pane. Larger than the pane, it pans: with scroll bars, with
  the middle button, and with the wheel where nothing of the page scrolls.
  The point under the mouse stays. 25 % to 800 %.
  - Not chosen: a page laid out anew at each zoom, as a browser does. Under
    Fill its columns would move as one looks closer.
  - Ctrl over the preview is Pick too (GT75): its marks go as the wheel
    turns, until Ctrl is pressed again.
- <span style='color:red'>TODO</span> **ZM5: Settings.**
  Seven lines under "Zoom": Text, Markdown Preview, Project Tree, Tabs, UI
  Preview, Terminal, AI Sessions, each with "-", its percent and "+". A press
  on the percent gives 100 %. A change shows at once in every open page. The
  page scrolls: it is as high as the window today.

## Order

1. ZM1 with its check, then ZM2 with ZM5: five of the seven.
2. ZM3.
3. ZM4.
