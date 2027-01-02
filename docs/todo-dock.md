# Dock — panes a person drags into place, with tabs, and that come back at the next start (2026-12-15)

Why this file exists: the user, 2026-12-15: "splitter- what's the best
ergo long term solution? also for docking panes, similar to VS code
drag-drop docking with tabs, panes etc etc. and save/restore. what do
other ui frameworks do, what are good ideas and pros/cons? performance,
ergonomics, rusty is important". The bar between two fixed panes is
[todo-splitter.md](todo-splitter.md); this file is about panes whose
places the person chooses. Every point is PROPOSED by Claude until a line
says the user decided it.

How it was produced: on 2026-12-15 by reading the source or the docs of
the programs and libraries in DK1 (their state that day), and gogo's own
`Tabs` and TurboDot's kept child pages. NOT run: no example below was
built and nothing was timed. The examples are in `text` fences for that
reason; a word marked NEW does not exist today.

Sources of truth: [todo-splitter.md](todo-splitter.md),
[todo-tabcontrol.md](todo-tabcontrol.md) (`Tabs`, `template Tab`, TB16's
pages kept asleep), [todo-storvald-masterplan.md](todo-storvald-masterplan.md)
MP9 and MP24.

Statuses: <span style='color:red'>TODO</span> /
<span style='color:lightgreen'>DONE</span> /
<span style='color:deepskyblue'>DECIDED</span> /
<span style='color:orange'>LATER</span> (deliberate future work) /
<span style='color:gray'>CUT</span> (decided against).
Flip TODO→DONE keeping the original text; the resolution goes in an indented
sub-line.

## Words

- **Pane**: one thing that can be moved: the file tree, one open file, one
  Claude session.
- **Group**: panes that share a place, one shown, the others behind its
  tabs.
- **Split**: two or more groups side by side, or one over the other, with
  a bar between each two.
- **Layout**: which groups there are, where, how large, and which panes are
  in each.

## Overview

