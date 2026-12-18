# A tree control for gogo ("Tree") — design options, none agreed (2026-12-14)

Why this file exists: the user asked on 2026-12-14 for a design of a
tree view control, "with pros/cons with goals of ergonomics, ease of
use, rust-y, performant" (point 5 of the paste that starts "Meanwhile
update Starvald/Turbodot/Gogo as follows"). Its first use is Storvald: a
project's folders and files, "flat list for now". Design changes go to
the user before they are built, so every point here is PROPOSED by
Claude and waits for the user's word.

How it was produced: by reading gogo's code and docs on 2026-12-14
(`crates/gogo-ui/src/runtime.rs`, `layout.rs`, `input.rs`, `page.rs`,
`document.rs`, `docs/REFERENCE.md`, `perf/expected_counts.txt`). NOT
run: no example below was compiled, and nothing was measured for this
file. Each word in an example that exists today was checked by reading
`page::legal`'s rows and the reference; each new word is marked NEW.

Sources of truth: [REFERENCE.md](REFERENCE.md) "Repeat (lists from
data)" and "List (selection over items)"; the master plan
[todo-storvald-masterplan.md](todo-storvald-masterplan.md); the perf
tracker [todo-perf.md](todo-perf.md).

Statuses: <span style='color:red'>TODO</span> /
<span style='color:lightgreen'>DONE</span> /
<span style='color:deepskyblue'>DECIDED</span> /
<span style='color:orange'>LATER</span> (deliberate future work) /
<span style='color:gray'>CUT</span> (decided against).
Flip TODO→DONE keeping the original text; the resolution goes in an indented
sub-line.

## Overview

| Title | Pri | Status | Class | If left as-is (what the user hits) |
|---|---|---|---|---|
| TR1: A List makes, measures and places a row for every item | P1 | <span style='color:lightgreen'>DONE</span> 2026-12-15: `row_height=` | MEASURE | a folder of 10,000 files opens slowly and scrolls slowly, as a List and as any tree built on it |
| TR2: Which shape the tree takes in a `.gogo` file | P1 | <span style='color:lightgreen'>DONE</span> 2026-12-15, design B, DECIDED by Claude for the user's review | DESIGN | no tree: every app writes its own from a List |
| TR3: Who keeps which rows are open | P2 | <span style='color:lightgreen'>DONE</span> 2026-12-15: the Tree, by key | DESIGN | open folders close at a re-sort or a hot reload, or every app keeps the set by hand |
| TR4: A row's key is its path | P2 | <span style='color:lightgreen'>DONE</span> 2026-12-15: the key is what `by` names; `by` is required | DESIGN | two files named `mod.rs` in two folders are refused as one key (G9103) |
| TR5: Selecting many rows with Shift and Ctrl | P3 | <span style='color:lightgreen'>DONE</span> 2026-12-15 | DESIGN | `select=many` flips one row a tap; no range |
| TR6: Rows of different looks in one tree | P2 | <span style='color:lightgreen'>DONE</span> 2026-12-15: `for_type=` and `type=` | DESIGN | a folder, a file and a heading under a file all look the same |
| TR7: A row's children are read when it first opens | P2 | <span style='color:lightgreen'>DONE</span> 2026-12-15 | DESIGN | opening a project reads every folder under it before the first row shows |
| TR8: Keys: left closes, right opens, letters find a row | P2 | <span style='color:red'>PENDING - typed letters; built: Up, Down, Left, Right, Enter, Space, Home, End, Page Up, Page Down</span> | DESIGN | the tree works with a mouse only |
| TR9: Files change on disk under an open tree | P3 | <span style='color:lightgreen'>DONE</span> | DESIGN | a new file shows only after the folder is closed and opened |
| TR10: Renaming a row in place | P3 | <span style='color:orange'>LATER</span> | DESIGN | a file is renamed outside Storvald |
| TR11: Dragging a row to another folder | P3 | <span style='color:orange'>LATER</span> | DESIGN | a file is moved outside Storvald |
| TR12: What is built first: a flat list of one folder | P1 | <span style='color:lightgreen'>DONE</span> 2026-12-15: Storvald's project page has a Tree | DESIGN | Storvald shows no files |
| TR13: What shows under a `.md` file | P2 | <span style='color:red'>TODO</span> | DESIGN | open: the user's sentence ends before it says |
| TR14: A tap anywhere on a folder's row opens it | P3 | <span style='color:deepskyblue'>DECIDED</span> | DESIGN | one tap on a folder's name opens it and selects it |
| TR15: A row closed from code while the keyboard's cursor is under it | P4 | <span style='color:red'>TODO</span> | SUSPECT | no row shows the cursor until a key moves it |
| TR16: A widget with `code` in a Tree's row | P3 | <span style='color:lightgreen'>DONE</span> 2026-12-15 | DESIGN | a build error that says so |
| TR17: `TreeItem` lines written out in the file | P2 | <span style='color:lightgreen'>DONE</span> 2026-12-15 | DESIGN | a settings tree needs code to hand its rows |
| TR18: A `Tree` in a widget's body | P2 | <span style='color:lightgreen'>DONE</span> 2026-12-15 | DESIGN | a build error that says so (G9021) |
| TR19: Storvald's tree lit a row from its indent on, and pressed it in two colors | P1 | <span style='color:lightgreen'>DONE</span> 2026-12-15 | FOUND by the user | hover and pick covered the name's part of the row; a press showed a grey strip at its left; the tree's left edge took no mouse |
| TR20: A bare word in a `template`'s `when` is written on the body, not on the row | P2 | <span style='color:lightgreen'>DONE</span> 2026-12-15: the row's | DESIGN | a writer lights a Tree's row and gets TR19 |
| TR21: A widget with `code` in a row of a List with `row_height=` | P3 | <span style='color:orange'>LATER</span> | DESIGN | a build error that says so (G9022) |
| TR22: The row with the keyboard's cursor is taken out of the items | P4 | <span style='color:orange'>LATER</span> | DESIGN | no row has the cursor until Tab puts it on the first one |
| TR23: A widget's `value=$item.…` shows nothing | P1 | <span style='color:lightgreen'>DONE</span> | FOUND | a progress bar in a row stays empty |
| TR24: One item of a `repeat` is handed anew with all the others | P2 | <span style='color:lightgreen'>DONE</span> | DESIGN | one changed file in 10,000 makes the page build and compare 10,000 items |
| TR25: A `.md` file's row says how much of it is done | P1 | <span style='color:lightgreen'>DONE</span> | DESIGN | a tracker must be opened and counted by eye |

## What gogo has today

| Piece | What it gives a tree | What is missing |
|---|---|---|
| `repeat rows as $row by $row.id` with `Runtime::set_items` | rows from data, matched by key: a kept key keeps its row with its pressed, selected and focused look; rows are reused from a pool (`Pool`, `grow_pool`, `bind_slot`); a field feeds any property, a length too (`padding_left=$row.indent` with `ItemValue::Len`) | an item is a flat record; a `repeat` inside a `repeat`'s row is build error G9018, so rows cannot nest in the file |
| `List` with `select=one\|many\|off` | selection by key, kept across a re-sort and a hot reload; its own scroll; the cursor follows a tap; Enter and Space press a row | it makes a row for EVERY item: `set_items` binds one row an item, the layout measures them all (`Lay::stack_min`) and places them all (`place_list`, `place_stack`). No row has a depth, none opens |
| `ListItem` | the row's box, with looks for `selected`, `focused`, `held` out of the box; a `Button` inside a row takes its own press, and its handler carries the row (`Handler::ArrowPressed(row)`) | that `row` is the row's place in the pool, not the item's place in the list: code must ask `Runtime::item_key(event.node)` |
| `Scroll` | pan, fling, bars, `Runtime::scroll_into_view` | nothing a List does not already have inside it |
| `Check` whose `when selected` shows a child (`when selected moreMenu.visibility = visible`) | a row that opens and closes, written by hand: a tree whose rows are all in the file (a settings tree) works today with Checks inside Columns | rows from data: none |
| `Document` | the way to show a long thing: it lays out only the blocks near its view and guesses the height of the others (`document.rs`, `Runtime::lay_out_documents`) | it is for text; the same way is not in a List |
| Keys on a List | arrows move the focus to the nearest box in that direction (`Input::arrow_target`) | Left and Right look for a box to the side; Home, End, Page Up and Page Down do nothing on a List; no letter finds a row |

