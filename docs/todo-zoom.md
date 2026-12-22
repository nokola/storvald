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
| ZM1 | gogo: `zoom=` on a box, and `on:zoom=` for Ctrl + wheel over it | <span style='color:lightgreen'>DONE</span> 2026-12-22 |
| ZM2 | Text, Markdown Preview, Project Tree, Tabs and AI Sessions zoom, each kind everywhere at once, kept between runs | <span style='color:lightgreen'>DONE</span> 2026-12-22 |
| ZM3 | Terminal zooms, and its program gets the new number of columns once | <span style='color:lightgreen'>DONE</span> 2026-12-22 |
| ZM4 | UI Preview zooms as a picture does: the page keeps its layout, and pans when it is larger than its pane | <span style='color:lightgreen'>DONE</span> 2026-12-22 |
| ZM5 | Settings: a "Zoom" part with the seven levels | <span style='color:lightgreen'>DONE</span> 2026-12-22 |
| ZM6 | Settings: how far a notch of the wheel zooms, 4 % at first | <span style='color:lightgreen'>DONE</span> 2026-12-22 |
| ZM7 | Windows: two fingers on a touchpad zoom as far as they move | <span style='color:orange'>LATER</span> |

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

- <span style='color:lightgreen'>DONE</span> **ZM1: `zoom=` and `on:zoom=`.**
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
  - SHIPPED 2026-12-22 (Claude): `zoom=` and `on:zoom=` as above (`gogo-ui/src/zoom.rs`).
    TurboDot sends Ctrl + wheel, Ctrl+0 and a Mac's pinch (`Program::zoom`), a
    page in a `ChildPage` shows at its box's zoom, and
    `host.ui.set_dock_strips` writes a property on every strip of tabs a
    `Dock` makes. The check is `every_page_zooms`: 565 pages of the docs, the
    examples and Storvald at `zoom=2` draw, and answer presses and drags, as
    they do in half the window at twice the pixels. A page with no zoom counts
    the same work as before (`perf/expected_counts.txt` did not change).
    Not zoomed: how near a finger must be to a Splitter or a small button,
    and an `AdBanner`'s banner.
    MEASURED 2026-12-22 (release build, the PC): a frame of the glide takes
    1.0 to 1.3 ms in the middle and 9.8 ms at most, letters of the new size
    made in it, over a Rust file of 12,819 lines and a Markdown file of 6,650,
    at their starts and at their ends.
- <span style='color:lightgreen'>DONE</span> **ZM2: What zooms in Storvald.**
  | Zoom | What it holds |
  |---|---|
  | Text | every file shown as text, a Markdown file as it is written too, with its line numbers and the list of words that opens as one types |
  | Markdown Preview | every Markdown file as it reads |
  | Project Tree | the side pane, the project's name over the tree too |
  | Tabs | the tabs in the title bar and the tabs of files, their strips as high as they need |
  | AI Sessions | the whole chat: what was said, what Claude asks, the box one writes in |

  Over anything else, Ctrl + wheel scrolls, as it does today.
  - SHIPPED 2026-12-22 (Claude): the levels are the program's
    (`ZoomLevels` in `crates/storvald/src/zoom_levels.rs`, in
    `settings.json`), and each page writes them on its boxes in its next frame
    (`ZoomFollower`). A page that comes into view later has its level at once,
    with no glide. A level is written 0.3 s after the last turn of the wheel.
    Checks: `crates/storvald/tests/zoom.rs`, `a_chat_zooms_whole`,
    `a_word_is_picked_from_the_list`.
- <span style='color:lightgreen'>DONE</span> **ZM3: Terminal.**
  Its letters are drawn by code at one size (`FONT_SIZE` in
  `terminal_draw.rs`). The letters follow the zoom at once; the program in it
  hears of its new columns and rows when the zoom rests, once.
  - SHIPPED 2026-12-22 (Claude): it hears 0.25 s after the letters last changed
    their size. Until then the line with the cursor stays in view, moved up
    where the letters are too large for the pane. Ctrl + wheel over a terminal
    goes to no program in it any more. Check:
    `a_terminal_zooms_and_its_program_hears_it_once`.
- <span style='color:lightgreen'>DONE</span> **ZM4: UI Preview.**
  A zoom to look closer must not change what one looks at, so the page keeps
  its layout and is drawn larger, its letters sharp. 100 % is as today: the
  page fits its pane. Larger than the pane, it pans: with scroll bars, with
  the middle button, and with the wheel where nothing of the page scrolls.
  The point under the mouse stays. 25 % to 800 %.
  - Not chosen: a page laid out anew at each zoom, as a browser does. Under
    Fill its columns would move as one looks closer.
  - Ctrl over the preview is Pick too (GT75): its marks go as the wheel
    turns, until Ctrl is pressed again.
  - SHIPPED 2026-12-22 (Claude): the page is in a `Scroll allow=both`, at the
    size it has at 100 %, drawn larger (`PreviewPage::size_page`). New in
    TurboDot for every program: the mouse's middle button drags a
    `Scroll allow=both`; a page in a box with nothing for the wheel leaves it to
    the page around it; what is scrolled out of view of such a page takes no
    press. Checks: `a_page_zooms_as_a_picture`,
    `a_zoom_ends_the_pick_that_ctrl_began`,
    `zoomed_parts_are_drawn_in_their_places` (GPU),
    `the_middle_button_and_the_wheel_move_a_map_under_a_page_on_it`.
- <span style='color:lightgreen'>DONE</span> **ZM5: Settings.**
  Seven lines under "Zoom": Text, Markdown Preview, Project Tree, Tabs, UI
  Preview, Terminal, AI Sessions, each with "-", its percent and "+". A press
  on the percent gives 100 %. A change shows at once in every open page. The
  page scrolls: it is as high as the window today.
  - SHIPPED 2026-12-22 (Claude): in the order of the user's list. "-" and "+"
    step by 10 %, by 50 % from 200 % on, and are greyed out at the ends: 50 %
    and 300 %, for UI Preview 25 % and 800 %. Check: `settings_sets_each_level`.
- <span style='color:lightgreen'>DONE</span> **ZM6: How far a notch goes.**
  The user, 2026-12-22, after they tried the zoom: "Let's add wheel step as a
  setting. default 1%", and then: "4% is good default for wheel step - use
  that".
  - SHIPPED 2026-12-22 (Claude): "Wheel step" under the seven levels, with
    "-", its percent and "+": 1, 2, 3, 4, 5, 10, 15, 20, 25 % of the size it
    has. A press on the percent gives 4 %. One step for every part
    (`WheelStep` in `zoom_levels.rs`). In gogo a notch stays a tenth: the event
    says what the person did (`EventKind::Zoom { by, .. }`), and
    `ZoomSteps::zoomed` works the zoom out with a page's own step and ends.
    Two fingers on a Mac's touchpad (`ZoomBy::Factor`) zoom as far as they
    move, whatever the step. Checks: `settings_sets_how_far_a_notch_goes`,
    `a_page_has_steps_and_ends_of_its_own`.
- <span style='color:orange'>LATER</span> **ZM7: Two fingers on a Windows
  touchpad.** Windows says them as Ctrl and parts of a wheel's notch, and
  Storvald can't tell them from a mouse: at 4 % they zoom less than half
  as far as they did at 10 %. `GetCurrentInputMessageSource` says which device a message
  comes from. It needs a laptop to try it on.

## Order

1. ZM1 with its check, then ZM2 with ZM5: five of the seven.
2. ZM3.
3. ZM4.