| Title | Pri | Status | Class | If left as-is (what the user hits) |
|---|---|---|---|---|
| DK1: What other frameworks do | DOC | <span style='color:lightgreen'>DONE</span> read 2026-12-15 | DOC | — |
| DK2: What to take from them, and what to leave | P1 | <span style='color:red'>TODO</span> PROPOSED | DESIGN | — |
| DK3: The ways to build it in gogo | P1 | <span style='color:lightgreen'>DONE</span> 2026-12-15: Way 1, a `Dock` with `Pane`s written in the file (the user's choice) | DESIGN | no pane can be moved |
| DK4: What code sees, and save and restore | P1 | <span style='color:lightgreen'>DONE</span> 2026-12-15, with DK10's calls | DESIGN | a layout made by hand is gone at the next start |
| DK5: Sizes: a side pane in epx, the middle by share | P1 | <span style='color:lightgreen'>DONE</span> 2026-12-15 | DESIGN | the file tree grows when the window does |
| DK6: The drag: where a pane can be dropped | P1 | <span style='color:orange'>PENDING</span> - the user's eyes on it in the window; built 2026-12-15 | DESIGN | — |
| DK7: What it costs | P1 | <span style='color:lightgreen'>DONE</span> measured 2026-12-15 | DESIGN | a drag that lags; a start that lays out twice |
| DK8: The order to build it in | P1 | <span style='color:lightgreen'>DONE</span> steps 1 to 3 built 2026-12-15; step 4 is LATER | DESIGN | — |
| DK9: Questions for the user | P1 | <span style='color:deepskyblue'>DECIDED</span> 2026-12-15 (the user): yes to all three | DESIGN | — |
| DK10: Less to write: bars, saving, opening | P1 | <span style='color:lightgreen'>DONE</span> 2026-12-15 | DESIGN | each program writes its own saving |
| DK11: How it is built inside gogo | P1 | <span style='color:lightgreen'>DONE</span> 2026-12-15 | DESIGN | — |
| DK12: Hide and show a pane from code | P1 | <span style='color:lightgreen'>DONE</span> 2026-12-15 | DESIGN | no key or button can put the file list away |
| DK13: A `Dock` in a widget's body | P1 | <span style='color:lightgreen'>DONE</span> 2026-12-15, a `Tabs` there too | DESIGN | a widget that brings its own panes does not build |
| DK14: A pane in a window of its own | P2 | <span style='color:orange'>LATER</span> the user 2026-12-15: "later" | DESIGN | a pane cannot go to a second monitor |
| DK15: No drop above everything | P3 | <span style='color:orange'>LATER</span> the user 2026-12-15: "not needed yet" | DESIGN | a pane across the whole top takes several drags, or cannot be made |
| DK16: A click in another group does not say which pane is in use | P1 | <span style='color:orange'>PENDING</span> - the user's eyes on it in the window; built 2026-12-16 | SILENT-DROP | with two groups, a click on the other group's picked tab, or inside its pane, leaves Storvald's tree on the file of the group before |
| DK17: A closed pane's room goes to one neighbor | P1 | <span style='color:orange'>PENDING</span> - the user's eyes on it; built 2026-12-31 | ASKED | closing one of three panes makes the other two wider, and the widths you set are gone |
| DK18: The place of files stays, empty, beside other open files | P2 | <span style='color:orange'>PENDING</span> - the user's eyes on it; built 2027-01-01 | DESIGN | `Project`, a chat, a file side by side: the chat closed leaves "Press a file to open it here." in the middle |
| DK19: A dragged "Project" takes half of the pane it lands beside | P3 | <span style='color:orange'>PENDING</span> - the user's eyes on it; built 2027-01-01 | DESIGN | 300 wide at the left, it is 400 wide or more once let go at the right of a chat |
| DK20: A row of "Project" dragged out becomes a tab where it is dropped | P2 | <span style='color:orange'>PENDING</span> - the user's eyes on it; built 2027-01-01 | ASKED | dragging a file, a terminal or `New terminal` out of "Project" does nothing |
| DK21: A row dragged out of the window goes along with its title | P2 | <span style='color:orange'>PENDING</span> - the user's eyes on it; built 2027-01-01 | ASKED | over the desktop the row's name stays at the window's edge, and nothing shows at the mouse until one lets go |
| DK22: The name beside a dragged row has the row's icon | P2 | <span style='color:orange'>PENDING</span> - the user's eyes on it; built 2027-01-01 | ASKED | the plate shows words alone, the tree shows an icon before them |
| DK23: A window dragged out is smaller | P2 | <span style='color:orange'>PENDING</span> - the user's eyes on it; built 2027-01-01 | ASKED | a pane dragged out of a maximized Storvald covers most of the screen |

## What others do

- DOC · <span style='color:lightgreen'>DONE</span> · **DK1: What other frameworks do.**

  | Who | How a layout is held | What is good | What hurts |
  |---|---|---|---|
  | VS Code (TypeScript) | a tree; a split has any number of children; a leaf is a group of tabs. Each view says its least and largest size and whether it folds away when pulled too small | drops are easy to aim; a bar is 4 wide, lit after 0.3 s; saved as JSON, each leaf with its own data | two worlds: the side bars and the editors have other rules, and an editor cannot go to a side bar |
  | Zed (Rust) | `enum Member { Axis(PaneAxis), Pane }`, shares kept in each axis; three docks (left, right, bottom) beside it | a plain enum, easy to read and to save; a pane is owned apart from the tree, so moving it makes nothing new | two worlds again |
  | egui_tiles (Rust) | `Tree<Pane>`, `Pane` is the program's own type; containers are tabs, a line or a grid; sizes are shares | your own enum is the pane, and `serde` saves the whole tree; a split left with one child goes away by itself | looks and rules are one trait of 39 methods; no size in pixels; its docs say a tab bar lacks easy close buttons |
  | egui_dock (Rust) | a tree of two's | tabs can leave into a window of their own | three columns are a split inside a split: one bar moves two columns |
  | iced `pane_grid` (Rust) | a tree of two's with a ratio each, `State<T>` | small; `split`, `swap`, `resize`, `maximize` are plain calls | no tabs; the same trouble with three columns |
  | Dear ImGui (C++) | any window docks into any other; saved in a text file by the window's title | the person does it all, the programmer writes nearly nothing | a first layout from code has "no great API", says its author, who wants to write it a third time |
  | Qt `QMainWindow` (C++) | docks round one middle; `saveState` gives bytes | two calls save and restore | the bytes cannot be read or changed, and each dock needs a name set by hand |
  | dockview (web) | groups, grids, floating groups, JSON | the fullest one read | a layout is made by calls, one `addPanel` after another |
  | react-resizable-panels (web) | `Group`, `Panel`, `Separator` written in the page | the file shows the split; a size is pixels or percent, and a panel says which it keeps when the window grows; a panel folds away past half its least size | no moving of panels |

  DOC, confidence high for what is named; medium for what is missing.

## The design

- P1 · <span style='color:red'>TODO</span> · **DK2: What to take from them, and what to leave.**
  Take:
  1. A split with any number of children, not two (VS Code, Zed,
     egui_tiles): a bar moves its two neighbors and no other.
  2. Panes are owned apart from the layout (Zed, ImGui): a pane that moves
     keeps its scroll place, its caret and its text.
  3. Pixels at the sides, shares in the middle (VS Code,
     react-resizable-panels).
  4. The first layout is written where it can be read. This is what ImGui,
     dockview and Qt lack, and what a `.gogo` file is for.
  5. VS Code's places to drop (DK6).
  6. A saved layout a person can read, by the panes' own names.
  7. A group with no pane and a split with one child go away by themselves.

  Leave:
  1. Two worlds. One rule: a pane goes anywhere (a question in DK9).
  2. Looks in code. They are the file's (`template Tab`, a style).
  DESIGN, confidence high.

- P1 · <span style='color:lightgreen'>DONE</span> · **DK3: The ways to build it in gogo.**

  **Way 1: a `Dock` with `Pane`s, its first layout in the file.
  Recommended.**
  ```text
  Dock work width=fill, height=fill, on:change=PanePicked, on:close=PaneClosed {   // NEW kind
      template Tab $title="" {                       // as in a Tabs
          Label title text=$title
          when selected title.bold=true
      }
      layout Row {                                   // where panes are until the person moves them
          Pane files title="Files", width=260, min_width=160 {                      // NEW kind
              Tree tree width=fill, height=fill { … }
          }
          Tabs editors width=fill {                  // one group, many panes
              repeat open as $f by $f.path { Pane file title=$f.name }
          }
          Column width=320 {
              Pane outline title="Outline" { … }
              Pane problems title="Problems", height=200 { … }
          }
      }
  }
  ```
  - For: a file read six months later shows the window's shape. Two new
    words; `layout`, `Row`, `Column`, `Tabs`, `template Tab`, `repeat … by`
    and the size words mean what they mean today. The tabs' looks are the
    file's. A hot reload shows a changed first layout.
  - Against: the file says the FIRST layout, and the window may show
    another: a "reset layout" command is needed. A whole new kind with a
    layout of its own in gogo.

  **Way 2: the layout in Rust, as egui_tiles has it.** The file has an
  empty `Dock` box with its looks; code makes a tree of its own enum.
  - For: any shape, from any data; the types are the program's own.
  - Against: nobody sees the window's shape in the file; each change of it
    is a new build; every program writes the same tree by hand.

  **Way 3: `Splitter`s and `Tabs` written in the file; a tab may be
  dragged from one `Tabs` to another.**
  - For: the least new work: the Splitter, and a drag between groups.
  - Against: a person cannot make a new split, only fill the ones written.
    That is not what was asked; it is a step on the way to Way 1 (DK8).

  DESIGN, confidence medium for Way 1's words, high for its shape.
  - BUILT 2026-12-15: Way 1. What differs from the example above: a `Pane`
    or a `Tabs` with no size is `fill`, so `width=fill` is not written; a
    `Tabs` may have an `empty { }`; `template Tabs` and `template Splitter`
    say the looks of the strips and the bars (`docs/REFERENCE.md`, Dock).

- P1 · <span style='color:lightgreen'>DONE</span> · **DK4: What code sees, and save and restore.**
  The picks are the enum a `Tabs` gives today: a written pane is a plain
  variant, the repeat's carries its key.
  ```text
  Handler::PanePicked(Pane::Files) => …,
  Handler::PaneClosed(Pane::File(path)) => …,
  ```
  A pane's content is what the file writes in it, or a child page kept
  under the pane's key, with TB16's call as it is:
  `host.nav.show_child_page(NAMES.work, path, || FilePage::new(path))`.

  The layout is one plain value, with `serde`:
  ```text
  let layout: DockLayout = host.ui.dock_layout(NAMES.work);      // save
  host.ui.set_dock_layout(NAMES.work, &layout);                  // restore
  host.ui.reset_dock_layout(NAMES.work);                         // the file's

  pub enum DockLayout {
      Split { axis: Axis, parts: Vec<(DockSize, DockLayout)> },
      Group { panes: Vec<PaneKey>, picked: usize },
  }
  ```
  Rules: gogo keeps nothing between runs, the program does (Storvald: in
  `tabs.json`, per project, at the moments it writes today). A pane the
  layout names and the program no longer has is left out, and an empty
  group goes away. A pane the program has and the layout does not name (a
  newer version's) goes where the file puts it. So a layout of an older
  version opens, with no version number.
  DESIGN, confidence medium.
  - BUILT 2026-12-15 with DK10's point 2 in place of the calls here: the
    enum is `WorkPane` for `Dock work`, and the layout is one part of
    `SavedLayout`, a list of `SavedBox`.

- P1 · <span style='color:lightgreen'>DONE</span> · **DK5: Sizes: a side pane in epx, the middle by share.**
  What a pane's `width=` says is how it behaves: `260` stays 260 when the
  window grows; `fill` takes what is left; two `fill` neighbors keep their
  shares. A bar writes back the same kind of number it found. The same rule
  as the Splitter's (SP6), and the same code: the bar, its grab area, its
  cursor, its keys.
  A group made by a drop takes half of the one it splits.
  DESIGN, confidence high.
  - BUILT 2026-12-15, but the drop. Two rules added: with no `fill` box in
    a split the last one takes what is left, or the window would show a
    gap; and a Pane's `min_width=` and `max_width=` hold its place, not
    the pane in it (a pane in a place wider than its `max_width=` fills
    it).

- P1 · <span style='color:orange'>PENDING</span> · **DK6: The drag: where a pane can be dropped.**
  As VS Code does it, read in `editorDropTarget.ts`:
  - On a group's tabs: the pane goes between the two tabs nearest.
  - In a group's middle (all but the outer tenth): it joins the group.
  - In the outer tenth: the group splits on that side.
  - A tint shows the room the pane will get, before the lift.
  Escape puts it back. A press that moves less than the dead zone is a pick
  as today. A group is dragged by the empty room of its tab strip. The
  window's own edge splits the whole Dock (VS Code has no such place for an
  editor; Visual Studio has).
  DESIGN, confidence medium.
  - 2026-12-15, Claude's choices before the first line of code:
    1. The mouse drags a tab once it moved past the dead zone of a drag; a
       finger after it held the tab still for half a second, for a finger
       that moves at once scrolls the strip.
    2. Nothing moves until the drop. A line between two tabs, or a tint of
       the room the pane will get, in the page's `accent`, says what the
       drop will do; no mark, no change. So a step of the drag lays out
       nothing.
    3. A pane dropped beside a group takes half of it; at the Dock's own
       edge (the outer 8) a third of the Dock, and the rest of it what is
       left.
    4. A group dropped in the middle of another joins it with all its
       tabs, in their order.
    5. The dropped pane is picked, and its group is the one in use.
       `on:change=` comes when the pane did not show before.
    6. A plain `Tabs` (TB10): its order is the program's data, so the drag
       asks for a handler, `on:reorder=TabMoved`, which carries the tab and
       its new place among the `repeat`'s tabs. With no such line its tabs
       do not drag. A Dock keeps its order itself and needs no line.
    7. Escape, or a lift where no mark is, changes nothing.
    Not in it, LATER: a strip that scrolls while a tab is held at its end.
  - BUILT 2026-12-15 (`crates/gogo-ui/src/tab_drag.rs`), as the seven
    points say, with two things found on the way: the strips win over the
    Dock's edge, or a tab dragged along a strip at the top would split the
    Dock (so no drop above everything while tabs lie there); and a click
    that shook, on the tab it pressed, still picks it. A row left inside a
    row becomes part of it, so a bar moves the two panes beside it alone.
    Checks: `dock::a_tab_is_dragged_along_its_strip`,
    `a_pane_joins_another_group`, `a_pane_splits_a_group`,
    `a_pane_dropped_at_the_edge_lies_beside_everything`,
    `a_group_is_dragged_by_its_strip`,
    `a_drop_with_no_mark_changes_nothing`, the tour's
    `the_mark_of_a_dragged_pane_lies_over_the_pages` and
    `escape_ends_the_drag_of_a_pane`.

- P1 · <span style='color:lightgreen'>DONE</span> · **DK7: What it costs.**
  The panes are the Dock's own children at all times; the layout says only
  which rectangle each has. So a drop, a bar's step and a restore make, move
  and free no node.
  - A pane behind a tab is not laid out or drawn, and its page is asleep
    (TB16).
  - While a pane is dragged, only the tint is drawn anew. The drop lays out
    once.
  - A bar's step lays out its two neighbors (SP10).
  - A start: the layout is set before the first frame, so there is one
    layout, not the file's and then the saved one.
  Perf scenarios: `dock_bar_step`, `dock_drop`, both with no allocation
  once warm.
  DESIGN, confidence medium; not measured.
  - MEASURED 2026-12-15 (`perf/expected_counts.txt`, scenario
    `dock_bar_step`): 2 allocations, 436 nodes placed, 718 measured, beside
    2, 413 and 708 for the same 100 rows with a plain `Splitter`. A bar
    inside a column lays out that column alone. `dock_drop` comes with the
    drag.
  - MEASURED 2026-12-15: `dock_drag_step` 0 allocations, nothing laid out;
    `dock_drop` 7 allocations (short lists made once a drop), 454 nodes
    placed, 40 measured.

- P1 · <span style='color:lightgreen'>DONE</span> · **DK8: The order to build it in.**
  1. The Splitter (todo-splitter.md), in Storvald between the files and the
     preview. Its bar is the Dock's bar.
  2. `Dock`: the file's layout, bars, groups with tabs, save and restore. No
     drag. Useful by itself.
  3. The drag: a tab along its own strip (TB10 for every `Tabs`), then to
     another group, then to an edge.
  4. LATER: a side pane that folds away when pulled small (SP7); a group
     shown alone over the rest with a double click; a pane in a window of
     its own (TurboDot has one window today).
  DESIGN, confidence medium.
  - DECIDED 2026-12-15 (the user): "ok, build splitter, save/restore, and
    docking also". In Storvald: step 1 between the files and the right
    side, its place kept in `tabs.json` a project; step 2 and 3 a Dock in
    each project's page. Each step is pushed by itself.
  - Step 1 BUILT 2026-12-15 (todo-splitter.md, its last section).
  - Step 2 BUILT 2026-12-15: gogo, the tour's desk page, Storvald's project
    page (the files at the left, each open file a pane with a tab, Ctrl+W
    closes it, the layout kept a project in `tabs.json`). A width a person
    gave the list with step 1's bar is not carried over: it was another
    name, and the list opens 300 wide once.
  - Step 3 BUILT 2026-12-15 (DK6), with the drag of a plain `Tabs`
    (`on:reorder=`, todo-tabcontrol.md TB10): Storvald's project tabs drag
    too.

- P1 · <span style='color:deepskyblue'>DECIDED</span> · **DK9: Questions for the user.**
  1. Way 1: the first layout in the file, the person's in a saved value?
  2. May every pane go everywhere, the file tree beside an open file's tab
     too (Claude: yes, one rule), or two worlds as in VS Code?
  3. Storvald: a Dock inside each project's tab, with its own layout a
     project (Claude: yes), or one for the whole window, project tabs in it
     too?
  - ANSWERED 2026-12-15 (the user): 1. "yes"; 2. "yes, anything goes
    anywhere"; 3. "yes". So Way 1, one world, a Dock a project.
  - ASKED the same day (the user): "how would save/restore work for these?
    also does Dock imply splitters too (I assume yes, since logical). is
    there any ergonomics improvement?" Answered with DK10, PROPOSED.

- P1 · <span style='color:lightgreen'>DONE</span> · **DK10: Less to write: bars, saving, opening.**
  PROPOSED by Claude 2026-12-15 and agreed the same day (the user: "ok,
  build splitter, save/restore, and docking also"); not built.
  1. A Dock has its bars by itself. A `Splitter` line in a Dock is a build
     error that says so. `min_width=` equal to `max_width=` holds a pane.
  2. One value saves a page: every Splitter and every Dock of it, by name
     (in place of DK4's two calls a Dock): `host.ui.save_layout()` gives a
     `SavedLayout` (`serde`), `host.ui.restore_layout(&saved)` sets it,
     `host.ui.reset_layout()` goes back to the file's. A Splitter added
     later is saved with no new code. It holds only what the person
     changed, so a size the file changes later still reaches them.
  3. A pane the layout names and the program has not given yet keeps its
     place until its repeat next gets its items (this replaces DK4's "is
     left out"): files may be read after the layout is set. Absent then, it
     is dropped.
  4. A new item of a repeat opens in the group that held the keyboard last
     among those with a pane of that repeat, else where the file puts it.
  5. A `Tabs` written in the Dock's layout stays when its last pane closes
     and shows its `empty` block: the middle of the window never vanishes
     (this narrows DK2's point 7 to groups made by a drop).
  6. A saved size the window has no room for is held to the limits when
     shown, and kept as saved.
  7. A pane or a Splitter's sized neighbor with no name cannot be saved: a
     build warning says so.
  - BUILT 2026-12-15 for Splitters (point 2, 6 and 7, with step 1 of DK8):
    `host.ui.save_layout()`, `restore_layout(&saved)`, `reset_layout()`,
    `SavedLayout` with one part a pane: `width`, `height`, or `fill` (a
    share). For a Dock: not built.
  - BUILT 2026-12-15 for a Dock, every point. Point 4's group is the one
    the person last used one of the `repeat`'s panes in, by a press or by
    the keyboard; a new item lies beside the item before it in the list.
    A pane that opens is not picked by itself: the code that opens it
    picks it.
  The value as JSON, as shown to the user:
  ```text
  { "fileList": { "width": 312 },
    "work": { "row": [
        { "width": 260, "tabs": ["files"] },
        { "fill": 1, "tabs": ["file:src/main.rs", "file:todo.md"], "picked": 1 } ] } }
  ```

- P1 · <span style='color:lightgreen'>DONE</span> · **DK11: How it is built inside gogo.**
  Claude's, 2026-12-15, before the first line of code. The words are DK3's.
  1. A Dock is made of boxes gogo has: a split is a `Row` or a `Column`, a
     bar is a `Splitter`, a group is a `Column` with a `Tabs` strip over
     the panes. The Dock keeps a pool of each and places them as the
     person's layout says. So the bars, their limits, their keys, their
     cursor and the shrinking in a small window are the Splitter's code,
     and a strip scrolls as a `Tabs` does.
  2. The panes stay the Dock's own children. A tab is drawn in the strip of
     the group its pane is in, and the pane under it, as a Popup is drawn
     on the page's root. A move makes and frees no pane.
  3. A pane is as small as its `min_width=` and `min_height=` (40 with
     none) and cuts what does not fit; what is in it has no say in the
     layout around it. So a change in one pane lays out that pane only.
  4. `template Tab` is a tab's body, as in a `Tabs`. `template Tabs` and
     `template Splitter` say the looks of every strip and every bar; both
     may be left out. One rule: what the Dock makes by itself looks as its
     template says.
  5. A `Pane` line takes the template's `$params` (`title=`), a size along
     the way its box lies (none: `fill`), least and most sizes, and a
     Panel's looks for its content.
  6. The enum: `Dock panes` gives `Pane`, `Dock work` gives `WorkPane`;
     `on:change=` and `on:close=` carry it, `pick_tab` takes it.
  7. Saved: `SavedPart` gets `row` and `column`. A group the file writes as
     a `Tabs` is saved with its name, so its `empty` block is found again.
  Not in it, LATER: hiding a written pane from code (a side bar that
  toggles); a Dock in a widget's body or in a `repeat`'s row.
  - 2026-12-15: the first is DK12, built; the second is DK13.
  - 2026-12-15, where it stands: the kinds, the layout, the bars, the
    groups, the picks, saving and the build's enum work
    (`crates/gogo-ui/src/dock.rs`, `src/compile/dock.rs`,
    `tests/dock.rs`), and the tour has a desk page with a page a pane. A
    child page in a pane needed no call of its own: a `ChildPage` box in
    the `Pane`, and `show_child_page` on that box. To do: Storvald's
    page, a hot reload test, the docs, the perf pages, then the drag.
  - BUILT 2026-12-15: those four. Names that a page may not use for a
    widget of its own any more: `Dock`, `Pane`. Changed for programs:
    `Runtime::reset_layout` takes the page; `SavedPart` has `Row` and
    `Column` and is no longer `Copy`.

- P1 · <span style='color:lightgreen'>DONE</span> · **DK12: Hide and show a pane from code.**
  The user, 2026-12-15: "Hide/show pane from code - implement. Will likely
  be needed".
  - BUILT 2026-12-15. No new word and no call of its own:
    `host.ui.set_visible(NAMES.files, false)` built before too, and left a
    lit tab over an empty place. Now a pane's `visibility` is the Dock's to
    keep: the pane goes with its tab, a place with nothing else in it folds
    with its bar, and shown again it is where it was. One new question,
    `is_pane_hidden`, for a key that does both. `visibility=gone` on the
    `Pane` line hides it at the start; `pick_tab` on a hidden pane shows
    it. Saved as `hidden` in the pane's `SavedBox`.
    Why one place in the code is enough: every write of a property ends in
    `Runtime::write_prop_by_id`, so `set_visible`, `show`, `set_visibility`
    and `set_prop` all do this.
    Checks: `dock::a_hidden_pane_leaves_its_place_and_comes_back`,
    `a_split_of_hidden_panes_folds`, `a_hidden_pane_of_a_group_gives_way`,
    `a_hidden_pane_is_saved`, `a_drag_passes_over_hidden_panes`,
    `a_hidden_pane_has_no_say_in_sizes`,
    `a_hidden_pane_stays_hidden_after_a_reload`, the tour's
    `the_summary_hides_and_comes_back`.
    Not in Storvald yet: no key of it hides the file list.
    DECIDED the same day (the user, asked about Ctrl+B for it): "no,
    leave as-is".

- P1 · <span style='color:lightgreen'>DONE</span> · **DK13: A `Dock` in a widget's body.**
  The user, 2026-12-15: "Dock inside widget - how easy is it to implement?"
  What works today, checked: a widget with a `slot` and the Dock in the
  page's fill of it (`dock::a_dock_fills_a_widgets_slot`), and a Dock in a
  child page, as each Storvald project has.
  What a Dock in the body itself needs:
  1. In the compiler, small: a Dock's lines are found again by its name;
     in a body the name has the widget's in front, one a copy.
  2. In the written Rust, the larger part: the panes' enum and the
     handlers that carry it are a page's today; a widget needs its own,
     and a widget with code hears `Handler::PaneClosed(…)`. The same work
     lifts the same limit of `Tabs` (G9020).
  3. Saving, nearly nothing: the part is named `frame/work`.
  A Dock in a `repeat`'s row is another matter: rows are used again for
  other items, so each layout would have to be kept by the item's key.
  Claude: not now; with the next work on `Tabs` in a widget.
  DESIGN, confidence medium.
  - DECIDED 2026-12-15 (the user): "Dock inside a widget - do it".
    Claude's choices before the first line of code: the enum is the
    build's, one a widget, named as a `choice`'s there (`Dock work` in
    `widget Frame` gives `FrameWorkPane`); a widget with code hears
    `FrameHandler::PaneClosed(FrameWorkPane)`, one without passes it out
    with its signal; a widget whose body IS the Dock has it as
    `names.work`; a copy with no name is refused, for its layout could not
    be saved. `Tabs` gets all of it too.
  - BUILT 2026-12-15, as those choices say. A page hears the pane of a
    widget with no code through the signal its Dock raises
    (`Handler::LeftClosed(FrameWorkPane)`); the `signal` line says nothing
    of it. A Dock in a `repeat`'s row stays refused, for the reason
    above.
    Found on the way and fixed: since the Dock came (`7e221b0`) a `repeat`
    in a widget's copy with no name got no row type written, and such a
    page's Rust did not compile.
    Checks: `crates/gogo-ui/tests/tabs_in_widgets.rs` (9 tests), the
    tour's `two_workbenches_keep_their_own_panes`, whose page is compiled
    by Rust with a widget with code (`workbench.gogo`) and one without
    (`sections.gogo`).

- P2 · <span style='color:orange'>LATER</span> · **DK14: A pane in a window of its own.**
  The user, 2026-12-15: "Tab as own windows sounds intriguing, what would
  it take?" PROPOSED by Claude, read in the source, nothing built.
  The way in: the panes stay in the one page, and the second window shows
  another part of it. A Dock already says where each pane lies; a window is
  one more place, a rectangle beside the page that only that window draws.
  So a pane keeps its text, its caret and its scroll place, and a drag from
  one window to the other is the drag there is.
  The other way, a page stack a window, moves only panes filled by a child
  page, and a `Pane` written in the file could not leave.
  1. TurboDot, the largest part: `Loop` holds one window, one surface, one
     size, one cursor, one text input, and takes no notice of which window
     an event is for (`window_event(.., _id, ..)`). What belongs to a
     window goes into a struct of its own. The GPU device and the letters
     it keeps are shared.
  2. gogo: a layout with more than one root rectangle, and a list of draws
     for each. The open question is two monitors with another scale each:
     a page has one number of pixels an epx today.
  3. The Dock: a drop outside every window opens one at the pointer; the
     last pane out closes it; closing it brings its panes back; saved with
     the window's place (`SavedLayout`), and held to the monitors there
     are, as the main window's is.
  Limits from outside: Wayland tells no program where its windows are, so
  there a pane could leave by a command and not by a drag; Android has no
  second window. Where windows overlap winit does not say which is on top:
  on Windows the system has to be asked.
  Order: 1 alone first (a second window from code, with a page of its own,
  is useful by itself), then 2 with a command, then the drag.
  DESIGN, confidence medium; step 2's two scales are the risk.
  - ASKED 2026-12-15 (the user): "part 1 for own window - what's the
    benefit, if any?" Claude: none for Storvald by itself; it pays with the
    first window that is no pane (settings, a session on another monitor).
  - DECIDED the same day (the user): "2nd window - later".

- P3 · <span style='color:orange'>LATER</span> · **DK15: No drop above everything.**
  The user, 2026-12-15: "Drop above everything- what do you mean?" A drop at
  the Dock's left, right or bottom edge lays the pane along that whole
  side. At the top edge lie the tabs, and a drop there is a place between
  two of them (DK6), so no drop lays a pane along the whole top.
  PROPOSED: a pointer that is dragged out over the Dock's top edge (in
  Storvald: onto the strip of project tabs) means that side.
  DESIGN, confidence medium.
  - DECIDED 2026-12-15 (the user): "above everything - not needed yet".

- P1 · <span style='color:red'>TODO</span> · **DK16: A click in another group does not say which pane is in use.**
  The user, 2026-12-16: "if I click on ic_launcher_background.png tab or
  inside the tab, tree does not select file on left" (a picture over a
  group of three tabs, the tree on the lower group's picked file).
  A Dock keeps the group used last (`Dock::active`, `dock.rs`): a press
  anywhere in a group makes it so (`note_dock_use`), and
  `host.ui.picked_tab(dock)` gives that group's picked pane. `on:change=`
  fires only when a pick shows another pane in its group
  (`Dock::pick`). A press on a group's tab that is already picked, or
  inside its pane, changes the pane in use and says nothing.
  USER SEES: the tree stays on the file of the other group.
  Check: a test with two groups, red when a click on the other group's
  picked tab or inside its pane sends no `on:change=`.
  PROPOSED (Claude's, for review): `on:change=` of a Dock fires when the
  pane in use changes, the one `picked_tab` gives: a pick in a group, a
  pick of the picked tab of another group, and a press or the keyboard's
  cursor anywhere in another group's pane. A press on a tab says it at
  its lift, when the tab is picked, not twice. As VS Code's file list
  follows the editor group a click goes into.
  SILENT-DROP, confidence high.
  - BUILT 2026-12-16 as proposed (Claude's, for review). PENDING - the
    user's eyes on it in the window.
    - gogo: `on:change=` of a Dock comes each time the pane in use is
      another (`Dock::tab_in_use`). A press on a tab of a group's strip
      notes nothing at the press; the tab's pick at the lift says it, once.
      A press on a strip's empty room puts its group in use.
    - TurboDot hands a page the Dock's `change` when a press went to a
      page shown in one of its panes (the picture, the text of an open
      file).
    - Storvald: the tree selects the file of a pane put in use when that
      is another file than the one put in use before. A press in the
      tree, then in the same file's pane, leaves the tree where the person
      put it (as VS Code, which follows the editor in use, not each click
      in it). At a start, the file the tree was left on counts as in use.
    - BREAK: `Runtime::note_dock_use` is gogo's own now; a host calls
      `Input::note_dock_use(&page, &mut rt, node)` and hands the page the
      events it returns. `pick_tab` of a Dock returns whether the Dock's
      picked pane changed (the one in use), not whether its group showed
      another. Neither is used in FanRust.
    - Tests: `another_pane_in_use_is_said` (gogo),
      `a_click_in_another_group_selects_its_file_in_the_tree` (Storvald).
      Six red checks went red: the picked tab of another group says
      nothing (both tests), a press in a pane says nothing, a press on a
      tab says the pane its group showed first, a press in a child page
      not handed to its page, a click back in the same file's pane moves
      the tree.
- P1 · <span style='color:orange'>PENDING</span> · **DK17: A closed pane's room goes to one neighbor.**
  The user, 2026-12-31: "if I have 3 panes side-by-side and close one of them,
  the other 2 get spread proportionally. I'd rather the pane next to it take the
  available space - either on the right or on the left of it. If there are 2
  panes next and one is a Project pane, size the other. If 2 Project spaces,
  either size one of the Project spaces or maybe leave empty? Goal is to keep
  sizes as I set them, which I usually do for project panes. any ideas lmk"
  Today each box of a row has either a share of the row (`fill`: files, chats,
  terminals) or a width (`width=300`: a Project pane). A closed box's room is
  shared by all `fill` boxes of the row (`Part::prune`, `write_looks` in
  `crates/gogo-ui/src/dock.rs`).
  USER SEES: widths they dragged are gone after each close.
  - PROPOSED 2026-12-31 (Claude; waits for the user's go). One box takes the
    room, all others keep their width to the pixel. The first that fits:
    1. the box that gave up room as the closed one opened, when it is still
       beside it: closing undoes opening;
    2. the `fill` neighbor on the left, then on the right;
    3. between two Project panes: the nearest `fill` box of the row. The
       Project pane in between moves over and keeps its width;
    4. no `fill` box in the row: the last Project pane takes the room, as
       today, and has its own width again once a file opens.
    The same in a column, with heights. A pane dragged away counts as closed.
    Check: rows of `fill` and sized boxes, one closed, the width of each other
    box before and after.
  - The user, 2026-12-31, with a picture of `Project | a chat | test.yml`:
    "just tried - if I close test.yml, the project pane expands. I expect only
    the one on the immediate left to expand ("Pick not working ...")". Taken as
    the go for the rule above, whose point 2 says that.
  - DECIDED 2026-12-31 (the user): "closing pane rule sounds good. implement,
    careful about edge cases like missing panes opening one, then closing
    another then closing the one opened etc."
  - BUILT 2026-12-31. `RoomSharing` in `crates/gogo-ui/src/dock.rs`: each box
    knows its size at the last layout, the box it took room from, and the size
    it had before others were dropped beside it. What a person sees:
    - The pane that gave up room has it back, also when a pane in between
      closed first: its room is passed on.
    - A pane with a `width=` on its line (Storvald's "Project") keeps its width
      wherever it was dragged. Halved by a drop beside it, it grows back to the
      width it had and no further.
    - Another project's tree keeps its width too. It is a `repeat`'s pane, whose
      line has no width: new `host.ui.keep_pane_width(pane)` says so, and a
      layout that is put back keeps that in mind.
    - A pane dropped beside another changes no third one: before, the bar's 1
      epx was taken from every `fill` box.
    - A hidden pane has no say in it. In a window too small for the least sizes,
      shares are added up as before.
    - Not changed: hiding the tree by its button gives its room to all others by
      their shares, and showing it takes the same back.
    Checked: 8 new tests in `crates/gogo-ui/tests/dock.rs`, two of them with
    random opens, drops, bars and closes (30 and 12 rounds; once 350 and 90).
    Each part of the rule was broken once, and a test went red. In Storvald
    `a_guest_tree_keeps_its_width_as_a_file_closes`.
- P2 · <span style='color:orange'>PENDING</span> - the user's eyes on it · **DK18: The place of files stays, empty, beside other open files.**
  Found while building DK17. Storvald's Dock writes one `Tabs editors`. By DK8's
  point 5 a `Tabs` stays as its last pane closes, and shows its `empty` block.
  A group made by a drop goes with its last pane.
  USER SEES: `Project`, a chat in `editors`, a file dropped at its right. The
  chat closed leaves "Press a file to open it here." in the middle, and the file
  keeps its width. The file closed in place of it: the chat takes the room.
  Which of the two happens depends on which one was there first.
  - GO 2027-01-01, the user: "yes", to "When the last file in a group closes,
    should the empty group close too if other files are open beside it?"
  - PROPOSED 2026-12-31 (Claude; waits for the user's go): an emptied `Tabs` goes
    as any other group does, when another group shows panes of its `repeat`.
    Its room goes by DK17's rule. The group that is left is the `Tabs` from
    then on: new files open there. The `empty` block shows when no file is open
    at all, so the middle of the window still never vanishes.
    Cost: a file can no longer be dropped into the emptied place; it is dropped
    at a side of the other, as at first.
    Check: both files of a pair closed in either order leave the other one with
    all the room, and the next file opens beside it.
  - BUILT 2027-01-01 (`Dock::hand_on_emptied_tabs`), narrower than proposed: the
    group that is left stands in only from a box of the same row or column, and
    only when that box has nothing but open files in it. Found by random
    rounds: with "Project" over a terminal at the left, closing the chat made
    "Project" as wide as the window. There "Press a file to open it here." stays,
    as before.
    What the group that is left took of "Project" goes back to "Project" at once:
    it would only have as that group closed, which it does not any more.
    Checks, each seen red: `an_emptied_tabs_goes_while_files_are_open_beside_it`,
    `a_list_gets_its_width_back_as_a_tabs_goes`; 600 random rounds of drops and
    closes, 30 in the suite; in Storvald the end of
    `a_press_on_the_lines_a_command_wrote_shows_them`.
- P3 · <span style='color:orange'>PENDING</span> - the user's eyes on it · **DK19: A dragged "Project" takes half of the pane it lands beside.**
  Found while building DK17. `Dock::put_beside` halves the group a pane is dropped
  beside, also for a pane that keeps its width (`RoomSharing::keeps_size`).
  USER SEES: "Project", 300 wide, dragged to the right of a chat: the mark covers
  half of the chat, and the tree is that wide.
  - GO 2027-01-01, the user: "yes", to "Should the Project pane keep its width
    when you drag it beside a chat?"
  - PROPOSED 2026-12-31 (Claude; waits for the user's go): a pane that keeps its
    width takes that width with it, at most half of the pane beside it. The
    mark shows that width while it is dragged.
    Check: the mark and the pane let go are 300 wide.
  - BUILT 2027-01-01 (`Dock::size_to_keep`): also at the Dock's own edge, where
    any other pane gets a third, for a `height=` under or over another pane, and
    for a pane window let go over the Dock. Beside a pane that is too narrow it
    takes half, as before.
    Check, seen red: `a_pane_with_a_width_keeps_it_where_it_is_dropped`.
- P2 · <span style='color:orange'>PENDING</span> - the user's eyes on it · **DK20: A row of "Project" dragged out becomes a tab where it is dropped.**
  The user, 2027-01-01: "something to add: ability to drag file, terminal
  session, run live, create, New terminal etc etc. out into a tab. I catch
  myself doing it occasionally. Show a shadow rect with the file name/action
  name similar ot VS code in this case".
  USER SEES today: a press opens the thing in the group in use; a drag of the
  row does nothing, and the place is picked in a second step, by its tab.
  - PROPOSED 2027-01-01 (Claude; waits for the user's go). While a row is
    dragged, a small label with its name follows the pointer, and the Dock shows
    the mark it shows for a tab. Let go, the row's thing opens there and stays
    open; one that is open already moves there. `New terminal`, `New session` and
    `Create` make a new one at that place, and the program runs live there.
    Folders and headings do not drag; Esc, or a drop outside the panes, does
    nothing.
    gogo: `on:drag_out=`, which only a `Tabs` has (G0072), on a `Tree` and a
    `List` too. TurboDot: one call that shows the label and the mark in any page
    with a Dock that says `on:pane_from_outside=`, which hears the drop as it
    hears a pane window's (`show_outside_pane_landing`, `drop_outside_pane`).
    Check: a file, a terminal and `New terminal` dropped at a side of a chat
    each open there; a drag that ends outside opens nothing.
  - GO 2027-01-01, the user: "build as you suggest love the on:drag_out idea so
    it's reusable and fits with current struture well. Esc acncels the drag
    operation. Letting go outside the panes - should we have it create a window
    with a tab?"
  - Claude to the question: yes, outside Storvald's windows, as a tab dragged out
    gets one. Inside the window, over the tree it came from or the title bar,
    nothing happens, so a person can change their mind.
  - BUILT 2027-01-01. A file, a chat, a session, a terminal, the program that
    runs live, `New terminal`, `New session` and `Create` drag out. The name is on
    a dark plate beside the pointer. What is open already moves. In another
    project's panes the row is a guest, as its tab is. A file only looked at, and
    a conversation of another program, are kept once dragged.
    - gogo: `on:drag_out=` on a `List`, a `Tree` and their rows. With a mouse
      after 4 px, with a finger after half a second. `DragLabel`, the plate.
    - TurboDot: `Host::drag_as_pane(key, "main.rs")` in that handler, and
      `Host::panes_from_outside()` where the list and the Dock are one page. The
      tour's desk page shows it, and the cookbook ("How does the person arrange
      the panes of a page?").
    - Two faults of gogo found on the way, both fixed. A pane dropped beside an
      empty place was lost: USER SEES a tab dragged in from another window gone.
      In a Dock with a `List` in a pane, `row_for_key` could find the List's row.
    - Limits. Outside Storvald's windows the name stays at the window's edge. A
      session that runs in another program, such as VS Code, drags too, and that
      program then comes to the front. A mouse drag that starts on a folder does
      not scroll the tree.
    - Checks, each seen red: `crates/storvald/tests/dragged_rows.rs`,
      `crates/turbodot/src/program/pane_drag_test.rs`, `a_row_is_dragged_out`,
      `a_pane_from_outside_lands_in_an_empty_group`,
      `a_docks_rows_are_its_panes_not_those_of_a_list_in_one`. Not tried by Claude:
      a real mouse over two windows and over the desktop.
  - The user, 2027-01-01: "sounds good. Also under the file name mention "Esc or
    drag over window title to cancel". That way it's discoverable."
    - BUILT 2027-01-01, in those words, small and dim under the name.
      `host.drag_as_pane(key, "main.rs", "Esc to cancel")`: the line is the app's
      own, `""` for none. Over the title, on a project's tab too, no place is
      marked and letting go does nothing. On macOS and Linux the title is the
      system's, and a drag let go there opened a window: it gives up there too now.
    - Limit: a pane's own window has its tabs in the title, and a row let go there
      becomes one of them. The mark shows it.
    - Checks, each seen red: `the_label_of_a_drag_stays_in_the_window`,
      `a_drag_that_ends_in_nothing_opens_nothing`. Not tried: macOS and Linux.
- P2 · <span style='color:orange'>PENDING</span> - the user's eyes on it; built 2027-01-01 · **DK21: A row dragged out of the window goes along with its title.**
  The user, 2027-01-01: "when you drag row out, make sure to drag with the
  title".
  USER SEES today: inside Storvald the row's name follows the mouse. Over the
  desktop the name stays at the window's edge, and the new window comes only
  once one lets go. A tab dragged out is a window at once, held by its title.
  - PROPOSED 2027-01-01 (Claude; waits for the user's pick). (1), recommended: as
    a tab does. Once the mouse leaves Storvald's windows, a window with the
    row's tab opens under it, held by the title. Back over the panes it is
    see-through and the mark shows. Esc takes it away. A terminal, a session and
    `Create` start only when one lets go, so Esc leaves nothing behind. (2): the
    small plate with the name alone goes along over the desktop.
  - Another reading: the name did not show inside the window. Asked.
  - GO 2027-01-01, the user: "yes, build 1."
  - SHIPPED 2027-01-01. Once the mouse leaves Storvald, a window goes along
    with it, held by its title: the row's icon and name there, an empty page
    under it. Let go, and the row's own window opens in its place, as large.
    Esc takes it away, and nothing was started for it.
    - Other than proposed: back over Storvald that window hides, and the small
      plate with the name shows beside the mouse again, with the mark. A
      see-through window over the panes would cover what the mark shows.
    - TurboDot draws the window (`Program::is_pane_dragged_as_window`,
      `dragged_pane_lists`; `start/dragged_pane_window.rs`), so a page of any
      app gets it with no line of its own. It takes neither the keyboard nor
      the mouse.
    - Windows alone. On macOS and Linux the name stays at the window's edge,
      and the window opens when one lets go, as before.
    - Checks: `a_row_dragged_outside_is_a_window`,
      `it_goes_when_the_panes_own_window_is_there`, and with real windows
      `a_dragged_row_is_a_real_window_outside`. Not tried: a person's mouse.
- P2 · <span style='color:orange'>PENDING</span> - the user's eyes on it; built 2027-01-01 · **DK22: The name beside a dragged row has the row's icon.**
  The user, 2027-01-01: "also while dragging in the small "ghost" mode with name
  and "esc ..." - show the icon on the left of the name, similar to how it
  appears in the treeview."
  - SHIPPED 2027-01-01. The icon the row has in the tree. `+ New terminal`,
    `+ New session` and `+ Create` have none there: they get their tab's.
    `host.drag_as_pane(key, DragLabel { name, icon, hint })` takes it.
    - Checks: `a_dragged_row_keeps_its_icon`,
      `the_label_of_a_drag_stays_in_the_window`.
- P2 · <span style='color:orange'>PENDING</span> - the user's eyes on it; built 2027-01-01 · **DK23: A window dragged out is smaller.**
  The user, 2027-01-01: "when dragging out of screen - drag as smaller screen
  than usual, maybe a quarter of the display size or something like that -
  suggest options if any".
  - SHIPPED 2027-01-01. Half as wide and half as high as the display under the
    mouse: for a row exactly that, for a tab at most that (a narrow pane stays
    narrow). A window that comes back at the next start keeps its size.
    - Other ways, for the user to pick: (2) small while it is dragged, and as
      large as the pane was once let go; (3) as large as the last window one
      dragged out and resized.
    - Checks: `a_window_dragged_out_is_no_larger_than_said`,
      `a_row_let_go_outside_gets_a_window`.