One row costs today, on the perf app's list page (100 rows,
`perf/expected_counts.txt`): opening the page allocates 2,561 times
(about 25 a row), and its first frame places 413 nodes and measures 910.
GitHub's count for that first frame is about 17.4 million instructions.
By the same numbers 10,000 rows would take about 1.7 billion
instructions, more than half a second (calculated, not measured).

## The designs

### A. No new kind: a flat List, the tree kept in code

Code keeps the tree, makes the list of rows that show (a folder's rows
only while it is open), and gives each row its indent.

```gogo
List files select=one, on:activate=RowPressed {
    empty { Label text="Empty folder", font_color=$dim }
    repeat rows as $row by $row.path {
        ListItem padding_left=$row.indent {
            Row spacing=6 {
                Button arrow text=$row.arrow, width=16, on:activate=ArrowPressed
                Label text=$row.name
            }
        }
    }
}
```

```rust
struct FileRow { path: String, name: String, depth: u16, is_folder: bool, is_open: bool }

fn item(row: &FileRow) -> Item {
    let arrow: &str = if !row.is_folder { "" } else if row.is_open { "v" } else { ">" };
    Item::Record(vec![
        ("path".to_string(), ItemValue::Str(row.path.clone())),
        ("name".to_string(), ItemValue::Str(row.name.clone())),
        ("indent".to_string(), ItemValue::Len(Epx(8.0 + 16.0 * f32::from(row.depth)))),
        ("arrow".to_string(), ItemValue::Str(arrow.to_string())),
    ])
}

// Handler::ArrowPressed(_row): `_row` is the pool's place, so the key is asked.
Handler::ArrowPressed(_row) => {
    let path: String = key_text(host.ui.item_key(event.node));
    self.flip_open(&path);                    // reads the folder at its first open
    host.ui.set_items(NAMES.rows, &self.shown_rows()).expect("each path once");
}
```

- For: nothing to build in gogo; every word exists; the app decides
  everything (what a row is, when a folder is read).
- Against, ergonomics: every app writes the same 100 lines: the open
  set, the list of shown rows, the arrow, the indent. The `row` number
  in the handler is a trap.
- Against, keys: Left and Right cannot close and open, and no letter
  finds a row: the List has no place to say so.
- Against, speed: each open or close builds every shown row's `Item`
  again (two `String`s and a `Vec` a row) and hands the whole list
  over; and TR1 applies in full.

### B. A new kind `Tree`, fed a flat list of rows

Code still hands ONE flat list, in the order the rows show when
everything is open. Each row says how deep it is and whether it can
open. The Tree keeps which rows are open, hides the rows under a closed
one, draws the arrow, moves the row in by its depth, and owns the keys.
It tells code when a row opens, so code can read that folder.

```gogo
Tree files select=one, indent=16, on:open=FolderOpened, on:activate=FilePressed {  // NEW: Tree, indent=, on:open=
    empty { Label text="Empty folder", font_color=$dim }
    repeat rows as $row by $row.path {
        TreeItem depth=$row.depth, expands=$row.is_folder {      // NEW: TreeItem, depth=, expands=
            Label text=$row.name
        }
    }
}
```

```rust
fn item(path: &str, name: &str, depth: i64, is_folder: bool) -> Item {
    Item::Record(vec![
        ("path".to_string(), ItemValue::Str(path.to_string())),
        ("name".to_string(), ItemValue::Str(name.to_string())),
        ("depth".to_string(), ItemValue::Int(depth)),
        ("is_folder".to_string(), ItemValue::Bool(is_folder)),
    ])
}

// `on:open=` carries the row's new side, as a Check's change does.
Handler::FolderOpened(is_open) => {
    let path: String = key_text(host.ui.item_key(event.node));
    if is_open && self.read_folder_once(&path) {       // its files go in after its row
        host.ui.set_items(NAMES.rows, &self.items).expect("each path once");
    }
}
Handler::FilePressed => self.preview(host, &key_text(host.ui.item_key(event.node))),
```

- For, ergonomics: the file says `Tree` and shows the two facts the
  control reads (`depth=`, `expands=`) on the row's line; nothing is
  read from a field by a hidden name. The Rust side is what a List's
  is: one `repeat`, `set_items`, keys.
- For, ease: arrows, indent, keys, and the open set come with the
  control, and the open set follows keys through a re-sort and a hot
  reload, as a List's selection does today.
- For, speed: a Tree is a List underneath, so one fix of TR1 serves
  both; a closed folder's rows cost nothing to lay out.
- Against: two new kinds and three new words. The open set is state the
  file does not show; code reads and writes it (`open_keys`,
  `set_open`, new) to keep folders open between runs.
- Against: the arrow is drawn by gogo, as a Check's box is; a writer
  who wants another arrow needs a way to restyle it (a `slot`, as a
  Slider's parts).
- A variant, B2: no new kinds, the new words on the List
  (`ListItem depth=…, expands=…`, `List on:open=`). One word fewer to
  learn, but a List would then mean two things, against "one keyword
  per concept".

### C. Rows that nest in the file

The file writes a row once and says where its children go; code hands
nested data.

```gogo
Tree files select=one {                                   // NEW: Tree
    empty { Label text="Empty folder", font_color=$dim }
    repeat rows as $row by $row.name {
        TreeItem { Label text=$row.name }                 // NEW: TreeItem
        children $row.children                            // NEW: the same template again, one level in
    }
}
```

```rust
// NEW: an item holds items. Today an item is a flat record.
Item::Record(vec![
    ("name".to_string(), ItemValue::Str("src".to_string())),
    ("children".to_string(), ItemValue::Items(vec![/* its files */])),   // NEW variant
])
```

- For: the file reads like the thing it shows, and code's data has the
  tree's own shape.
- Against, rules: it undoes two written rules: "an item is a flat
  record" and "a repeat inside a repeat is refused" (G9018: code fills
  a repeat by its one name).
- Against, speed: nested lists are an allocation a folder at every
  `set_items`; rows are matched by key level by level; and to show
  only the rows on screen the control must flatten the data anyway, so
  the flat list of B exists inside C too.
- Against, lazy folders: a folder not read yet needs a stand-in in the
  data ("children: not known").
- Against, risk: a template that holds itself is the kind of construct
  that has overflowed the compiler's stack before.

### How they compare

| Goal | A: flat List | B: `Tree`, flat rows | C: nested rows |
|---|---|---|---|
| Ergonomics | 100 lines an app | 6 lines of file, a List's Rust | shortest file, new data shape |
| Ease of use | the `row` trap; no keys | keys and open set built in | lazy folders awkward |
| Rust-like | nothing hidden, nothing announced | `Tree` announced, its two facts written | hidden recursion |
| Speed | whole list remade a click | hidden rows free; one TR1 fix | allocates a folder a set |
| Work in gogo | none | one kind over List | data model, compiler, runtime |

## The points

- P1 · <span style='color:lightgreen'>DONE</span> · **TR1: A List makes, measures and places a row for every item.**
  `Runtime::set_items` binds a row for each item (`bind_slot`, and
  `grow_pool` clones the template when the pool is short); the layout
  measures every row (`Lay::stack_min`) and places every row
  (`place_list`). The numbers are under "What gogo has today".
  USER SEES: a folder of 10,000 files takes a visible moment to open
  and to scroll, in a List and in any tree built on one.
  Check: a List of 10,000 rows in a box 600 epx tall: `nodes_placed`
  and `nodes_measured` of its first frame stay near the rows in view; a
  scroll step allocates nothing.
  PROPOSED by Claude, not agreed, two parts to weigh:
  1. Rows of one height (`row_height=` on the List, a word a Grid has
     today, NEW on a List): which rows are in view is one division, as
     VS Code's file tree does it. Rows of mixed heights would need
     guessed heights, the way a Document guesses its blocks'.
  2. Where the items live: `set_items(&[Item])` keeps its shape and
     binds only the rows in view (the items are still all made: two
     `String`s a row), or code hands a source the List asks for row
     `i` (new API). Measure the first before designing the second.
  MEASURE, confidence high for today's numbers, medium for the plan.
  - BUILT 2026-12-15 (Storvald, `Make rows in view only with
    row_height`): `row_height=` on the List, the Tree or a `template`
    line; rows of mixed heights too, each type's written, so none is
    guessed. `set_items` keeps its shape. Measured with the build's own
    checks on, so slower than a release: a scroll step takes 0.13 ms
    with 1,000, 10,000 and 100,000 items alike; `set_items` of 10,000
    new items 6 ms, of the same ones again 2 ms, of 100,000 the same
    ones again 44 ms; a folder opened among 100,000 rows 0.5 ms.
    Checks: `ten_thousand_items_make_the_rows_in_view` (28 rows for a
    view of 25; one row on, 4 nodes are placed),
    `a_scroll_through_ten_thousand_rows_allocates_nothing`, and
    `a_list_of_rows_in_view_does_what_a_list_of_all_rows_does` (the two
    Lists side by side through random scrolls, taps, keys and item
    changes; 400 seeds of 220 steps run once by hand, 2 in the suite).

