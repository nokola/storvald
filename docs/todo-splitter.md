# Splitter — a bar the user drags to give one pane more room and its neighbor less (2026-12-14)

Why this file exists: the user asked for it on 2026-12-14 ("Design new
Splitter control todo-splitter.md. Design it with pros/cons with goals
of ergonomics, ease of use, rust-y, performant."). Its first use is
Storvald: a project's files on the left, a preview on the right, the
line between them dragged with the mouse, as in VS Code. Nothing here is
agreed: every point is PROPOSED by Claude, and the user decides.

How it was produced: by reading gogo's code and docs on 2026-12-14
(`docs/REFERENCE.md`: Placement, Widgets that take input, Slots, States,
Arrangements, Events and triggers, Properties from code;
`crates/gogo-ui/src/layout.rs`: the kept layout; `input.rs`:
`MouseCursor`, `PointerSample`; `page.rs`: `KIND_WORDS`, the property
table). NOT run: no example below was built, no drag was timed, and no
other framework's splitter was read for this file. The examples are in
`text` fences for that reason. A word marked NEW does not exist today;
every other word was checked against REFERENCE.md.

Sources of truth: [REFERENCE.md](REFERENCE.md),
[gogo-spec.md](gogo-spec.md), [todo-richtext.md](todo-richtext.md) RT30
(the `cursor=` word), [todo-storvald-masterplan.md](todo-storvald-masterplan.md)
(points 3 and 4 of the user's list).

Statuses: <span style='color:red'>TODO</span> /
<span style='color:lightgreen'>DONE</span> /
<span style='color:deepskyblue'>DECIDED</span> /
<span style='color:orange'>LATER</span> (deliberate future work) /
<span style='color:gray'>CUT</span> (decided against).
Flip TODO→DONE keeping the original text; the resolution goes in an indented
sub-line.

| Title | Pri | Status | Class | If left as-is (what the user hits) |
|---|---|---|---|---|
| SP1: What gogo has today to build a splitter from | P2 | <span style='color:lightgreen'>DONE</span> 2026-12-15, read 2026-12-14 | DESIGN | a page can split a Row only with drag code of its own |
| SP2: Way A, a kind `Splitter` that holds the panes | P2 | <span style='color:gray'>CUT</span> 2026-12-15 | DESIGN | — |
| SP3: Way B, a `Splitter` bar between two children of a Row or a Column | P2 | <span style='color:lightgreen'>DONE</span> 2026-12-15, without `resizes=` (SP14) | DESIGN | — |
| SP4: Way C, a widget with code that every app copies | P3 | <span style='color:gray'>CUT</span> 2026-12-15 | DESIGN | — |
| SP5: Way D, nothing new: a recipe with the page's own drag code | P3 | <span style='color:gray'>CUT</span> 2026-12-15 | DESIGN | — |
| SP6: The size is a pane's own `width=`, in epx; a share comes later | P2 | <span style='color:lightgreen'>DONE</span> 2026-12-15 | DESIGN | a side list that grows when the window does |
| SP7: Limits, and a pane that folds away | P2 | PENDING - a pane that folds away | DESIGN | a pane dragged to nothing, or over its neighbor |
| SP8: The bar: its grab area, its looks, the mouse's cursor | P2 | <span style='color:lightgreen'>DONE</span> 2026-12-15 | DESIGN | a 1 epx line nobody can grab, and no sign that it drags |
| SP9: Keys, fingers, nesting, right-to-left | P3 | PENDING - a double click that puts the size back | DESIGN | a bar the keyboard cannot move |
| SP10: What one step of a drag costs in layout | P2 | <span style='color:lightgreen'>DONE</span> 2026-12-15, measured | DESIGN | a drag that lags on a long file list |
| SP11: What code sees, and how a split is kept between runs | P2 | <span style='color:lightgreen'>DONE</span> 2026-12-15 (saving: todo-dock.md DK10) | DESIGN | — |
| SP12: What to build first, its breaks and its checks | P2 | <span style='color:lightgreen'>DONE</span> 2026-12-15 | DESIGN | — |
| SP13: Questions for the user | P2 | <span style='color:deepskyblue'>DECIDED</span> 2026-12-15 | DESIGN | — |

## What gogo has today

- P2 · <span style='color:lightgreen'>DONE</span> · **SP1: What gogo has today to build a splitter from.**
  Read 2026-12-14. For each: what it gives, what is missing.
  - A `Row` or a `Column` gives each child its size by the child's own
    words: `width=260` is exactly 260 epx, `width=fill` takes what is
    left, `width=fill(2)` twice a `fill` neighbor's share, `min_width=`
    is a floor. Missing: nothing; a split is two such children.
    `max_width=` on a `fill` child of a Row is refused (G1002).
  - Code writes a size with `rt.set_prop_instant(pane, prop::WIDTH,
    Epx(300.0))` (`Sizing::Fill(2.0)` for a share) and reads it with
    `look.get(page, pane, prop::WIDTH)`. Missing: nothing.
  - `on:pointer=` on a box with `interactive=true` hands code every
    sample of a press, and the press stays with the box until the lift.
    Missing: the sample's place is in the box's own space, and a bar
    moves with the pane it sizes, so code must add the bar's rect.
  - `on:hover=` tells code the mouse is over such a box. `hovered` is a
    state of every node; whether a box with `interactive=true` gets it
    was not checked.
  - `behavior slider` drags a widget's `$value`: a press anywhere on the
    widget jumps the value to the finger, read over the `track` slot. An
    `automatic=length` slot follows the value, in a `Layers` only (G5105
    under a Row). Missing for a splitter: a press must not jump (the
    bar stays under the finger where it was grabbed), the widget is the
    whole split, not the bar, and no word makes a second slot "what the
    first leaves".
  - A page value (`$side = …`) is fixed when the page is built; code
    writes a text one alone (`set_theme_text`). A width cannot follow a
    number code writes, other than by `set_prop`.
  - An `arrangement` flips a page between written poses (a side panel
    open or closed, with a `transition`). It gives a pane that folds
    away; it holds no dragged size.
  - `MouseCursor` has `Arrow` and `Hand`; a host shows the system's
    cursor of that shape. Missing: the two resize shapes, and a way for
    a box to ask for one (RT30's `cursor=`, not agreed).
  - Hit testing uses a node's own rect; `touch_target=off` is read by
    nothing. Missing: a grab area wider than what is drawn.
  - No double click reaches a page (one is read for text selection
    alone). No right-to-left order for a Row was found in REFERENCE.md.
  DESIGN, confidence high for what exists, medium for "not found".

## The ways

- P2 · <span style='color:gray'>CUT</span> · **SP2: Way A, a kind `Splitter` that holds the panes.**
  ```text
  Splitter work axis=row, on:change=SideResized {      // NEW kind, NEW axis=
      Panel fileList width=260, min_width=160 { … }
      Panel preview { … }
  }
  ```
  The kind lays its children out side by side and draws a bar between
  each two. The first child's `width=` is the split.
  - For: one word says "this splits"; the bar cannot be forgotten or
    put in the wrong place; N panes need no more lines.
  - Against: it is a third stack beside `Row` and `Column`, so
    `spacing`, `padding`, alignment and every layout rule are written
    and tested again for it. `axis=` is a new word for what `Row` and
    `Column` already say by their names. Which child a bar sizes is by
    place (hidden). The bar is no node of the file, so its look needs
    slot paths (`slot.bar`), as a Slider's parts do.
  PROPOSED by Claude 2026-12-14, not agreed. Not recommended.
  DESIGN, confidence medium.

- P2 · <span style='color:lightgreen'>DONE</span> · **SP3: Way B, a `Splitter` bar between two children of a Row or a Column.**
  ```text
  Row width=fill, height=fill {
      Panel fileList width=260, min_width=160, max_width=480 { … }
      Splitter sideBar resizes=fileList, on:change=SideResized   // NEW kind, NEW resizes=
      Panel preview width=fill, min_width=200 { … }
  }
  ```
  The bar is a node where it stands. A drag writes the `width=` of the
  pane `resizes=` names (its `height=` in a Column: the axis is the
  stack's). The panes are plain children with the size words they have
  today, so the split IS the pane's `width`.
  - For: nothing new to learn about sizes; `Row` and `Column` stay the
    only stacks; the file shows which pane the bar sizes; the bar takes
    a style and `when hovered` / `when held` as any node; three panes
    are two bars; a bar in a Column splits heights with no other word.
  - Against: a bar outside a Row or a Column, or naming a pane that is
    not its neighbor in that stack, must be a build error (one new
    code). Two words to place (`Splitter`, `resizes=`), where Way A has
    one.
  - Variant to weigh (SP13): no `resizes=`, the bar sizes the neighbor
    with a written `width=N`. Shorter; refused when both neighbors or
    neither have one. It hides which pane moves.
  PROPOSED by Claude 2026-12-14, not agreed. Recommended (SP12).
  DESIGN, confidence medium.

- P3 · <span style='color:gray'>CUT</span> · **SP4: Way C, a widget with code that every app copies.**
  ```text
  widget SplitRow $value=260, $min=160, $max=480 {
      code crate::SplitRow
      signal resized(f64)
      Row width=fill, height=fill {
          slot first width=260, height=fill
          Rectangle bar width=6, height=fill, interactive=true, on:pointer=BarDragged
          slot second width=fill, height=fill
      }
  }
  SplitRow work value=260, on:resized=SideResized {
      slot first { … }
      slot second { … }
  }
  ```
  Every word exists today. The widget's Rust code turns the bar's
  samples into a width and writes it on `first`.
  - For: no change to the language; it can be written this week.
  - Against: gogo ships no widget with code (none was found), so each
    app copies a file and its Rust, or TurboDot grows a first library
    of widgets, which is a design of its own. `behavior slider` does
    not fit (SP1), so the drag is hand-written. Rows and columns are
    two widgets. Keys, limits and the cursor are written again in each
    copy.
  PROPOSED by Claude 2026-12-14, not agreed. Not recommended.
  DESIGN, confidence medium.

- P3 · <span style='color:gray'>CUT</span> · **SP5: Way D, nothing new: a recipe with the page's own drag code.**
  The Row of SP3 with a `Rectangle bar width=6, height=fill,
  interactive=true, on:pointer=BarDragged` in the bar's place, and in
  the page's `handle` about 15 lines: at `Down` keep the pane's width
  and the pointer's place on the page, at each `Move` write
  `prop::WIDTH` clamped, at `Up` save it.
  - For: works today; shows the feel before any design is fixed.
  - Against: each page writes the drag, the limits and the keys again;
    no resize cursor until RT30; a bar thin enough to look right is too
    thin to grab (SP8).
  PROPOSED by Claude 2026-12-14, not agreed. A fallback if Way B waits.
  DESIGN, confidence high.

## What a design must settle

- P2 · <span style='color:lightgreen'>DONE</span> · **SP6: The size is a pane's own `width=`, in epx; a share comes later.**
  With `fileList width=260` and `preview width=fill`, a wider window
  gives the preview all the new room: VS Code's side bar does the same.
  Two editors side by side want the other rule: each keeps its share.
  PROPOSED: the first build writes epx on the one pane `resizes=`
  names. Later, when both neighbors are `fill(n)`, the bar writes both
  weights so their sum holds; no new word is needed for that.
  USER SEES, if only shares existed: the file list grows when the
  window is made wide.
  DESIGN, confidence medium.

- P2 · <span style='color:orange'>PENDING</span> · **SP7: Limits, and a pane that folds away.**
  PROPOSED: a drag stops at the sized pane's own `min_width=` and
  `max_width=`, and where the other panes of the stack would go under
  their `min_width=`. No new word. When the window gets too narrow for
  the written width, the sized pane gives room down to its
  `min_width=` first (today an exact width never gives: this is a
  change to a Row for a pane a bar sizes, to weigh).
  Folding away is LATER and needs one NEW word, for example
  `collapses=true` on the bar: a drag past half the pane's minimum
  hides the pane, a drag back shows it at its minimum. A button that
  folds a panel is an `arrangement` already.
  DESIGN, confidence medium.

- P2 · <span style='color:lightgreen'>DONE</span> · **SP8: The bar: its grab area, its looks, the mouse's cursor.**
  PROPOSED: the bar takes 1 epx of the stack by default (`thickness=`,
  an existing word, changes it) and is grabbed 4 epx to each side of
  it, over the panes' edges; a finger gets its usual reach. That is the
  first node whose press area is wider than its rect, so the hit walk
  grows one rule. It draws a line in the theme's rule color, the
  accent while `hovered` or `held`; a style restyles it as any node.
  Over it the mouse shows the system's resize cursor: `MouseCursor`
  grows `ResizeColumn` and `ResizeRow`, by itself for this kind, as
  the hand over a link. RT30's `cursor=` stays apart.
  USER SEES without it: a thin line that is hard to hit and gives no
  sign it can move.
  DESIGN, confidence medium.

- P3 · <span style='color:orange'>PENDING</span> · **SP9: Keys, fingers, nesting, right-to-left.**
  PROPOSED: Tab reaches the bar; Left/Right (Up/Down in a Column) move
  it 10 epx, Home/End to the limits, as a Slider's keys. A finger drags
  it as a mouse does. A bar in a Column inside a pane of a Row needs no
  rule of its own. Right-to-left: gogo has no mirrored Row today, so
  nothing is promised. A double click that puts the written width back
  is LATER: no double click reaches a node today.
  DESIGN, confidence medium.

- P2 · <span style='color:lightgreen'>DONE</span> · **SP10: What one step of a drag costs in layout.**
  Read from `LayoutCache` (`layout.rs`), not measured. The step writes
  one word, the pane's width. The kept layout then: forgets the
  measures of that pane's whole subtree and of its ancestors, up to
  the first box above with a written width and height, or the page's
  root; places that box's children again; asks each box placed at a
  new width for its size at that width (a measure is kept per width
  asked). Boxes elsewhere on the page keep their measures.
  So a step measures the sized pane's subtree again (every row of a
  file list) and wraps the neighbor's text at its new width (a
  Document lays out the blocks in view).
  PROPOSED: (1) a perf scenario `splitter_drag_step` beside
  `slider_drag_step`, with its allocations held at 0; (2) to weigh
  after it is measured: a pane whose own written width alone changed
  keeps its children's measures, since each is kept by the width
  asked.
  USER SEES, if the cost is high: the bar trails the mouse on a folder
  of thousands of files.
  MEASURE, confidence medium.

- P2 · <span style='color:lightgreen'>DONE</span> · **SP11: What code sees, and how a split is kept between runs.**
  PROPOSED, for Way B: `on:edit=` at each step and `on:change=` at the
  lift carry the pane's new size in epx, as a Slider's carry its
  number (`on:change=SideResized` gives `Handler::SideResized(f32)`).
  A cancelled drag puts the size back and reports nothing. Code reads
  and writes the split as the pane's width, with the two calls of SP1.
  gogo keeps nothing between runs: the app saves the number at
  `change` and writes it when the page loads (Storvald: with the
  settings of the masterplan's point 8).
  DESIGN, confidence medium.

## Recommendation

- P2 · <span style='color:lightgreen'>DONE</span> · **SP12: What to build first, its breaks and its checks.**
  Way B. It adds one kind and one word and leaves sizes where they are
  written today, so a file reads the same six months later: a Row,
  three children, and the middle one says what it resizes. Way A
  repeats a stack; Way C and Way D make every app write the drag.
  First build, enough for Storvald's file list and preview: the bar in
  a Row and in a Column, epx on the named pane (SP6), the limits
  (SP7, without folding), the grab area, the looks and the two cursors
  (SP8), the keys (SP9), `on:edit=` and `on:change=` (SP11), the perf
  scenario (SP10). Later: shares, folding away, the double click.
  Breaks: `Splitter` becomes a kind's word, so a widget or a style of
  that name stops building (none in Storvald or FanRust, searched
  2026-12-14). `MouseCursor` gets two variants: a host's `match` on it
  needs two arms (TurboDot's `start.rs` is the one found).
  Checks that would be red without it: a drag of the bar by 40 epx
  makes the named pane 40 epx wider and its neighbor 40 narrower; a
  drag past `min_width=` stops there, and at the neighbor's; a press 3
  epx beside the drawn line takes the bar; the mouse over it asks for
  the resize cursor; Right on a focused bar moves it; a bar outside a
  stack, or naming no neighbor, is a build error; a cancelled drag
  puts the width back; the drag step allocates nothing.
  USER SEES: in Storvald, the line between the files and the preview
  moves under the mouse and stays where it was left.
  DESIGN, confidence medium.

- P2 · <span style='color:deepskyblue'>DECIDED</span> · **SP13: Questions for the user.**
  1. Way B, or another? If B: `resizes=fileList` written out, or the
     bar sizes the neighbor that has a written `width=N`?
  2. Is epx on one pane enough for the first build, shares later?
  3. Should a window too narrow for the written width shrink the
     sized pane to its `min_width=` (a change to a Row), or let the
     neighbor go under?
  4. Folding a pane away by dragging: wanted in the first build?
  5. The bar's default look: a 1 epx line that turns the accent color
     while hovered or dragged?
  6. The resize cursors by themselves over a Splitter now, with
     `cursor=` (RT30) left for later?

## What changed after a look at other frameworks (2026-12-15)

Asked by the user the same day ("what's the best ergo long term
solution? also for docking panes"). What each does is the table in
[todo-dock.md](todo-dock.md) DK1. PROPOSED by Claude, not agreed:

- <span style='color:lightgreen'>DONE</span> **SP14: Way B still, and `resizes=` is dropped.**
  ```text
  Row width=fill, height=fill {
      Panel fileList width=260, min_width=160 { … }
      Splitter                                   // NEW kind: one word, no name to keep right
      Panel preview width=fill { … }
  }
  ```
  The rule: the bar moves the neighbor whose size is a number; between two
  `fill` neighbors it trades their shares; between two numbers it is a
  build error ("one of the two must be `fill`").
  Why the change: the size that moves is already written one line away, a
  name can go out of date, and between two `fill` panes no one pane is "the
  resized one". So SP6's shares come in the first build.
  Against: a reader must know the rule. WPF's `GridSplitter` guesses in the
  same place, from alignment, and people trip over it; here a number or
  `fill` decides, and the case with no answer does not build.
  - DECIDED 2026-12-15 (the user): "ok", and then "ok, build splitter,
    save/restore". To build: the bar in a Row and a Column, the rule above
    with shares, the limits (SP7, folding away later), the grab area, the
    looks and the two cursors (SP8), the keys (SP9), `on:edit=` and
    `on:change=` (SP11), the perf scenario (SP10), and saving as
    todo-dock.md DK10 says. Not built.
- <span style='color:deepskyblue'>DECIDED</span> **SP15: Panes a person moves are another kind, `Dock`.**
  A Splitter never grows tabs or drops. The two share the bar and the rule
  for sizes. Why both: most splits are fixed, and one line is the least a
  split can cost a reader.
- Numbers taken from VS Code: the grab area is 4 wide, the line lights
  after 0.3 s under a still mouse, so crossing it does not flicker. From
  react-resizable-panels: a pane folds away when pulled under half of its
  least size (SP7, later).

## Built 2026-12-15

What was agreed is in `crates/gogo-ui/src/splitter.rs` and
`saved_layout.rs`; a recipe in the COOKBOOK, the rules in REFERENCE
(Splitter), G7026 and G7027.

- SHIPPED: the bar in a Row and a Column, the number or the shares, limits
  of both panes, the grab area, the two cursors, the line that lights, the
  keys, `on:edit=` and `on:change=`, `save_layout`, `restore_layout`,
  `reset_layout`. In Storvald between the files and the right side; its
  place is in `tabs.json` a project.
- Chosen by Claude while building:
  - A pane with no least size written stops at 40 epx, so it cannot be
    lost. `min_width=` and `max_width=` may stand beside `width=260` on a
    pane (G1019 refuses the pair on any other node).
  - A pane cuts what does not fit it, and what it holds does not stop the
    bar: one long file name would otherwise.
  - In a window too narrow, the panes with a number give room in the
    measure they have, down to their least (SP13's question 3: yes). The
    written size is kept.
  - A finger takes the bar 12 beside the line, the mouse 4.
  - `when hovered` is true after 0.3 s on it; `color=accent` for hovered,
    held and focused are `when`s the build gives the bar, so a style
    changes each.
  - A press on the bar does not take the keyboard. Tab goes to it; the
    arrows do not go to it from another control.
  - A pane that is `gone` takes its bar with it.
  - The wheel over a bar turns the list beside it.
  - No size word on a Splitter: `thickness=` alone.
- MEASURED (SP10): `splitter_drag_step`, 100 rows at the left and a text
  that folds at the right: 2 allocations, both the text engine's for the
  text at a width it never had (0 with no folding text), 708 measures,
  0.8 ms on this PC. The second idea of SP10 (a pane keeps the measures
  that do not ask its width) would save near a third of the measures and
  let the kept answers grow with each step: not done.
- Breaks: `Splitter` is a kind's word. `MouseCursor` has two new variants,
  `StaticPage` a new field (`splitters`).
- Checks: `crates/gogo-ui/tests/splitter.rs` (20), the tour's
  `the_bar_between_two_panes_stays_where_it_was_left` (over a child page),
  Storvald's `the_window_opens_as_it_was_left`; 17 rules broken on purpose
  each turned one red.
- NOT seen: the system's cursors and the feel in a real window (the
  user's eyes), a finger on a phone.
- LATER: folding away (SP7), the double click (SP9), right-to-left.