- P1 · <span style='color:lightgreen'>DONE</span> · **TR2: Which shape the tree takes in a `.gogo` file.**
  The three designs above.
  USER SEES: with none, every app builds its tree from a List.
  Check: the tour gets a page with a tree of this repository's own
  folders; a test opens and closes a folder by tap and by key.
  PROPOSED by Claude, not agreed: B. Reasons: it keeps the data model
  code already knows (one flat list, keys); what the control does is
  announced by its own keyword and its inputs are written on the row's
  line; a closed folder costs nothing; and it shares TR1's fix with
  every List. A stays possible for an app that wants its own tree. C is
  set aside: it breaks two rules and gains only a shorter file.
  Breaks: none (new kinds and words only).
  DESIGN, confidence medium.
  - The user 2026-12-15, designing tabs (todo-tabcontrol.md, TB1,
    Design E): "also think about Tree which will come shortly. would be
    good to consider it in the design so gogo feels cohesive".
    PROPOSED by Claude, not agreed: B stays, read as one family with
    `List`/`ListItem` and `Tabs`/`Tab` (the container owns scroll, keys
    and pick; the row is a written line; one `repeat … by` a key;
    handlers carry the key). Two changes to B for it: the arrow is a
    part the row's body writes, answering a state of the `TreeItem`
    (NEW, `expanded`), so it is restyled as a tab's title is, where B
    had gogo draw it; and a Tree whose rows are all written in the file
    (a settings tree) shares one body through `template TreeItem …`,
    the word proposed for Tabs.
  - DECIDED by Claude 2026-12-15 for the user's review (the user, away
    for the night: "once you finish the tab, do the tree as well … any
    design choices lmk at the end with explanation"): design B, as "The
    build" below writes it, with the words `level=`, `leaf=`, `indent=`,
    `when opened`, `when leaf`, `on:open=`.
  - BUILT 2026-12-15 (Storvald, `Add Tree and TreeItem kinds`): kinds `Tree` and `TreeItem`. Checks:
    `crates/gogo-ui/tests/tree.rs` (16) and the tour's tree page with
    three tests (a tap, a folder read when first opened, the keyboard).
    Not built, each named in REFERENCE "Tree": `TreeItem` lines written
    out beside the `repeat` (the settings tree above), a widget with
    `code` in a row, a Tree in a widget's body or a repeat's row.

- P2 · <span style='color:lightgreen'>DONE</span> · **TR3: Who keeps which rows are open.**
  USER SEES: folders that close by themselves when files are sorted
  again, or an app that keeps the set by hand.
  PROPOSED: the Tree keeps it, by key, as a List keeps its selection
  (`list_sel`): it follows a re-sort, and a hot reload carries it
  (`Runtime::carried_to` names the new field). Code reads it and writes
  it (`open_keys`, `set_open`, NEW) to store it with a project. A write
  from code raises no event, as `set_selected` raises none.
  Check: open a folder, hand the rows over in another order: it is
  still open. DESIGN, confidence medium.
  - BUILT 2026-12-15 (Storvald, `Add Tree and TreeItem kinds`): as proposed, with the words `opened_keys`,
    `is_opened`, `set_opened`, `set_opened_keys` (the "open" family, see
    "The build"). Checks: `open_rows_follow_their_keys_through_new_items`,
    `a_hot_reload_keeps_the_open_rows`, `code_opens_rows_by_key`.

- P2 · <span style='color:lightgreen'>DONE</span> · **TR4: A row's key is its path.**
  A `repeat` refuses two rows with one key (G9103), and two folders can
  each hold a `mod.rs`.
  PROPOSED: the key is the row's path from the project's folder
  (`src/ui/mod.rs`); a row under a file (TR13) adds its own part
  (`docs/plan.md#Goals`). A rename is then a new key: the row's open
  and selected sides are carried over by the code that renamed it.
  Check: two `mod.rs` rows in one tree. DESIGN, confidence high.
  - BUILT 2026-12-15 (Storvald, `Add Tree and TreeItem kinds`): the key is whatever the `repeat`'s `by` names,
    and a Tree's `repeat` must have one (G9021). The tests' and the
    tour's rows use the path (`src/ui/home.gogo`); every handler of a
    row carries that key. A rename is the code's, as proposed.

- P3 · <span style='color:lightgreen'>DONE</span> · **TR5: Selecting many rows with Shift and Ctrl.**
  `select=many` flips the tapped row; there is no range.
  PROPOSED: under `select=many` with a mouse, a plain click picks one
  row, Ctrl+click flips one, Shift+click picks from the last picked row
  to this one; a finger's tap keeps today's flip. The same for a List.
  Not needed for the first Tree. DESIGN, confidence medium.
  - BUILT 2026-12-15 (the user: "add […] shift ranges"; Storvald,
    `Add Home, End, page keys and ranges for rows`), for a List and a
    Tree, as proposed, and on the keyboard: Shift with an arrow, Home,
    End or a page key picks from the row picked last to the cursor;
    Ctrl+A picks every row that shows; Ctrl+Shift+click adds a range.
    A click with Ctrl or Shift picks only (no `open`, no `activate`).
    A VISIBLE DIFFERENCE: under `select=many` a mouse's plain click
    picks its row alone, where it flipped the row before. Checks, in
    `crates/gogo-ui/tests/tree.rs`:
    `a_mouse_picks_one_row_a_flip_or_a_range`,
    `shift_with_a_key_picks_a_range_and_ctrl_a_every_row`,
    `a_range_in_a_tree_opens_no_row_and_skips_the_rows_folded_away`,
    `select_one_takes_no_range`; red with `pick_range` turned off.

- P2 · <span style='color:lightgreen'>DONE</span> · **TR6: Rows of different looks in one tree.**
  A folder, a file and a heading under a file want different looks,
  and a `repeat` has one template.
  PROPOSED: one template whose parts follow the row's fields, which
  works today: `Image source=$row.icon`, `font_color=$row.color`,
  `visibility=$row.badge_vis`. A second template for a row kind
  (`TreeItem for=heading`) only if that proves too little.
  Check: a folder row and a file row show different pictures from one
  template. DESIGN, confidence medium.
  - BUILT 2026-12-15 (Storvald, `Add Tree and TreeItem kinds`): two states of the row a `when` answers,
    `opened` and `leaf`, so a folder turns its arrow and a file hides
    it from ONE template (check: `a_leaf_hides_its_arrow`). FOUND: a
    value an item writes is over every `when`, so a part a state must
    change is written in the file, not handed by the item. A second
    template a row kind is not built.
  - BUILT 2026-12-15 (Storvald, `Make rows in view only with
    row_height`): the second template: `template TreeItem for_type=note`
    and `TreeItem type=$item.type`, in a List as well. Checks:
    `an_items_type_picks_its_body`, `a_written_row_names_its_type`.

- P2 · <span style='color:lightgreen'>DONE</span> · **TR7: A row's children are read when it first opens.**
  PROPOSED: a row with `expands=true` and no deeper row after it has
  its arrow and no children. Opening it raises `on:open=`; code reads
  the folder and hands the list over with the new rows after it. Until
  then the Tree shows nothing under it; code that reads slowly (a
  network folder) hands a row that says "Loading…" first. A local
  folder is read in the handler: no thread.
  Check: `on:open=` comes once an open, with the row's node; the rows
  handed in show under the row in the same frame.
  DESIGN, confidence medium.
  - BUILT 2026-12-15 (Storvald, `Add Tree and TreeItem kinds`): as proposed, but the row is one with no
    `leaf=true` (there is no `expands=`), and the handler gets the
    row's KEY and its new side (`Handler::FolderOpened(ItemKey, bool)`).
    Checks: `a_folder_with_no_rows_yet_opens_and_shows_the_rows_handed_after`,
    the tour's `a_folder_is_read_when_it_is_first_opened`.

- P2 · <span style='color:red'>PENDING - typed letters</span> · **TR8: Keys: left closes, right opens, letters find a row.**
  PROPOSED, as VS Code and Windows do: Up and Down move the cursor;
  Right opens a closed row, and on an open one goes to its first child;
  Left closes an open row, and on a closed one or a file goes to its
  parent; Enter presses; Home and End go to the first and last row;
  Page Up and Page Down move a view's height; typed letters go to the
  next row whose text starts with them. Home, End, the page keys and
  the letters for a List too.
  Check: one test a key. DESIGN, confidence high.
  - BUILT 2026-12-15 (Storvald, `Add Tree and TreeItem kinds`): Up, Down, Left, Right, Enter and Space, as
    proposed (check: `the_arrows_open_close_and_walk_the_rows_that_show`,
    the tour's `the_keyboard_opens_and_closes_a_folder`). Home, End,
    Page Up, Page Down and typed letters are not built, for a Tree or
    a List.
  - BUILT 2026-12-15 (the user: "add home/end/page keys"; Storvald,
    `Add Home, End, page keys and ranges for rows`): Home and End for
    a List, a Tree and a Tabs; Page Up and Page Down for a List and a
    Tree (`Key::PageUp`, `Key::PageDown`, NEW; TurboDot hands them
    on). Page Down goes to the last row whole in view, and from that
    row one view's length on. Checks:
    `home_end_and_the_page_keys_move_the_cursor_by_rows_and_by_views`,
    `end_stops_at_a_closed_rows_own_row`, and the Tabs' arrows test;
    red with the keys' target turned off. Typed letters: not built
    (the user's list of 2026-12-15 left them out).

- P3 · <span style='color:lightgreen'>DONE</span> · **TR9: Files change on disk under an open tree.**
  PROPOSED: the control needs nothing new: code hands the rows again,
  and keys keep each row's open, selected and focused sides; a row
  whose file is gone leaves, and its key stays in the selection unseen,
  as a List's does. The watcher is Storvald's (TurboDot's hot reload
  already watches page files). Check: hand the rows over with one file
  less while a row below it is selected: the selection stays on its
  file. DESIGN, confidence medium.
  - BUILT 2026-12-15 (Storvald, `Show how much of a tracker is done in
    file tree`), with the watcher in TurboDot, not in Storvald (the
    user: "that's the reusable engine"): `host.files.watch(folder)` and
    `stop_watching`, heard in `Page::files_changed(host, changed)`;
    cargo feature `file_watch` (crate `notify`), on by default, nothing
    on Android. A list comes 50 ms after the last write, 250 ms after
    the first at most. Since the same day (MP21) the watch
    starts on a thread of its own and says when it has begun, so a save
    between a page's read and that moment is not missed.
    Checks: `a_folder_on_the_disk_says_what_changed_in_it` (a real
    folder), `the_loop_tells_a_page_which_files_changed_on_the_disk`,
    `the_tree_follows_the_disk` (made, renamed, deleted; the open
    folders and the picked file stay), each red with its piece out.

- P3 · <span style='color:orange'>LATER</span> · **TR10: Renaming a row in place.**
  An `Input` in the row, shown by a field (`visibility=$row.edit_vis`),
  works with today's words; the key change is TR4's.

- P3 · <span style='color:orange'>LATER</span> · **TR11: Dragging a row to another folder.**
  gogo has no drag of a row onto a row. Its own design, after the tree.

- P1 · <span style='color:lightgreen'>DONE</span> · **TR12: What is built first: a flat list of one folder.**
  The user: "Show folder list of files - flat list for now".
  PROPOSED order:
  1. Now, with what exists: Storvald's file list is a plain `List`
     with one `repeat`, keyed by file name, one tap opens the preview
     (`on:activate=`). Good to a few hundred files.
  2. TR1 for the List: only the rows in view.
  3. `Tree` and `TreeItem` (TR2, TR3, TR4, TR7) with Up, Down, Left,
     Right; Storvald's list becomes a Tree by changing two words and
     adding `depth` to its items.
  4. The other keys (TR8), then TR5 and TR6 as Storvald needs them.
  A flat list stays a `List`: a Tree whose rows are all at depth 0
  would work, but would say "tree" where there is none.
  DESIGN, confidence medium.
  - BUILT 2026-12-15 (the user: "do the storvald's own file tree, md
    files appear as--is for now"): the Tree came before the plain List,
    so Storvald's project page went straight to it
    (`crates/storvald/ui/project_page.gogo`, `src/project_page.rs`):
    the project's folders and files at the left, a folder read from
    the disk when it opens (and every open folder read again then, so
    a file made since shows), a pressed file named at the right.
    Checks: `crates/storvald/tests/project.rs` (4); with the read at a
    folder's open taken out, 3 of them fail. DECIDED by Claude for the
    user's review: folders first, then files, each by name with no
    notice of capitals; `.git` is left out and nothing else; the tree
    is 300 epx wide (no splitter yet); which folders are open is not
    kept between runs; no pictures beside the names. Steps 2 and 4 of
    the order above are TR1 and "The second build".

- P2 · <span style='color:red'>TODO</span> · **TR13: What shows under a `.md` file.**
  The user's point 6 reads: "interface will kind of feel like VS code,
  but under each .md file in the list/tree we'll show" and ends there.
  A likely reading, NOT built on: rows under the file for things found
  in it, such as its headings or its todo items. gogo's Markdown reader
  (`read_markdown`, `Blocks`) already finds a text's headings and
  tasks. With B such rows are ordinary rows one level deeper (TR4,
  TR6). Waits for the user's sentence. DESIGN.
  - The user 2026-12-15: "md files appear as--is for now": a `.md`
    file is a row like any file. The small tracker control the user
    named on 2026-12-14 (master plan, MP10) stays to design.

- P3 · <span style='color:deepskyblue'>DECIDED</span> · **TR14: A tap anywhere on a folder's row opens it.**
  DECIDED by Claude 2026-12-15 for the user's review: a tap on a row
  that is no leaf picks it, flips it and presses it, wherever on the
  row it lands (VS Code's way). Windows Explorer's way (only the arrow
  flips; the row's own tap picks) needs a press surface of the arrow's
  own, which a row's body can write today as a `Button` with its own
  `on:activate=` and `set_opened` in the handler, but then the row's
  tap still flips.
  USER SEES: one tap on a folder's name opens it and selects it.
  Check: `rows_under_a_closed_row_take_no_room_and_a_tap_opens_one`.
  DESIGN, confidence medium.

- P4 · <span style='color:red'>TODO</span> · **TR15: A row closed from code while the keyboard's cursor is under it.**
  `Runtime::set_opened(.., false)` and `set_opened_keys` fold rows away
  with no look at the keyboard's cursor (`Input` keeps it, the runtime
  cannot reach it). A tap and the Left key never leave it there: a tap
  takes the cursor, and Left closes the row the cursor is on.
  USER SEES: after code closes the folder the cursor is in, no row
  shows the cursor until an arrow key or Tab moves it.
  Check: none yet. SUSPECT (read, not run), confidence medium.

- P3 · <span style='color:lightgreen'>DONE</span> · **TR16: A widget with `code` in a Tree's row.**
  The build refuses it (`emit::code_rows`): its signals would carry the
  row's number, where every other handler of a Tree's row carries the
  row's key.
  USER SEES: a build error that says so, with the two ways out (a
  widget with no `code` line, or the widget beside the Tree).
  Check: none (read). DESIGN.
  - BUILT 2026-12-15 (the user: "add […] widgets with code"; Storvald,
    `Add Tree in a widget, widget with code in a Tree's row`): the
    handler a row's widget's signal is wired to carries the row's key
    first, then the signal's value
    (`Handler::CopiesChanged(ItemKey, i32)`). The row's struct the
    build writes keeps the key, and copies it again only when the row
    shows another item, so a signal costs one copy of the key. Checks:
    the tour's page `examples/tour/ui/tree_counts_page.gogo` (a stepper
    a row) with `a_stepper_in_a_trees_row_tells_the_page_the_rows_key`,
    which builds and runs the Rust the build wrote; and
    `a_trees_rows_with_widgets_with_code_tell_the_rows_key` (the text
    of it).

- P2 · <span style='color:lightgreen'>DONE</span> · **TR17: `TreeItem` lines written out in the file.**
  A Tree's rows come from its one `repeat` only: a tree whose rows
  are all known when the file is written (a settings tree) needs
  code that hands them.
  USER SEES: a settings tree is ten lines of Rust that say what the
  file could.
  The user 2026-12-15: add. The fork is in "The second build".
  Check: a Tree of written rows opens and closes by tap and by key
  with no code. DESIGN.
  - BUILT 2026-12-15 (Storvald, `Add TreeItem lines written out`):
    `TreeItem` lines in the Tree's own body, flat, each with its
    `level=`; the body they share from `template TreeItem`, or a body
    of their own. DECIDED by Claude for the user's review:
    1. A written row needs a name, and its name is its key
       (`ItemKey::Str("fonts")`): handlers, `opened_keys` and
       `selected_keys` are what they are for a `repeat`'s rows. So a
       `TreeItem`'s name is no handler's name, as a `Tab`'s is none.
    2. Flat with `level=`, not rows nested in the file: a `TreeItem`'s
       `{ }` is its body already, and one rule (a row belongs to the
       nearest row before it of a smaller level) serves written rows
       and a `repeat`'s.
    3. Written rows and a `repeat` go together, each row where the
       file writes it; an item with a written row's name for its key
       is refused (G9103); `empty { }` shows while the `repeat` has no
       item.
    4. A Tree with no `repeat` takes no `empty { }` (G9016): it has no
       items to have none of.
    5. The rows are folded when the runtime is made, so the first
       frame shows the first level only.
    Checks, in `crates/gogo-ui/tests/tree.rs`:
    `a_tree_of_written_rows_opens_and_closes_with_no_code`,
    `written_rows_lie_among_a_repeats_rows`,
    `the_build_takes_written_rows_and_their_names_are_keys`; red with
    the first fold, and with the name-is-no-handler rule, turned off.
    FOUND while building (for TR1): `Runtime::item_key` walks every
    row of every `repeat` to find one row's key, so each pass that
    asks every row for its key (`apply_selected`, a range) costs rows
    times rows. Not changed here.

- P2 · <span style='color:lightgreen'>DONE</span> · **TR18: A `Tree` in a widget's body.**
  The build refuses it (G9021).
  USER SEES: a build error; a file tree cannot be one widget used on
  two pages.
  The user 2026-12-15: add.
  Check: two instances of a widget with a Tree keep their own open
  rows. DESIGN.
  - BUILT 2026-12-15 (Storvald, `Add Tree in a widget, widget with
    code in a Tree's row`): the refusal is gone. Each instance is a
    Tree of its own (the open rows were kept by the Tree's node
    already). With no `code` line, the rows' events leave as the
    widget's signals and the page's handler gets the key first
    (`on:open=emit(folder_opened)` with `signal folder_opened(bool)`
    is `Handler::FolderOpened(ItemKey, bool)`). With a `code` line the
    Tree's `on:` lines name the code's handlers, which carry the key
    (`FilesHandler::RowPressed(ItemKey)`, made by the widget's
    `handler_of` through `from_key_event`). Checks:
    `a_tree_in_a_widget_keeps_its_own_open_rows_and_tells_the_page_the_key`
    (run), `a_tree_in_a_widget_with_code_hands_the_code_the_rows_key`
    (the text the build writes). The Rust of the `code` case was built
    and run once, in a page put into the tour for the check and taken
    out again: no test that stays builds it.
    A `Tree` in a repeat's row is still refused (G9021).

## The build (2026-12-15)

The user 2026-12-15, late, away for the night (todo-tabcontrol.md has
the whole message): "once you finish the tab, do the tree as well. keep
in mind ergonomics, ideal long term solution, performance, easy to
read/write/understand/maintail. any design choices lmk at the end with
explanation." So the Tree is built with its forks decided by Claude,
each written here for the user's review.

PLAN and DECIDED by Claude 2026-12-15, for the user's review (being
built):

Design B of the file, as one family with List/ListItem and Tabs/Tab.

```gogo
Tree files width=fill, height=fill, indent=16, on:activate=FilePressed, on:expand=FolderExpanded {
    template TreeItem $name="" {
        Row spacing=6 {
            Label arrow text=">"
            Label name text=$name
        }
        when expanded arrow.text="v"
    }
    empty { Label text="Empty folder" }
    repeat rows by $item.path {
        TreeItem depth=$item.depth, expands=$item.is_folder, name=$item.name
    }
}
```

1. Kinds `Tree`, `TreeItem` (NEW). A Tree is a List in all a List does: `select=`, its own scroll, `empty { }` (required), statics, ONE `repeat … by` whose row is one `TreeItem`, `template TreeItem`. No `layout` block: a tree's rows lie top to bottom.
2. Words (NEW): on the row `depth=` (a whole number from 0, the row's level) and `expands=` (true: the row can open); on the Tree `indent=` (epx a level, 16 when not written). The Tree moves a row's content in by depth x indent; the row's own box keeps the Tree's width, so a picked row is lit edge to edge.
3. One word family, "expand" (the tracker said `on:open=`, `open_keys`): `expands=`, state `expanded` (NEW built-in state word), `on:expand=`, `Runtime::expanded_keys`, `set_expanded`.
4. The arrow is the body's own: any node, answering `when expanded` written beside it at the row's level (`when expanded arrow.text="v"`), as a tab's title answers `when selected`. gogo draws none.
5. A tap on a row that `expands` flips it (and picks it, as a tap picks any row), as in VS Code; Enter and Space do the same. Events on the row, in order: the Tree's `change` when the selection changed, `expand` with the new side, `activate`. Nothing opens for a row with `expands=false`.
6. Rows are ONE flat list in the order they show when all is open. A row's parent is the nearest row before it with a smaller depth. Rows under a row that is not expanded are gone: no room, no draw, no press. Kept with a second state of the row no file can write (a state bit, so a flip allocates nothing and a `when` is O(1)).
7. The expanded set is the Tree's, by key, as a List's selection: it follows keys through `set_items` in another order and over a hot reload; code reads and writes it (`expanded_keys`, `set_expanded`), with no event for a write.
8. A folder not read yet (TR7): a row with `expands=true` and no deeper row after it. Opening it raises `on:expand=` with true; the code hands the rows again with the folder's rows after it.
9. Handlers carry the row's KEY: `on:expand=FolderExpanded` is `Handler::FolderExpanded(gogo_ui::ItemKey, bool)`, `on:activate=FilePressed` is `Handler::FilePressed(gogo_ui::ItemKey)`, and every `on:` line inside a `TreeItem` carries the key first. (A List's handlers still carry the row's number, the trap the file names: TB5 stays open for the List.)
10. Keys: Up and Down move the cursor among the rows that show (a List's rule); Right opens a closed row, and on an open one goes to its first child; Left closes an open row, and on a closed one or a leaf goes to its parent. Home, End, the page keys and typed letters: NOT in this step (TR8 stays PENDING for them).
11. Not in this step: TR1 (only the rows in view are made), TR5 (Shift and Ctrl ranges), written `TreeItem` lines outside the `repeat`, a Tree in a widget's body or a repeat's row, a second template a row kind (TR6: one template whose parts follow the row's fields works today).
12. State bits: `expanded` and the hidden "under a closed row" state take the last two of a node's eight state bits.

BUILD NOTES (Claude, 2026-12-15, while building; each is a change to
the plan above or a fork it left open, for the user's review):

- The row's word is `level=`, not `depth=`. `depth=` is a Surface's
  word already (a depth buffer, true or false), and one word means one
  thing. `indent=` stays: a text theme's `list indent=` is the same
  idea (how far a nested level moves in).
- `indent=` is read by the layout from the Tree's own line, so a `when`
  or code may change it and the rows follow in the same frame.
- The three events of a tap (`change`, `expand`, `activate`) are raised
  on the ROW, and a row with no `on:` line of its own answers with its
  Tree's, as a List's row does. So `on:change=`, `on:expand=` and
  `on:activate=` are written once, on the Tree's line, and each handler
  carries the key of the row. (A List's `change` is raised on the List
  and carries no row: left as it is.)
- A new kind of event, `EventKind::Expand(bool)`, and `on:expand=`,
  legal on a Tree and a TreeItem only.
- Errors: a Tree's rules that are a List's keep the List's codes with
  the word `Tree` in the message (G9010 one `repeat`, G9011 one root a
  row, G9013 where a `TreeItem` goes, G9016 `empty { }`, G9014, G9015).
  The Tree's own are G9021: a `layout` block, a `template` with
  `for_layout=`, a `repeat` with no `by`, `level=` that is no whole
  number from 0, `when expanded` on a node that is no TreeItem, a Tree
  in a repeat's row or a widget's body (not built yet).
- BREAK: `expanded` is a reserved word of gogo now (a node or a widget
  of that name, and a widget's `state expanded`, no longer build).
- A row under a closed row is taken away by a rule the build gives
  every `TreeItem`: `when <folded> visibility=gone`, over every other
  state. Nothing new in the resolve, the layout or the draw: a folded
  row goes the road a `gone` node goes.
- Where it is kept in the code: `Kind::Tree`, `Kind::TreeItem`,
  `Kind::selects_rows()` (a List or a Tree), `PropKey::Level`,
  `PropKey::Expands`, `State::Expanded`, `State::Folded`,
  `prop::LEVEL`, `prop::EXPANDS`, `prop::INDENT`.
- THE WORD FAMILY IS "open", NOT "expand" (found while building; it
  replaces point 3 above and every `expand…` word in this section):
  `opens=true` on the row, `when opened`, `on:open=` (carries the new
  side), `EventKind::Open(bool)`, `State::Opened`, `PropKey::Opens`,
  `Runtime::opened_keys`, `is_opened`, `set_opened`, `set_opened_keys`.
  Why: `expanded` is the name the docs' examples and FanRust's toolbar
  give an ARRANGEMENT (`arrangement expanded`, `when expanded { … }`),
  and a state word cannot also name an arrangement, so reserving it
  broke a docs test and would break FanRust's toolbar. `open` is as
  common an arrangement name, so the state is the participle, as every
  built-in state is (held, hovered, focused, selected, disabled,
  opened).
  - BREAKS of the "open" family: `opened` is a reserved word (no
    widget, arrangement or widget `state` of that name); `open` is an
    event word, so a widget's or a page's `signal open` no longer
    builds (G0077 says to name what happened: `opened`). A signal
    named `opened` stays legal.
  - A slip is named: in a page with `arrangement open` (or
    `expanded`), `when open` written in a Tree's row builds and
    follows the arrangement; the build warns (G9021) that a row's own
    state is `when opened`.
  - FOUND, same rule, from step 3 of the tabs (TB15): `close` became an
    event word there, so a widget's or a page's `signal close` no
    longer builds (G0077). Not listed among TB15's breaks then; listed
    for the user at the end.
- `leaf=`, NOT `opens=` (found while writing the tour's page; it
  replaces `opens=` everywhere above): a row that does not open is
  written `leaf=true` (`TreeItem level=$item.level,
  leaf=$item.is_file`), and `leaf` is a STATE too, as `selected=` is a
  word and a state: `when leaf arrow.visibility=space_only`. A row with
  no `leaf=` opens.
  Why: a file's row must hide the arrow a folder's shows, and the only
  road from a row's own fact to a look is a state. The first try had
  the item hand the arrow's text (`mark=$item.mark`), and `when opened`
  could not turn it: a value an item or code writes is over every
  `when` (the engine's law, for every control). So the arrow is the
  file's own text, `when opened` turns it and `when leaf` hides it.
  - It needed a ninth state bit: a node's state bits are a `u16` now
    (`Runtime::states`, `Node::initial_states`, `set_state`, `has`,
    the constants `HELD` … `LEAF`). BREAK for code that writes the
    type `u8` for them; the constants' names are as they were.
  - `State::Leaf`, `PropKey::Leaf`, `LEAF`, `prop::LEAF`; `leaf` is a
    reserved word like `opened` (no widget, arrangement or widget
    `state` of that name); `leaf=` in a `when` is refused (G0054), as
    `selected=` is; `when leaf` on a node that is no TreeItem is G9021.
- Engine handlers that carry the key: built. `HandlerName::TAKES_KEY`,
  `from_key_event(name, kind, key)`; TurboDot `NameUse::TakesKey`;
  `PageUi::opened_keys`, `is_opened`, `set_opened`, `set_opened_keys`.
  A TreeItem's own name is a handler only when its Tree writes no
  `on:activate=`. NOT built: a widget with `code` in a Tree's row (the
  build refuses it with a message; its signals would carry the row's
  number).
- The tour has a tree page (`examples/tour/ui/tree_page.gogo`, module
  `tree` of its `src/lib.rs`), with three tests (tap, a folder read
  when first opened, the keyboard).
- STATE 2026-12-15, before the round: all of the plan is built and
  green on this PC. gogo-ui's suite 1660 passed (15 of them
  `tests/tree.rs`), the tour 49 passed (3 on its tree page), docs
  tests green (REFERENCE "Tree", COOKBOOK "How do I show a tree?",
  `## G9021`, the kind-words block, the VS Code grammar). Red checks
  run: with the fold rule and the indent off 7 tree tests fail; with
  TurboDot's key route off the tour's 3 fail. Owed: the round (all
  tests, clippy, perf counts, FanRust's tests), the push, FanRust's
  pins, then the status flips below.
- A name inside a Tree's row is no handler, as in any repeat's row (its
  name holds the repeat's): a row's press is heard by `on:activate=`.
- ROUND `tree` 2026-12-15: Storvald's workspace 62 programs, 2397 passed and 1 failed (the known Home test, `the_menus_buttons_come_in_one_after_the_other`, red since the user's `b4ef309`); the packages run 1901 passed and the same 1 failed; 18 tests are new and none is gone against round `tb17`; clippy exit 0, nothing in a touched file; `perf/expected_counts.txt` unchanged. FanRust 80 programs, 3007 passed, 0 failed (no FanRust code changed; the u16 state bits break none of it).
- Tests so far: `crates/gogo-ui/tests/tree.rs`, 13 green (fold, tap,
  indent, keys by key through `set_items`, a folder not read yet,
  arrows, code, empty, hot reload, the build's refusals).
- Progress: page.rs and compile.rs done (scratch patches
  `scratchpad/tree/t1_page.py`, `t2_compile.py`). Next: layout (indent),
  runtime (open set by key, the fold pass), input (tap, Left/Right),
  emit + TurboDot (handlers that carry the key), tests, tour, docs.

- P1 · <span style='color:lightgreen'>DONE</span> · **TR19: Storvald's tree lit a row from its indent on, and pressed it in two colors.**
  The user 2026-12-15, with two pictures: "I'd like full row select,
  similar to VS code"; "press looks weird"; "hover - also full row";
  "hover/press on left side of tree has some margin that doesn't accept
  input".
  Cause: `when hovered background=` and `when selected background=` were
  written in the `template`, where a bare word goes to the template's
  body (a `Row`), and that starts after the indent. The press had no
  look of its own, so the `TreeItem`'s default one (grey, on the whole
  row) showed beside the body's color. The margin was the side's
  `padding=10` around the tree.
  SHIPPED (2026-12-15): the three looks are on the `TreeItem` line of
  the `repeat`, a press has the picked row's color, and the tree runs
  from edge to edge. REFERENCE and COOKBOOK said a `when` in the
  template lights the whole row: corrected, the tour's page too. Checks
  (`crates/storvald/tests/project.rs`):
  `a_row_takes_a_press_at_the_windows_left_edge`, and
  `a_row_is_lit_from_edge_to_edge` (reads the pixels, needs a GPU), red
  without the press's look.

- P2 · <span style='color:lightgreen'>DONE</span> · **TR20: A bare word in a `template`'s `when` is written on the body, not on the row.**
  `template TreeItem { Row { … }  when selected background=$pick }`
  reads as the row's background. It is the `Row`'s (REFERENCE, "template
  writes a row's body once"). In a List the two boxes are mostly one
  size, so it is seen in a Tree.
  USER SEES: TR19, in the next tree somebody writes.
  PROPOSED by Claude, not agreed: a bare word there goes to the row; a
  node inside is named (`title.bold=true`), as now. Breaks: a List's or
  a Tabs' template whose body has a `background=` of its own and a
  `when` that changes it (the row's color would be behind the body's);
  the body gets a name and the `when` says it. Storvald's tab strip and
  the tour's use such a `when`, with no background on the body.
  Check: a Tree's template with `when selected background=`: the color
  is on the `TreeItem`. DESIGN, confidence medium.
  - DECIDED by the user 2026-12-15: yes ("The third build").
  - BUILT 2026-12-15: as proposed, for a List, a Tree and a Tabs. The
    template's own node is named like any other (`when selected
    card.opacity=0.5` beside `Row card`). Found with it and fixed: a
    `when selected` on the row's line took the template's whole `when
    selected` away (its `title.bold` too); now it wins only where both
    write one property. Refused (G9019): a bare word in a template of a
    List with a template a layout, as the row is one box for every
    layout. Warned: a row's `background=` under a template's node with
    a `background=` of its own. Checks:
    `a_templates_bare_word_is_the_rows`, `the_build_refuses_a_wrong_template`,
    and Storvald's `a_row_is_lit_from_edge_to_edge`, its looks now in
    the template.

## The second build (2026-12-15, the user back)

The user 2026-12-15, after the report of the first build: "I like the
changes so far. […] do the storvald's own file tree, md files appear
as--is for now. let's design the virtualization support to avoid layout
of thousands of rows, add home/end/page keys, shift ranges, treeitem
lines, widgets with code and tree inside widget."

Read by Claude as: BUILD Storvald's own tree (TR12, master plan MP10;
TR13 answered for now: a `.md` file is a row like any file); DESIGN the
rows in view with the user before any of it is built (TR1, below);
BUILD the keys (TR8), the ranges (TR5), written `TreeItem` lines
(TR17), a widget with `code` in a row (TR16) and a Tree in a widget's
body (TR18), each fork DECIDED by Claude and listed for the user.

### Rows in view only (TR1): the design, PROPOSED by Claude, not agreed

Nothing of this is built. Six points, each the user's to change.

1. **The switch is a written line: `row_height=` on the List or the
   Tree.** `Tree files row_height=24 { … }`: every row is 24 epx tall,
   so which rows are in view is one division, and the scroll bar is
   exact from the first frame. A List or a Tree with no `row_height=`
   works as today: every row made, any heights. (`row_height=` is a
   Grid's word already, with the same meaning.) First for rows that lie
   top to bottom (a List with no `layout` block or `layout Column`, and
   every Tree); `layout Tiles` next (its cells are one size already);
   not for `layout Row` and `layout Flow` (rows of their own sizes).
   Not proposed: guessed heights, the way a Document guesses its
   blocks'. It serves rows of mixed heights (a chat), but the scroll
   bar moves as rows are measured, and it is the bigger build. It can
   come later under the same rules with no change to a file that
   writes `row_height=`.
2. **The code hands every item, as today: `set_items(&[Item])`.** The
   List keeps the items and makes a row only for the ones in view (and
   a few past each edge). No new API, and a page's code does not
   change. Cost that stays: making the items in the page's code (about
   three allocations a row: 10,000 rows, about a millisecond) and the
   List's check of the keys (a sort). The other way, code that answers
   "give me row i" when the List asks, is the way for a hundred
   thousand rows and more (a log viewer); it needs the List to call
   into the page's data, which a page owns. PROPOSED: build the first,
   measure 10,000 and 100,000 rows, and add the second only if the
   numbers ask for it, as a second call beside `set_items`.
3. **The rule a writer must know: a row out of view is not kept.**
   What a row shows comes from its item. Kept without a row, by key, as
   today: which rows are selected, which are open. Kept as a row while
   out of view: the row with the keyboard's cursor and a row under a
   press. NOT kept: what a control inside the row holds by itself (a
   `Check` the user flipped, an `Input`'s text) unless the page's code
   writes it into its items when it hears the change. So the build
   warns when a row of a `row_height=` List holds such a control whose
   value no item field feeds.
4. **A Tree's rows under a closed row are not made at all.** Today
   they are rows with `visibility=gone`. With `row_height=` the Tree
   reads each item's `level=` and `leaf=` from the items, and the rows
   that show are a list of numbers. Opening a folder of 5,000 files
   makes about 30 rows.
5. **A row is asked for by key, not by node.** Code that has a row's
   node today (`rt.items(..)`, `scroll_into_view(row)`) gets
   `row_of(key) -> Option<NodeId>` (none when the row is out of view)
   and `scroll_to(list, key)`. The keys of the keyboard move by the
   order of the items, not by the nearest box, so Down at the last row
   in view goes on to the next item.
6. **A List's handlers carry the row's key, as a Tree's do**
   (todo-tabcontrol.md, TB5). Today they carry the row's place in the
   pool, a number with no meaning once rows are reused while the List
   scrolls. BREAK: every `Handler::X(row)` of a List's row becomes
   `Handler::X(key)`, for every List, in one step with this build.

What a check must show (TR1's own): a Tree of 10,000 rows in a box
600 epx tall: its first frame places and measures the rows in view
and no more; a scroll step allocates nothing; a row scrolled out and
back shows its selection and its open side.

The user 2026-12-15, on the six points: "row_height - sounds good. But
I'd like to have rows of different height. Maybe we declare them with
their types e.g. markdown row is X high, folder row is Y and other rows
are Z. then better flexibility". And on point 6: "explain with example".

- DECIDED (the user): point 1's switch is a written `row_height=`, and
  rows may have different heights, declared by the row's type.
- PROPOSED by Claude for it, not agreed, nothing built. It is TR6's
  "second template a row kind" and the heights in one:

  ```gogo
  Tree files row_height=24 {
      template TreeItem for_type=folder, $title="" { … }
      template TreeItem for_type=markdown, row_height=44, $title="", $done="" { … }
      template TreeItem $title="" { … }
      empty { }
      repeat rows by $item.path {
          TreeItem type=$item.type, level=$item.level, title=$item.title
      }
  }
  ```

  1. `for_type=` on a `template` line (NEW), beside `for_layout=`; a
     row says its type with `type=` (NEW). A template with no
     `for_type=` is for every other type.
  2. `row_height=` on the Tree (or the List) is every row's height; on
     a `template` line it is that type's. With a height for every
     type the Tree makes only the rows in view. Some types with one
     and some without: a build error.
  3. An item whose type no template is for, when there is no template
     for the others: `set_items` refuses the items and names the types.
  4. A height is the type's, so no `when` changes it: a row that gets
     taller gets another type.
  5. Cost: one running sum of the heights, made again when the items
     or the open rows change; the first row in view is one binary
     search in it. The scroll bar stays exact. (Not measured.)
  6. Rows are reused within their type.
  Weighed and not proposed: a height an item hands
  (`row_height=$item.height`). As exact and as fast, but a size of the
  look is then in the page's code.
- Point 6, CORRECTED: "FanRust's too" was too wide. FanRust's
  `Handler::X(row)` handlers come from plain `repeat`s (the effect
  page's, the stickers', the saved colors'), which keep their number;
  its two pages with a List are test pages. Known to change: Storvald's
  `Handler::OpenRecent(_)` (`crates/storvald/src/home_page.rs`), which
  throws the number away and asks `row_key(event.node)`. Waits for the
  user.

### The third build (2026-12-15): rows in view, row types, keys in a List's handlers

The user 2026-12-15, on the three questions (the row types with
`for_type=`, `type=` and a `row_height=` a template; a List's handlers
carry the key; a bare word in a template's `when` is the row's, TR20):
"yes to all three, build rows in view". So all of the section above is
DECIDED, and is being built in this order: TR20, the List's handlers
(todo-tabcontrol.md, TB5), the row types (TR6), the rows in view (TR1).

PLAN of the rows in view, by Claude (2026-12-15, being built):

- **Which Lists**: one whose every row type has a height (`row_height=`
  on the List or the Tree, or on each `template`), whose rows lie top to
  bottom, and whose `repeat` has `by`. `row_height=` on a List with
  `layout Row`, `Flow` or `Tiles`, or with no `by`, is a build error.
- **The bodies of a row's types**: a row holds each type's body and shows
  one, as it does with a template a layout, so any row can show any item
  and a scroll step never makes a row. (The proposal said "rows are
  reused within their type": this replaces it. The price: a List with
  types and NO heights holds every body for every row.) A row whose file
  writes the type as a word (`type=folder`) holds that one body.
- **Items**: the runtime keeps the items, each with its type, its picked
  and open sides, and a running sum of the heights of the items that
  show. Rows in view: a binary search in the sum.
- **Rows**: as many as fit in the view and a few more. A scroll gives a
  row that left the view another item, in place: the page's tree of
  nodes stays as it is, the layout places that one row.
- **When**: before the frame's resolve, by the view's size of the last
  frame; after the layout once more when that size was new (first
  frame, resize), in the same frame. So no row is ever a frame late.
- **A row is kept while out of view** when the keyboard's cursor or a
  press is in it.
- **A row given another item starts fresh**: no hover, press, text half
  typed, or running transition of the item it showed before.
- **The keys walk the items**, not the boxes: Down, Up, Tab, Home, End,
  the page keys, Left and Right in a Tree, ranges, Ctrl+A.
- **For code**: `row_for_key(list, key)` (none out of view) and
  `scroll_to_key(list, key)`.

BUILT 2026-12-15 as planned. What the build decided beyond the plan
(Claude's, for the user's review):

- **The rows do not widen their List**: a row out of view has no width
  that is known. Such a List has a `width=`.
- **A control whose value no field of the item gives** (a `Check` with no
  `selected=$item.…`) is a build WARNING in such a row: what a person
  sets there is lost out of view.
- **A widget with `code`** in such a row is a build ERROR (TR21).
- **`type=` takes a text field or a word.** An item is asked only for the
  fields its own body reads.
- **Hot reload**: heights and templates may change while the program
  runs; a List that gains or loses `row_height=` needs a rebuild, and the
  reload says so.

FOUND while the two Lists were compared, in every List, and fixed:

- A List scrolled to its end that lost rows stayed scrolled past its new
  end, blank, until a person touched it. It now ends at its last row in
  the same frame.
- A List with `layout Column`, `Flow` or `Tiles` and no height of its own
  was as tall as all its rows, so it never scrolled. Rows never size a
  List, as REFERENCE says.
- Up at the first row could move the cursor to a row with no item (left
  over from a longer list), and the cursor was seen nowhere.
- An item added after the one with the cursor, or under a finger, was
  taken out could take over that cursor or press.
- The wheel scrolled a List under a still mouse, and the hovered look rode
  away with its row. The row under the mouse is the hovered one now, one
  frame after the scroll.

- P3 · <span style='color:orange'>LATER</span> · **TR21: A widget with `code` in a row of a List with `row_height=`.**
  The code keeps values for one item, and its row is used again for
  another. It needs a word to the code, "your row shows another item",
  with a place to keep and take back its values by key.
  USER SEES: build error G9022, which names the two ways out.
  Check: a stepper in such a row keeps its count by item through a
  scroll away and back. DESIGN, confidence high.

- P4 · <span style='color:orange'>LATER</span> · **TR22: The row with the keyboard's cursor is taken out of the items.**
  The cursor is then on no row. An editor moves it to the row that took
  its place.
  USER SEES: after Delete on a file, Down does nothing until Tab puts
  the cursor on the first row.
  Check: an item with the cursor taken out; the cursor is on the next
  one. DESIGN, confidence medium.

### The `.md` rows (2026-12-15): how much of a tracker is done

The user: "each markdown will show %complete and other info, updated
realtime as the file changes. Would that need widgets with code? Or
another way better?" Answered: no code in the row. The numbers are facts
about the file, so the page's own Rust counts them and hands them as the
item's fields; a template `for_type=markdown` shows them; a watcher says
when a file changed. The user agreed ("Go"), and DECIDED:

- "Track everything- later, cut, decided, moved, done, todo, pending.
  Counting towards completed: cut, decided, moved, done." So the percent
  is (CUT + DECIDED + MOVED + DONE) of all seven, LATER, TODO and PENDING
  being the rest.
- The file watcher is TurboDot's, "the reusable engine".

- P1 · <span style='color:lightgreen'>DONE</span> · **TR23: A widget's `value=$item.…` shows nothing.**
  `ProgressBar value=$item.percent` in a row builds, and its
  `automatic=length by $value` part stays 0 long: the compiler puts the
  item's field in the widget's scope, where no bind site is made for the
  widget's own `value`, so the runtime's `PropKey::Value` is never
  written. The same for `min=` and `max=`.
  USER SEES: an empty bar, with no error.
  Check: a bar in a row is as long as its item says, in the first frame,
  after the item changes, and in a row used again for another item,
  where it does not slide from the other item's length. FOUND by a
  probe, confidence high.
  - BUILT 2026-12-15: `value=`, `min=` and `max=` of a widget take the
    item's field, numbers only (text there is refused, G9101). What
    reads `$value` follows in the same frame. Check:
    `a_widgets_value_comes_from_the_item`, red with the fix out.

- P2 · <span style='color:lightgreen'>DONE</span> · **TR24: One item of a `repeat` is handed anew with all the others.**
  `set_items` takes the whole list. PROPOSED, agreed by the user ("add
  one item set"): `set_item(repeat, item)`, the item that has the same
  key is replaced, in its place. The key is in the item already (the
  field `by` names), so it is not asked twice.
  Check: one item set among 10,000 writes its own row and no other.
  DESIGN, confidence high.
  - BUILT 2026-12-15 as proposed: `Runtime::set_item`, `host.ui.set_item`.
    `Ok(false)` when no item has the key. Checks:
    `one_item_is_handed_anew` (2,000 items; the same item again places
    no node), `one_item_of_a_tree_changes_its_place_in_it`.

- P1 · <span style='color:lightgreen'>DONE</span> · **TR25: A `.md` file's row says how much of it is done.**
  In Storvald: the count, the row with its bar, and the page that hears
  the watcher (`docs/todo-storvald-masterplan.md` MP10; TR9 is the
  watcher's entry for files that come and go).
  Check: a file changed on the disk changes its row's bar with nothing
  pressed. DESIGN, confidence high.
  - BUILT 2026-12-15 (`crates/storvald/src/tracker.rs`,
    `ui/progress_bar.gogo`, `ui/project_page.gogo`). Claude's choices,
    for the user's review: the row is 48 high with the name, the
    percent, "15 of 26" and what is left (TODO, PENDING, LATER), and
    the bar; a press shows every status's count at the right; a file
    with no status stays a plain row; `- [ ]` is a TODO and `- [x]` a
    DONE; an item written in a table and again below counts once, as
    the table says; the percent rounds down, so 100% is all of them;
    a big folder is counted over several frames, 4 ms in each.
    Checks: `a_tracker_shows_how_much_is_done_as_it_is_saved`,
    `many_trackers_are_counted_over_frames`, five in `tracker.rs`.

### The forks of what is built now, DECIDED by Claude for the user's review

- **Keys (TR8)**: Home and End go to the first and the last row that
  shows; Page Down goes to the last row in view, and from there one
  view's height on; Page Up the same upward. For a List, a Tree and a
  Tabs (Home and End only), when the keyboard's cursor is on a row.
  New keys `Key::PageUp` and `Key::PageDown`. Typed letters: not built.
- **Ranges (TR5)**, as TR5 proposed, for `select=many` on a List and a
  Tree: with a MOUSE a plain click picks that row alone (a visible
  DIFFERENCE: today it flips the row), Ctrl+click flips one row,
  Shift+click picks from the row picked last to this one, Ctrl+Shift
  adds that range; a FINGER's tap flips, as today. On the keyboard
  Shift with Up, Down, Home, End and the page keys picks from the row
  picked last to the cursor; Ctrl+A picks every row that shows. A
  click with Ctrl or Shift picks only: it opens no folder and raises
  no `activate`. `select=one` takes no notice of either key.
- **Written rows (TR17)**: `TreeItem` lines in the Tree's body, flat,
  each with its `level=`, as a `repeat`'s rows are; the body they share
  comes from `template TreeItem`. A written row's key is its NAME
  (`TreeItem fonts level=1, leaf=true` is `ItemKey::Str("fonts")`), so
  handlers, `opened_keys` and `selected_keys` are what they are for a
  `repeat`'s rows.
- **A widget with `code` in a row (TR16)**: its signals' handlers
  carry the row's key first, as every handler of a Tree's row.
- **A Tree in a widget's body (TR18)**: allowed; which rows are open
  is kept for each instance of the widget.

## Checks that go red without the Tree (design B)

- A tap on a closed folder's arrow shows its rows and raises `on:open=`
  once with `true`; a second tap hides them and raises it with `false`.
- Rows under a closed row take no room, no draw and no press.
- A row at `depth=2` starts two `indent=` further in than one at 0.
- Left, Right, Up and Down as TR8 says.
- The open set and the selection follow keys through `set_items` in
  another order, and through a hot reload.
- A `TreeItem` outside a `Tree`, a `ListItem` inside one, and a
  `depth=` that is no whole number are build errors with their own
  codes and a `## Gxxxx` entry each.
- 10,000 rows: TR1's check, on a Tree.

## Open questions for the user

For the Tree as built (2026-12-15), each DECIDED by Claude and the
user's to change:

- The words: `level=`, `leaf=`, `indent=`, `when opened`, `when leaf`,
  `on:open=` ("The build", the notes on the word family and on `leaf`).
- A row opens unless it says `leaf=true`. The other way round (a row
  opens only when it says so) reads `opens=$item.is_folder`, but then
  the state a `when` answers has another name than the word.
- A tap anywhere on a folder's row opens it (TR14).
- A Tree's handlers carry the row's key, and a List's do as well since
  the third build (todo-tabcontrol.md, TB5).
- The words of the third build: `row_height=`, `for_type=`, `type=`, and
  `row_for_key` and `scroll_to_key` for code.

The older questions:

1. Point 6's sentence: what shows under each `.md` file (TR13)?
2. Is design B the one, built after a plain `List` for the flat list
   (TR12)?
3. May the first Tree have rows of one height (TR1)? It is the simple
   and fast way, and what VS Code's tree does. (Answered: a height a
   type of row.)
4. Does the first Tree need many rows selected at once (TR5), or one?
5. Should Storvald remember each project's open folders between runs
   (TR3)?
6. File pictures beside the names: wanted in the first version, and
   from where (TR6)?
