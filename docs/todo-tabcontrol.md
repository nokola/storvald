# Tab control for gogo — what exists, three designs, a first step (2026-12-14)

**Why this file exists.** Storvald is to show each open project as a tab
on top of its window, with a "Home" tab leftmost (the user, 2026-12-14:
"We'll need a tab control in gogo. Design it with pros/cons with goals of
ergonomics, ease of use, rust-y, performant"). gogo has no tab control.
This file says what gogo has today that tabs can be built from, weighs
three designs against gogo's goals (CLAUDE.md: easy to read and write,
every construct announced by a keyword, one keyword per concept, hidden
meaning made visible; no lost speed), and names a first step.

**How it was produced.** Read on 2026-12-14 by Claude, from Storvald at
`00e81d8` plus the unpushed SV159 change: `docs/REFERENCE.md` (choice,
Repeat, List, ChildPage, Scroll), `docs/COOKBOOK.md` (child pages),
`crates/turbodot/src/page.rs`, `program.rs` and `hooks.rs`,
`crates/gogo-ui/src/input.rs` and `runtime.rs`. NOT run: no example in
this file was compiled, no page was built, nothing was timed. A line
marked "not checked" was read from the docs or the code and not tried.

**Every point is PROPOSED by Claude, not agreed.** The user decides.

Sources: [REFERENCE.md](REFERENCE.md), [COOKBOOK.md](COOKBOOK.md),
[todo-richtext.md](todo-richtext.md) (RT19, RT26: a word that turns
bold keeps its room), FanRust's `docs/todo-storvald.md` (SV159: a
control's name is called once a tap).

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
| TB1: Which design a tab strip is built by | P1 | <span style='color:deepskyblue'>DECIDED</span> 2026-12-15 (the user): Design E, a `Tabs` kind with written `Tab` rows and `template` bodies ("Design E as agreed", below); not built. Was: TODO PROPOSED: the recipe now, a shipped widget when a second program copies it, no `Tabs` kind | DESIGN | Storvald has no tabs; each program that wants tabs invents its own |
| TB2: The first step: Storvald's strip from a `List`, its content a child page | P1 | <span style='color:gray'>CUT</span> 2026-12-15: Storvald's strip is a `Tabs` (TB17); was TODO to write anew for Design E, was PROPOSED | DESIGN | an open project has no tab to come back to |
| TB3: How a tab's content is kept while another tab shows | P1 | <span style='color:lightgreen'>DONE</span> 2026-12-15, Storvald `72a6439` (TB16); DECIDED 2026-12-15 (the user): a hidden tab's page is kept asleep, its work in the program's state; built as TB16 | DESIGN | a tab that comes back has lost its scroll place, or every hidden tab costs memory |
| TB4: A hidden child page's `frame` runs every frame | P2 | <span style='color:lightgreen'>DONE</span> 2026-12-15, Storvald `72a6439` (TB16); was TODO PROPOSED | GAP | ten hidden tabs kept alive are ten pages laid out a frame; a hidden Home page's starfield keeps the program drawing |
| TB5: A List's change handler carries no pick | P2 | <span style='color:lightgreen'>DONE</span> 2026-12-15: the row's key | GAP | the handler of a picked tab asks the List which row it was, with a call that allocates |
| TB6: The mouse wheel does not pan a strip | P2 | <span style='color:lightgreen'>DONE</span> 2026-12-15, Storvald `8a08209`; was TODO PROPOSED | GAP | with more tabs than fit, a mouse reaches the last ones only by dragging the strip |
| TB7: Tabs that do not fit: scroll, shrink, or a menu | P2 | <span style='color:red'>TODO</span> the user's call | DESIGN | the strip's last tabs are off screen with no sign they exist |
| TB8: Ctrl+Tab and Ctrl+W reach no page while a field has the keyboard | P2 | <span style='color:lightgreen'>DONE</span> 2026-12-15, Storvald `8a08209` and `72a6439`; was TODO PROPOSED | GAP | the tab keys work until the user clicks into a text, then stop |
| TB9: A middle click on a tab closes it | P3 | <span style='color:lightgreen'>DONE</span> 2026-12-15, Storvald `8a08209`; was TODO not checked | UNCHECKED | the mouse habit of every browser does nothing |
| TB10: Drag a tab to reorder | P3 | <span style='color:lightgreen'>DONE</span> 2026-12-15 | DESIGN | tabs stay in the order they were opened |
| TB11: A picked tab's bold title keeps its room | P3 | <span style='color:red'>TODO</span> not checked | UNCHECKED | the tabs after the picked one move a pixel or two at each pick |
| TB12: A recipe for tabs known when the file is written | DOC | <span style='color:lightgreen'>DONE</span> 2026-12-15, Storvald `8a08209`; was TODO PROPOSED | DOC | a settings page with three sections has no recipe to copy |
| TB13: A List's `layout` is written by a `when` and by code | P1 | <span style='color:lightgreen'>DONE</span> 2026-12-15, Storvald `adea2e6`; was TODO agreed 2026-12-15, build step 1 | BUILD | a list cannot turn from a strip into a column when the window narrows |
| TB14: `template ListItem` with `for_layout=` in a `List` | P1 | <span style='color:lightgreen'>DONE</span> 2026-12-15, Storvald `ce385a4`; was TODO agreed 2026-12-15, build step 2 | BUILD | every row of a list writes its whole body, and a second direction has no second look |
| TB15: The `Tabs` and `Tab` kinds | P1 | <span style='color:lightgreen'>DONE</span> 2026-12-15, Storvald `8a08209`; was TODO agreed 2026-12-15, build step 3 | BUILD | gogo has no tab control |
| TB16: A `ChildPage` box keeps several pages, one shown, the others asleep | P1 | <span style='color:lightgreen'>DONE</span> 2026-12-15, Storvald `72a6439`; was TODO agreed 2026-12-15, build step 4 | BUILD | a tab that comes back has lost its scroll place and a text half typed |
| TB17: Storvald's window shows Home and each open project as a tab | P1 | <span style='color:lightgreen'>DONE</span> 2026-12-15, Storvald `ba70d1b`; was TODO agreed 2026-12-15, build step 5 (master plan MP7) | BUILD | Storvald shows one page; an open project has no tab |

## Design E as agreed (2026-12-15): read this before building

What the user decided, in the user's words, is marked DECIDED. The rest
of Design E was proposed by Claude and met with "E so far so good with
some tweaks" (the user, 2026-12-15); it is marked PROPOSED and is to be
shown again where a build would lean on it. Nothing here was compiled,
and every word of `Tabs` is new. The talk that led here is under TB1.

**DECIDED by the user.**
- A dedicated kind, not `choice` and not a shipped widget: "things like
  scroll, keyboard interaction, middle mouse button etc. feels to me
  like `tabs` keyword would suite it better … because then folks won't
  have to write in behaviors" (2026-12-14).
- The shared body's word is `template`, the row's kind is `Tab`: "I
  like `template`, `Tab`". `look` was refused: "reads like a verb to
  me. imagine user comes to gogo without any outside knowledge. they
  won't read teh source either".
- A `Tabs` must write its `layout` block, and the block's kind is a
  property a `when` and code may write, on a `Tabs` AND on a `List`:
  "yes, require the block, layout writable for Tabs and List".
- A template that differs by direction is a whole second template, not
  the first one changed: "likely a new template altogether rather than
  modifying existing one … I think it will be used quite a bit".
- A template names its layout with `for_layout=`, and the picked `Tab`
  is drawn over the others: "yes, for_layout and picked tab on top".
- Tree is designed with it, so gogo reads as one: "also think about
  Tree which will come shortly. would be good to consider it in the
  design so gogo feels cohesive".

**The shape.**

```gogo
arrangement sideTabs                    // the user's setting; without it, tabs sit on top

View shell {
    Row width=fill, height=fill {
        seat sideSeat
        Column width=fill, height=fill {
            Tabs tabs width=fill, height=36, on:change=TabPicked, on:close=TabClosed {
                template Tab for_layout=Row, $title="" {
                    Label title text=$title
                    when selected title.bold=true
                }
                template Tab for_layout=Column, $title="", $icon="" {
                    Row spacing=8 {
                        Image source=$icon, width=16, height=16
                        Label title text=$title, width=fill
                        Button close text="x", on:activate=TabClosed
                    }
                    when selected title.bold=true
                }
                layout Row spacing=2 {
                    Tab home title="Home", icon="home.png"
                    repeat projects as $p by $p.id {
                        Tab open title=$p.name, icon=$p.icon
                    }
                }
            }
            ChildPage content width=fill, height=fill
        }
    }
}

when sideTabs {
    tabs.seat = sideSeat
    tabs.layout = Column
    tabs.width = 220
    tabs.height = fill
}
```

```rust
Handler::TabPicked(Tab::Home) => …,
Handler::TabPicked(Tab::Open(key)) => …,     // the repeat's variant carries the row's key
Handler::TabClosed(tab) => …,
```

**The rules.**
1. `Tabs` is a box that scrolls itself, as a `List` does. Its rows are
   `Tab` lines the file writes: written out (named: `Tab home`), from
   one `repeat … by` a key, or both. DECIDED in kind; the mix PROPOSED.
2. `layout Row|Column|Flow { … }` is required (DECIDED); a `Tabs`
   without it is a build error whose text shows a strip's form and side
   tabs' form. A `List` keeps its Column default.
3. `layout` is a property a `when` and code write, on `Tabs` and `List`
   (DECIDED): `tabs.layout = Column`,
   `rt.set_prop(NAMES.tabs, prop::LAYOUT, …)`. The block states the
   base.
4. `template <RowKind> [for_layout=<Layout>,] $param=default, … { body }`
   inside the container (DECIDED: the word, `for_layout=`, a second
   template a direction). A row that writes no body takes the template
   whose `for_layout=` is the container's layout now; if none says that
   layout, the one template with no `for_layout=`. A row with a body of
   its own keeps it in every layout. A row's words go to the template
   in use; a template takes the ones it declares. PROPOSED in these
   details.
5. Build errors (PROPOSED): two templates of one kind for one layout,
   or two with no `for_layout=`; a `when` that writes a layout no
   template covers while a row has no body; a word on a row that no
   template of the block declares and that is no property of the row.
6. At a switch of layout the rows stay (pick, keys, focus); each row's
   body is made anew from the other template; what was only inside the
   old body is gone. Bodies of the layout not in use do not exist. A
   still frame allocates nothing; the switch allocates once. PROPOSED.
7. The picked `Tab` is drawn over the others and takes the touch where
   rows overlap (DECIDED); no word, no effect while rows do not
   overlap. The other rows keep their written order (PROPOSED). Rows
   overlap by a negative `spacing=` on the layout block (not checked
   whether a stack takes one today).
8. With no page code a `Tabs` gives (PROPOSED): pan by finger, by a
   dragged mouse and by the wheel; the picked tab brought into view;
   arrows along the strip (up and down in a Column); Ctrl+Tab and
   Ctrl+Shift+Tab, also while a field has the keyboard; a middle click
   and Ctrl+W raise `on:close=`; one tab is always picked.
9. The pick is an enum (PROPOSED): a written-out `Tab` is a plain
   variant, the repeat's a variant with the row's key.
10. The content is not in `Tabs` (PROPOSED): a `ChildPage` beside it,
    set by the handler. Tabs at the bottom or at a side need no word:
    the page writes the `Tabs` there (a `seat` moves it), and the
    template draws the shape.
11. One family (PROPOSED): `List`/`ListItem`, `Tree`/`TreeItem`,
    `Tabs`/`Tab`. The container owns scroll, keys and pick; a row is a
    written line; rows from data come from one `repeat … by` a key and
    handlers carry the key; `selected`, `focused`, `held` on the row;
    `layout`, `empty`, `bars=`, `on:change=` mean the same in each.
    `template ListItem …` in a `List` (a `ListItem` in the repeat that
    writes no body; one with a body stays legal), `template TreeItem …`
    in a `Tree`. Tree's own notes: todo-tree.md, TR2.

**Open, the user's call.**
- TB3: a hidden tab's page asleep (kept, no frames, freed when memory
  is low; new engine work) or dropped and made again (works today).
  Asked 2026-12-14, not answered.
  - DECIDED 2026-12-15 (the user): kept. "hidden tabs - yes. likely
    there will be tabs working on background, for example claude code
    sessions. let's discuss before building". How it is kept: PROPOSED
    under TB3 below, not agreed, not built.
- Which `Tabs` takes Ctrl+Tab when a page holds two (Claude: the
  innermost one holding the keyboard, else the outermost).
  - DECIDED 2026-12-15 (the user): "ok for innermost".
- Whether `template Radio …` serves a `choice` too.
- Templates with a name, picked a row (a folder, a file: todo-tree.md
  TR6), and a template picked by something other than the layout
  (`for_screen=`).
- Tabs that do not fit (TB7): an `overflow=` word on `Tabs`, later.
  Drag to reorder (TB10), later.
- A slanted or free shape (no `Path` kind today): a tab with slanted
  sides is a picture cut in nine for now.
- What is built first. PROPOSED by Claude: (1) `layout` writable on a
  `List`; (2) `template ListItem` with `for_layout=` in a `List`;
  (3) `Tabs` and `Tab` over the List's scroll and selection code;
  (4) Storvald's window with a Home tab and a tab a project (master
  plan MP7). The first two try the two new mechanisms on a kind that
  exists.
  - DECIDED 2026-12-15 (the user): "build order - ok". Not started:
    the hidden tabs talk (TB3) comes first.

**To check in the code before building** (read, not assumed).
- Whether a stack's `spacing=` may be negative.
- Whether a List's `layout` is fixed when the page is built, and what a
  run-time change of it must move.
- How a repeat's rows are pooled (`Pool`, `bind_slot`), for a body made
  anew from another template.
- The rules every new word follows: a new kind's and a new property's
  place in `page::legal` and `WORDS` (new property words last), a
  `## Gxxxx` entry and a `diag.rs` title for each error code, docs
  examples cut from the tours, `perf/expected_counts.txt`.

**How the older points read under Design E.** TB5 (the pick in the
handler) is rule 9 for `Tabs`; a `List`'s handler is still its own
point. TB6 (wheel), TB8 (Ctrl+Tab under a field) and TB9 (middle click)
are parts of rule 8, and TB6 and TB8 stay general gaps for a `Scroll`
and for a page's own shortcuts. TB11 (a bold title keeps its room) is
to be checked for a `Tab`. TB12 (the recipe for tabs known when the
file is written) becomes a recipe for `Tabs`. TB4 (a hidden child
page's `frame`) stands as written.

## What gogo has today

| The part | What it gives a tab strip | What is missing for tabs |
|---|---|---|
| `choice` + `Radio` | one of N across a layout; a Radio with a body is its whole look; `when selected`; the build writes an enum with one variant a Radio (`Handler::Size(Size::Large)`), `rt.pick(NAMES.size, Size::Large)` from code; a re-tap of the pick reports nothing | every Radio is written in the file: no tab made at run time. Around a `repeat` the rows share one Radio name, and the handler carries the row first |
| `List select=one` with `layout Row` | a strip that owns the selection: the picked `ListItem` holds `selected`, a tap on the picked row never unpicks it, `set_selected` and `selected_keys` from code, the selection follows a row's key through a re-sort, a `Button` inside a row takes its own presses (a close button), the strip pans sideways under a finger or a dragged mouse and follows the keyboard's cursor | TB5, TB6, TB7. Left and right arrows are said to move the cursor (REFERENCE, "List"); one ported test of it is still marked ignored (`godot_repeat_list.rs:692`): not checked |
| `repeat … as … by …` + `set_items` | a tab a row, made and freed at run time, matched by key: a kept key keeps its row, with its hover, press and focus | a `ChildPage` in a row takes no `page=` and no `on:` signal (G7023) |
| `ChildPage` + `Nav::set_child_page` | a tab's content as a page of its own: own file, own struct, own handlers; made when code sets it, freed by `remove_child_page` or when another page is set in the same box; a box that is gone or hidden draws no child page and that page takes no touch | TB4 |
| `Scroll` | pans by touch, flings | the mouse wheel does not pan it (TB6); a List already scrolls itself, so a strip needs no Scroll |
| arrangements (`go(...)`) | a fixed set of looks of one page: a way to swap two or three contents written in one file | every content is made with the page, shown or not; no run-time tabs |
| `when selected`, `when hovered`, `when held` | the picked, hovered and pressed looks of a tab, in a style | a `when selected` on a node inside a row never fires (G9014): the row's look goes on the `ListItem` |
| `MouseCursor` | the hand over a link | nothing for a tab: a tab keeps the arrow, as a Button does |
| `Hooks::key` (TurboDot) | the program's shortcuts: Ctrl+Tab, Ctrl+W, in code | TB8 |

## TB1: the three designs

- P1 · <span style='color:red'>TODO</span> · **TB1: Which design a tab strip is built by.**
  USER SEES: nothing yet; this picks what a page's writer writes.
  Check: Storvald's window with a Home tab and a project tab, built the
  chosen way.
  DESIGN, confidence medium.
  - The user 2026-12-14: "for tabs view - what is the ideal long-term
    ergonomic/performant/easy to read write restyle way?". Claude's
    answer, PROPOSED, not agreed: the end state is Design C (a
    `TabStrip` widget written in gogo, shipped by TurboDot, restyled by
    its styles as any widget; the content a `ChildPage`; no `Tabs`
    kind). The first step changes from the recommendation below: write
    the strip as a `widget` with code in a file of Storvald's own from
    day one (`uses` by a path works today), so the page's file says
    `TabStrip` at once and the later move into TurboDot is a move of
    that file plus the road for a crate to ship a `.gogo` file. Fixed
    tabs keep `choice` and `Radio`, with the strip's `Tab` style. Not
    compiled; whether a widget's code can feed a `repeat` in its body
    was not checked.
  - The user 2026-12-14, after that answer: "how would we restyle a
    Tab? in a way that's easy/obvious and not hidden with the above
    proposal? compare with having dedicated keywords/controls e.g. tab
    or Tab or tab_style or tab_item in the language. rust-y. also
    vertical tabs, tabs with overflow, scrollable tabs", and "also
    consider \"behavior only controls\" idea/paradigm that are styled
    (kind of like `choice`)". Claude's answer, PROPOSED, not agreed,
    and it takes back the shipped widget as the end state:
    - A shipped `TabStrip` restyles through a door only: a style
      replaced by its name (the link is a name inside another file), or
      slot words the widget's writer thought of. Vertical and overflow
      would be params that cannot change a widget's layout.
    - A `Tabs` box kind with `tab_style=` or `side=`, `overflow=` words
      is a closed list that grows a word a layout, and `tab_style=`
      names a look for a row the file never shows (gogo writes rows
      out: `ListItem`).
    - Design D, behavior only: the behavior is "one of N", which gogo
      has as `choice`. A tab is a `Radio` with a body the page writes
      (its whole look, `when selected` on it, or a host widget
      `widget TabLook for=Radio`), a run-time tab a `Radio` in a
      `repeat` inside the same `choice`. The layout is the page's:
      `Row` for a top strip, `Column` for side tabs, a `Scroll` around
      it to pan, `Flow` to wrap, a Button and a Popup with a second
      `repeat` for a list of every tab. No tab keyword; the recipe and
      a `Tab` style carry the name.
    - What Design D needs, each a general gap and none a tab's own:
      the pick of a `choice` around a `repeat` as an enum whose
      variant carries the row's key (NEW shape, with SV163); a pick
      from code for such a row and "next, previous" picks; shortcuts
      (TB8); the wheel (TB6); a Scroll that brings the picked item into
      view; a row that shrinks with its title cut; drag to reorder a
      repeat's rows (TB10); a middle click (TB9).
    - Not checked: whether a `choice` may hold fixed Radios and a
      `repeat` of Radios at once today, what its handler carries then,
      and whether `rt.pick` reaches a Radio in a row. Nothing compiled.
  - The user 2026-12-14, on Design D: "behavior only though - things
    like scroll, keyboard interaction, middle mouse button etc. feels
    to me like `tabs` keyword would suite it better", with a sketch
    (`tabs { tab_item { // template widget for each tab } Tab1 Tab2
    repeat ... { } }`) and "might be better. because then folks won't
    have to write in behaviors". Claude agrees, PROPOSED, not agreed in
    its details (Design E): Design D left eight behaviors for each
    strip's writer to put together; `List` is gogo's own example of a
    kind that owns scroll, keys and selection while its rows stay
    written.
    - `Tabs` (NEW kind, a box that scrolls itself as a `List` does) and
      `Tab` (NEW row kind, named when written out: `Tab home`). Rows
      written out and rows from one `repeat` may mix.
    - A look block inside `Tabs` (the user's `tab_item`; Claude's name
      `look`, NEW) with `$params`: the body of every `Tab` that writes
      none. Defined sugar for a host widget placed in each Tab; a Tab
      with a body of its own keeps its own.
    - `layout Row|Column|Flow` as a List's: top strip, side tabs, wrap.
    - Given with no page code: pan by finger, drag and wheel; the
      picked tab brought into view; arrows; Ctrl+Tab and
      Ctrl+Shift+Tab, also while a field has the keyboard; a middle
      click and Ctrl+W raise `on:close=`; never none picked. Later
      words: `overflow=`, drag to reorder.
    - The pick: an enum, a written-out Tab a plain variant, the repeat's
      a variant with the row's key (`Tab::Home`, `Tab::Project(key)`).
    - The content stays outside (a `ChildPage` beside it).
    - Open: which `Tabs` takes Ctrl+Tab when a page holds two (a
      project's files inside a project's tab); whether the look block
      serves `choice` too. Against: a third owner of "one of N" beside
      `choice` and `List` (which one when is to be written down), and
      the most to build. Nothing compiled.
  - The user 2026-12-15: "E so far so good with some tweaks: `look`
    keyword - I don't like it. reads like a verb to me. imagine user
    comes to gogo without any outside knowledge. they won't read teh
    source either. not sure what's better keyword - ideas?", "write
    examples for vertical tabs", "also think about Tree which will come
    shortly. would be good to consider it in the design so gogo feels
    cohesive". Claude's answer, PROPOSED, not agreed:
    - The word: `template Tab $title="" { … }`, a line shaped as a
      `widget` line. gogo's docs already call a repeat's row its
      template. Others weighed: `default Tab` (reads as "the tab picked
      at the start"), `every Tab` (says no Tab differs, and one with
      its own body does), `body`, `item` and `tab_item` (read as a
      row; a word a kind would not serve a Tree). `each` is taken (an
      anim's step word).
    - One word for the family: `template TreeItem …` in a Tree whose
      rows are written out, `template Radio …` in a `choice`. Defined
      shorthand: an item of that kind in the block that writes no body
      gets the template as its body, the item's words as its params.
    - Vertical tabs: `layout Column { Tab … }`, a List's own block; up
      and down arrows move, the strip scrolls up and down. With no
      `layout` block a Tabs is a Row (a List is a Column).
    - The family, so gogo reads as one: `List`/`ListItem`,
      `Tree`/`TreeItem`, `Tabs`/`Tab`. Each container owns its scroll,
      keys and pick; each row is a line the file writes; rows from data
      come from one `repeat … by` a key and handlers carry the key;
      `selected`, `focused`, `held` on the row; `layout`, `empty`,
      `bars=`, `on:change=` mean the same in each. `Tab`, not
      `TabItem`: a tab has a word of its own, a list's row has none.
  - DECIDED 2026-12-15 (the user: "I like `template`, `Tab`"): the
    shared body's word is `template`, the row's kind is `Tab`.
  - The user, the same message: "thinking - maybe we require layout
    block? that would make it obvious how to have vertical tabs. Also -
    how would a user switch between horizontal and vertical tabs?".
    Claude's answer, PROPOSED, not agreed:
    - Require the block: a `Tabs` with no `layout` block is a build
      error whose text shows both forms (`layout Row { … }` for a
      strip, `layout Column { … }` for side tabs). Tabs sit on top or
      at the side about as often, so neither is a default worth hiding.
      A `List` keeps its Column default (lists run down); the two
      differ there, said in the docs.
    - A switch has two parts. Where the strip sits: a `seat`, which a
      `when` moves a node into today (`tabs.seat = sideSeat`). Which
      way it runs: NEW, the `layout` block's kind as a property a pose
      or code may write (`tabs.layout = Column`,
      `rt.set_prop(NAMES.tabs, prop::LAYOUT, …)`), as code writes a
      List's `select=` today. The block states the base; a pose
      overrides it, as with any property.
    - What starts the switch: the screen (`when screen.landscape`), or
      the user's own setting as an `arrangement` (`rt.go`,
      `on:activate=toggle(sideTabs)`). One `Tabs` either way: the same
      rows, the pick kept.
    - Open: a template whose look must differ by direction (a pose
      cannot reach into a template's copies by name today); whether a
      List's `layout` becomes writable the same way. Nothing compiled.
  - DECIDED 2026-12-15 (the user: "yes, require the block, layout
    writable for Tabs and List"): a `Tabs` must write its `layout`
    block; the block's kind is a property a `when` and code may write,
    on a `Tabs` and on a `List`.
  - The user, the same message: "also let's design the template
    different per direction (likely a new template altogether rather
    than modifying existing one) now. I think it will be used quite a
    bit." Claude's design, PROPOSED, not agreed:
    - A template line may say which layout it is for, with the word a
      `when` writes: `template Tab layout=Column, $title="", $icon=""
      { … }`. The line is shaped as a host widget's
      (`widget RadioLook for=Radio, $label=""`): what it is tied to
      first, then its params.
    - Which one a row takes: the template whose `layout=` is the
      container's layout now; if none says that layout, the one
      template with no `layout=`. A row with a body of its own keeps it
      in every layout.
    - Build errors: two templates of one kind for one layout, or two
      with none; a `when` that writes a layout no template covers while
      a row has no body; a word on a row that no template of the block
      declares and that is no property of the row.
    - A row's words go to whichever template is in use; a template
      takes the ones it declares (`icon=` is read by the side template
      alone).
    - At a switch the rows stay (their pick, their keys, their focus);
      each row's body is made anew from the other template, and what
      was only inside the old body is gone (a hover, a text being
      typed). Bodies of the layout not in use do not exist. A still
      frame allocates nothing; the switch allocates once.
    - The same in a `List`: `template ListItem layout=Tiles, … { … }`,
      and a `ListItem` in the repeat that writes no body. A list of
      files that turns into a grid of pictures is this. A `ListItem`
      with its body in the repeat stays legal: no file breaks.
    - Left for the Tree's design (todo-tree.md TR6), with room kept in
      the line: templates with a name, picked a row (`a folder`, `a
      file`), and a template picked by something other than the layout
      (a small screen's). Small differences inside one template by a
      `when`: not designed, the user leans to a whole second template.
    - Not compiled; every word of it is new.
  - The user 2026-12-15: "I like the idea with layout=Row. pros/cons
    of `for_layout=Row`?", and, with a picture of an old editor's
    bottom tabs (slanted sides, the picked tab bold and over its two
    neighbours, the line under the text broken where the picked tab
    meets it): "the current one overlaps the others, much like a
    physical tab. how would that fit in the design?". Claude's answer,
    PROPOSED, not agreed:
    - `for_layout=Row` over `layout=Row` on a template line.
      `template Tab layout=Row` can be read as "this template lays its
      own parts in a Row"; `for_layout=` cannot, and it sits beside
      `for=` (`widget … for=Radio`, `style … for=Slider`): the words
      that say what a thing is tied to start with `for`. It leaves a
      spelling for a later pick by something else (`for_screen=`).
      Against: longer, and not letter for letter the word a `when`
      writes (`tabs.layout = Column`), though a search for `layout`
      finds both.
    - Tabs at the bottom: no word. The page writes the `Tabs` under its
      content, and the template draws a tab that hangs down.
    - Tabs that overlap, three parts:
      1. The rows overlap: a negative `spacing=` on the `layout` block
         (`layout Row spacing=-10`). Whether a stack takes a negative
         spacing today was not checked; a child's negative margin is
         legal (REFERENCE, "Placement").
      2. The picked Tab is drawn over the others and takes the touch
         where they overlap: a rule of `Tabs` (NEW), with no effect
         while rows do not overlap, so it needs no word. The others
         keep the order they are written in. gogo has no word for draw
         order today.
      3. The slanted shape is the template's: today a picture cut in
         nine (`atlas`, `slice`, `edge=`), one for the picked look and
         one for the rest. gogo has no slanted or free shape (no
         `Path`): a gap for a shape that stays sharp and takes a
         theme's color, LATER.
    - Where the picked tab meets the content (the line that breaks):
      the template's too. Under `when selected` the tab sticks out 1
      epx toward the content by a negative margin and takes the
      content's background.
    - A touch lands by a row's box, not by its slant: in the overlap
      the picked tab wins, then the earlier row.
  - DECIDED 2026-12-15 (the user: "yes, for_layout and picked tab on
    top. record all that were not recorded, then lmk when ok to compact
    before building"): a template names its layout with `for_layout=`;
    the picked `Tab` is drawn over the others, a rule of `Tabs` with no
    word. The whole of what is agreed is in "Design E as agreed" at
    this file's top.

### Design A — a recipe: no new kind

The strip is a `List`, a tab is a row, the content is a child page. Every
word below exists today.

```gogo
View shell {
    Column width=fill, height=fill {
        List tabStrip select=one, width=fill, height=36, bars=never,
            on:change=TabPicked {
            empty { }
            layout Row spacing=2 {
                repeat tabs as $tab by $tab.id {
                    ListItem .Tab {
                        Row spacing=6 {
                            Label title text=$tab.title, font_size=13
                            Button close .TabClose text="x",
                                visibility=$tab.close, on:activate=TabClosed
                        }
                    }
                }
            }
        }
        ChildPage content width=fill, height=fill
    }
}
```

```rust
// One tab a record; Home is the first and has no close button. The
// `close` field is a word of `visibility=`, handed as text (not checked).
fn tab(id: i64, title: &str, closes: bool) -> Item {
    Item::Record(vec![("id".to_string(), ItemValue::Int(id)), ("title".to_string(), ItemValue::Str(title.to_string())),
        ("close".to_string(), ItemValue::Str(if closes { "visible" } else { "gone" }.to_string()))])
}
// In `handle`:
Handler::TabPicked => self.show_picked_tab(host),   // reads `selected_keys`, sets the child page
Handler::TabClosed(row) => self.close_tab(host, row),
```

- For: nothing new to learn or to build; the page's file shows the whole
  strip, so its look is restyled as any row is; what happens to a hidden
  tab's content is a line of the page's own code, in sight.
- For: no new cost. A still frame allocates nothing, as any List.
- Against: about 15 lines of `.gogo` and 30 of Rust, copied by every
  program that wants tabs, and each copy must get the gaps right by
  itself (TB5 to TB9).
- Against: nothing in the file says "these are tabs": a reader sees a
  List.

### Design B — a new kind, `Tabs`

gogo draws the strip and owns it all: overflow, keys, the close button,
the middle click, reorder. NEW words are marked.

```gogo
Tabs projects on:change=TabPicked, on:close=TabClosed {      // NEW kind, NEW event `close`
    tab home text="Home", closes=false {                     // NEW word `tab`, NEW `closes=`
        ChildPage homeBox page="home_page.gogo"
    }
    repeat open as $project by $project.id {
        tab text=$project.name {
            ChildPage                                        // today refused in a row with `page=` (G7023)
        }
    }
}
```

```rust
Handler::TabPicked(tab) => …,     // NEW: what `tab` is, when some tabs are the file's and some are rows
Handler::TabClosed(tab) => …,
```

- For: one line says "tabs"; every program's tabs behave alike; the keys
  and the overflow are built once.
- Against: a third owner of "one of N", beside `choice` and `List`: two
  keywords already cover the concept.
- Against: hidden meaning. Whether a hidden tab's body exists, is laid
  out, or runs is a rule inside the kind that no line of the file shows.
- Against: a drawn strip takes restyle badly. A native Toggle's pill and
  knob take no restyle today (G3002), and REFERENCE says "No WPF-style
  ControlTemplates (by design)".
- Against: the pick has two shapes at once: an enum for the file's tabs,
  a key for a repeat's.
- Against: the biggest to build, and every page pays for its code paths
  in the compiler and the layout.

### Design C — a widget gogo ships, `TabStrip`

The strip of Design A, written once as a widget with code and shipped
with TurboDot. The content stays the page's (a child page).

```gogo
uses "turbodot:tab_strip.gogo"          // NEW: a file a crate ships
View shell {
    Column width=fill, height=fill {
        TabStrip tabs on:picked=TabPicked, on:closed=TabClosed
        ChildPage content width=fill, height=fill
    }
}
```

```rust
// The widget's own calls and signals (`signal picked(i64)`, `signal closed(i64)`):
self.widgets.tabs.set_tabs(host, &[Tab { id: 0, title: "Home", closes: false }]);
Handler::TabPicked(id) => …,
Handler::TabClosed(id) => …,
```

- For: no new language concept: a widget, its signals, its style. One
  place gets the gaps right; a program restyles it as any widget.
- For: the handlers carry the tab's id, typed, with no call back into
  the List.
- Against: gogo has no way today for a `.gogo` file to use a widget
  another crate ships (`uses` takes a path from the file that writes
  it). That
  road is new work of its own, and it is the road every later shipped
  widget (a Splitter, a Tree) would take.
- Against: a widget with code runs on TurboDot only. A host of its own
  over `gogo-ui` gets nothing.
- Against: a second copy does not exist yet. Written before it does, the
  widget's calls are guessed.

### Recommendation

Design A now, for Storvald, and close in gogo the gaps that every strip
shares (TB4 to TB8). Design C when a second program copies the recipe:
by then the calls are known, and the road for shipped widgets is worth
building for the Splitter and the Tree too. Not Design B: it adds a
keyword for a concept two keywords already cover and hides what a
hidden tab costs.

Breaks: none for Design A. TB5 changes one handler's shape (below).

## The other points

- P1 · <span style='color:gray'>CUT</span> · **TB2: The first step: Storvald's strip from a `List`, its content a child page.**
  Storvald opens on one page (`ui/skills_page.gogo`, `SkillsPage`) with
  no tabs.
  USER SEES: an open project has no tab to come back to.
  PROPOSED: a new first page, the shell: the strip of Design A over one
  box. Home is the tab with id 0 and no close button, always first in
  the list code hands the strip. A project is one tab, its id the
  project's place in the program's state. The box holds the picked
  tab's page: the Home page, or a project page made for that project.
  Ctrl+Tab and Ctrl+W through `Hooks::key` until TB8.
  Check: a test opens two projects, picks each tab, closes one: the box
  holds the right page each time, Home's tab has no close button and
  stays first, and closing the picked tab picks the tab left of it.
  DESIGN, confidence medium.
  - CUT (2026-12-15, Claude, after the user's Design E): Storvald's
    strip was never built from a `List`; it is a `Tabs`, with its
    content in one `ChildPage` box that keeps a page a tab. Built as
    TB17, whose test is this entry's check.

- P1 · <span style='color:lightgreen'>DONE</span> · **TB3: How a tab's content is kept while another tab shows.**
  Three ways, each possible today:
  1. One box, the page swapped: `set_child_page` into the same box frees
     the page that was there (its `left` runs first). A hidden tab costs
     nothing. A tab that comes back is made again: its scroll place, its
     selection and its caret are gone unless its code kept them.
  2. A box a tab, all alive: a `repeat` of boxes in a `Layers`, the
     picked one shown, the others `visibility=gone`. A tab that comes
     back is as it was, at once. Each hidden tab keeps its nodes, its
     laid-out text and its pictures, and its `frame` runs (TB4).
  3. `CachedPage`: a page kept between opens by the engine. Not checked
     whether a child page can be one.
  USER SEES: with 1, a file list scrolled far down is back at its top
  after a look at another tab; with 2, memory grows with every open
  project.
  PROPOSED: way 1 now. What a tab must show again (the picked file, the
  scroll place) is written into the program's state in the page's
  `left` and read in its `loaded`: the same state a restart needs. A
  page's open is small: 131,561 instructions for the perf app's
  controls page and 4,284,027 for its first frame (GitHub's counts of
  `54a3826`; about a millisecond or two, worked out from the counts,
  not timed). Way 2 for the tabs that cannot be dropped, when they
  come: a project running live in its tab (the user's point 10).
  Check: a project tab left and picked again shows the same file and
  the same scroll place.
  DESIGN, confidence medium.
  - PROPOSED 2026-12-14 (Claude, in the same answer; not agreed): the
    end state is a fourth way, a hidden tab's page ASLEEP: one box keeps
    its pages by key and shows one (NEW, a call such as
    `nav.show_child_page(box, key, make)`); a page not shown keeps its
    nodes, scroll place and caret, gets no `frame`, is not asked
    `needs_frames` (TB4), and the engine frees it when memory is low, as
    it frees cached pages; a freed tab is made again from the program's
    state. Way 1 stays the step that works today. Against: memory a
    hidden tab until it is freed; the engine work is new. Whether a
    child page can be a `CachedPage` today is still not checked.
  - DECIDED 2026-12-15 (the user): a hidden tab's page is kept. "hidden
    tabs - yes. likely there will be tabs working on background, for
    example claude code sessions. let's discuss before building".
  - PROPOSED 2026-12-15 (Claude, in the answer to that; not agreed,
    not built):
    1. The work and the page are two things. A session's work (its
       process, the text it sends) is held by the program's state
       (`App`), never by the tab's page: a thread reads the session,
       `Waker::wake` asks for a frame from that thread, `App::frame`
       takes what came (both exist; the pair was not tried for a
       stream). Reasons: a hidden tab's row shows "waiting for you"
       from state; Home lists every session and what it does; a page
       freed when memory is low, or a tab closed, must not end a
       session; a restart makes pages from state.
    2. A page asleep keeps its struct, its nodes, its scroll place, its
       caret, a text half typed, its laid-out text and its own child
       pages. It gets no `frame`, no `needs_frames`, no `after_layout`,
       no layout, no draw, no touch and no key. It still hears what
       every live page hears (`paused`, `quitting`, `focus_lost`,
       `memory_low`, `language_changed`). It hears `covered` when
       its tab hides and `show` when its tab is picked again: both
       calls exist, and `show` ("Writes program's data into page") is
       where it writes what state got while it slept.
    3. One `ChildPage` box keeps several pages, each under a key, and
       shows one (NEW, names Claude's):
       `host.nav.show_child_page(NAMES.content, key, || ProjectPage::new(id))`
       shows the page kept under `key`, or makes it with the closure
       when none is kept; `host.nav.close_child_page(NAMES.content, key)`
       frees one (its `left` first). `set_child_page` stays as it is: a
       box with one page.
    4. When memory is low the engine frees every page asleep, after its
       `left`; its tab stays, and a pick makes the page again from
       state. `Program::memory_low` is called from one place
       (`start.rs`), which a phone's OS reaches; whether Windows ever
       raises it was not checked. No count limit on a PC in the first
       version.
    5. TB4 is part of this: a child page that is not drawn gets no
       `frame`.
    Against: memory a hidden tab; the engine's `child_at(parent, node)`
    holds one page a box today and must hold several. Compared with a
    box a tab (way 2): no `repeat` of boxes in the file, no child page
    set into a repeat's row.
    Asked of the user: (a) does closing a tab end its session, or does
    the session go on and show in Home's list; (b) is there a page
    that must run while hidden (a game shown live in a tab, MP14), or
    is "the work is in state" the one rule; (c) what must never be
    lost when a page asleep is freed (a text half typed): written to
    state in `left`, or saved by the engine through the page's
    `Restorable::save`.
  - DECIDED 2026-12-15 (the user), to those three: "1 yes / 2 go with
    your suggestion / 3. second", then "build". So: (a) the work lives
    in the program's state and a page asleep gets nothing, the one
    rule (a page that runs while hidden waits for MP14); (b) closing a
    tab does not end its session: the session goes on and shows in
    Home's list with a stop button of its own (Storvald's design, for
    the sessions' build, not for TB17's first tabs); (c) what a page
    asleep shows is saved by the engine through the page's
    `Restorable::save` when the engine frees it, and the page made
    again gets it through `Restorable::restore`. Points 2 to 5 of the
    proposal stand as written. Built as TB16.
  - SHIPPED (2026-12-15): Storvald `72a6439`, as TB16 says, with one
    difference from point 2 for the user's review: a page asleep lets
    go of its caret (TB16, point 3).

- P2 · <span style='color:lightgreen'>DONE</span> · **TB4: A hidden child page's `frame` runs every frame.**
  `Program::frame_pages` (`crates/turbodot/src/program.rs`) calls
  `frame` on every child page in `child_order`, with no look at its
  box. Drawing does look: `list_page_with_children` skips a child page
  whose box is gone or hidden. `needs_frames` is asked of each page
  whose `frame` runs, so a hidden page that moves keeps the program
  drawing.
  USER SEES: nothing with one or two tabs; with many kept alive (TB3,
  way 2), a frame's time grows with the tabs nobody looks at, and a
  hidden Home page whose stars fly keeps the fan on.
  PROPOSED: a child page whose box is not drawn gets no `frame` and is
  not asked `needs_frames`; it is told when it hides and shows
  (`covered`, `show`), as a page under a fullscreen page is.
  Check: a test with a child page in a gone box counts its `frame`
  calls over ten frames: none; the program asks for no frame.
  GAP, confidence high for the code read, medium for the fix.
  - SHIPPED (2026-12-15): Storvald `72a6439` (TB16, point 4). The
    check is the tour's `a_child_page_in_a_hidden_box_gets_no_frame`.
    One difference from the proposal: such a page STAYS laid out, so
    a dialog made ahead in a hidden box shows at once (FanRust's brush
    dialog).

- P2 · <span style='color:lightgreen'>DONE</span> · **TB5: A List's change handler carries no pick.**
  `List picker on:change=TabPicked` gives `Handler::TabPicked` with no
  value (REFERENCE, "List"); the event's value is the row's name. Code
  calls `selected_keys`, which returns a new `Vec` each call. A
  `choice` hands its pick to its handler; a row's Button hands its row
  (`Handler::TabClosed(row)`).
  USER SEES (an app's writer): one more call, and an allocation at each
  pick.
  PROPOSED: under `select=one`, a List's change handler carries the
  picked row's place, as a row's handler does:
  `Handler::TabPicked(row)`. Under `many` it stays as it is. Breaks:
  each match on a `select=one` List's change handler.
  Check: `List strip select=one, on:change=Picked` builds
  `Handler::Picked(usize)`, and a tap on the third row hands it 2.
  GAP, confidence medium.
  - BUILT 2026-12-15 (the user: yes to "a List's handlers carry the
    key"; todo-tree.md, "The third build"): the key, not the place, and
    under `many` too. Every handler of a List whose `repeat` has `by`
    carries the row's key first: its own `on:change=` and
    `on:activate=`, and each line in a row. `change` is raised on the
    row now, as a Tree's is. BREAKS: `Handler::X(row)` of a List's row
    and `Handler::X` of a List's own line are `Handler::X(ItemKey)`; a
    List's name no longer hears its `change`. A List with no `by` keeps
    the row's number. Changed for it: Storvald's `OpenRecent` and
    `PickSkill`.

- P2 · <span style='color:lightgreen'>DONE</span> · **TB6: The mouse wheel does not pan a strip.**
  REFERENCE, "Scroll": "The mouse wheel does not pan a Scroll yet (it
  steps a Slider or Toggle under the pointer)". A List scrolls by the
  same code.
  USER SEES: with more tabs than fit, a mouse reaches the last ones by
  pressing on the strip and dragging it sideways.
  PROPOSED: the wheel pans the Scroll or List under the pointer along
  its axis; over a sideways strip a plain wheel turn pans sideways.
  Check: a wheel turn over a strip wider than its box moves its offset.
  GAP, confidence high.
  - SHIPPED (2026-12-15, Storvald `8a08209`): TurboDot's `PageUi::wheel`
    pans the nearest `Scroll`, `List`, `Tabs` or `Document` under the
    mouse along the way it pans (`layout::scroll_axes_of`): sideways
    for a strip; a box that pans both ways moves sideways with Shift
    held. Check: the tour's `the_wheel_pans_a_strip_of_tabs_sideways`.
    gogo's own `Input::wheel` still pans nothing (it steps a Slider or
    a Toggle): a host with no TurboDot pans by its own code.

- P2 · <span style='color:red'>TODO</span> · **TB7: Tabs that do not fit: scroll, shrink, or a menu.**
  A `layout Row` List gives each row its own width and pans.
  USER SEES: the strip's last tabs are off screen with no sign they
  exist.
  Ways: (1) scroll, with a fade at the cut edge; (2) every tab narrower,
  its title cut with "…", down to a smallest width, then scroll (what
  browsers do); (3) a "more" button at the strip's end that lists every
  tab. Way 2 needs a row that shrinks and a title that cuts; whether
  `text_fit=` does the cut was not checked.
  The user's call. PROPOSED: way 1 with TB6 first; way 3 when projects
  are many.
  DESIGN, confidence low.

- P2 · <span style='color:lightgreen'>DONE</span> · **TB8: Ctrl+Tab and Ctrl+W reach no page while a field has the keyboard.**
  TurboDot hands a key to `Hooks::key` "while no field has focus"
  (`crates/turbodot/src/hooks.rs`); a node's `on:key=` is heard on the
  node that has the keyboard alone.
  USER SEES: the tab keys work until the user clicks into a text, then
  stop.
  PROPOSED, to design with the user: keys a page names in its file,
  heard wherever the keyboard is, before the field
  (`shortcut ctrl+tab = NextTab` in the `page` block: NEW). Until then
  the two keys in `Hooks::key`.
  Check: a test types Ctrl+Tab with an Input focused: the next tab is
  picked and the Input gets no letter.
  GAP, confidence medium.
  - BUILT (2026-12-15, Storvald `8a08209`), for a page with a `Tabs`:
    `Input::key` asks `Input::tabs_key` before the field that has the
    keyboard, and TurboDot's `Pages::key` asks its pages from the
    topmost down at such a key. PENDING - the check as written (an
    Input with the keyboard, on the Tabs' page and on a child page):
    it is TB17's test. A page with no `Tabs` still uses `Hooks::key`.
  - SHIPPED (2026-12-15): Storvald `72a6439`. The check is the tour's
    `the_tab_keys_work_while_a_field_of_a_tabs_page_has_the_keyboard`:
    with the caret in a field of the picked tab's page, Ctrl+Tab picks
    the next tab and Ctrl+W closes the tab, and no letter is typed.
    The keys go through `Program::tabs_key` (TB16, point 7).

- P3 · <span style='color:lightgreen'>DONE</span> · **TB9: A middle click on a tab closes it.**
  A touch carries its buttons (`Touch::buttons`). Whether a press
  surface's `activate` comes for the middle button, and whether a
  `ListItem` takes `on:pointer=`, was not checked.
  USER SEES: a middle click on a tab does nothing, or picks it.
  Check: a middle press and lift on a tab's row reaches code as that
  row's close.
  UNCHECKED.
  - SHIPPED (2026-12-15, Storvald `8a08209`): a press of the mouse's
    middle button on a `Tab` raises its `Tabs`' `on:close=` for that
    tab, at the press, and picks nothing. Check:
    `tabs::the_keys_and_the_middle_button_of_a_tabs`. A `List`'s row
    has no such event.

- P3 · <span style='color:lightgreen'>DONE</span> · **TB10: Drag a tab to reorder.**
  `set_items` in a new order moves the rows and keeps each row's state.
  Missing: the drag itself (a row that follows the pointer, the others
  making room). The same work serves a list reordered by hand.
  USER SEES: tabs stay in the order they were opened.
  DESIGN, confidence low.
  - SHIPPED (2026-12-15): `on:reorder=TabMoved` on a `Tabs` with a
    `repeat` lets the user drag its tabs, and the handler gets the tab and
    its new place (`Handler::TabMoved(Tab, usize)`); the page orders its
    items. A line shows the place; the others do not make room, so a step
    of the drag lays out nothing. A finger drags a tab it held for half a
    second. Checks: `tabs::a_tab_is_dragged_to_another_place`, the tour's
    `a_dragged_tab_gets_the_place_it_was_dropped_at`, Storvald's
    `a_projects_tab_is_dragged_to_another_place`. A `List`'s rows do not
    drag.

- P3 · <span style='color:red'>TODO</span> · **TB11: A picked tab's bold title keeps its room.**
  RT19 keeps the room of a box whose own `when` turns it bold. A tab's
  title is a Label inside a `ListItem`, and the List turns `selected`
  on the row, not on the Label, so the bold is written from the row
  (`when selected title.bold=true`). Whether the room is kept for a
  Label a `when` of the box around it turns bold was not checked.
  USER SEES: the tabs after the picked one move a pixel or two at each
  pick, in a font file with a bold of its own.
  Check: the tour's `a_picked_choice_turns_bold_and_moves_no_choice`,
  written for a List's row.
  UNCHECKED.

- DOC · <span style='color:lightgreen'>DONE</span> · **TB12: A recipe for tabs known when the file is written.**
  For a fixed set (a settings page's three sections) `choice` reads
  best: `choice section value=general { Row { Radio general …; Radio
  keys … } }` gives the enum `Section`, `Handler::Section(Section::Keys)`
  and a `match` that stops the build when a tab is added. The content
  is a child page a tab, or an arrangement a tab when all are small.
  USER SEES: no recipe to copy.
  PROPOSED: a COOKBOOK recipe, "How do I make tabs?", with both forms:
  this one, and Design A for tabs made at run time.
  DOC.
  - SHIPPED (2026-12-15, Storvald `8a08209`): COOKBOOK "How do I show
    tabs?", for the `Tabs` kind Design E made of both forms: tabs
    written out and tabs from data in one strip. Its examples are the
    tour's page, compiled and run by the tour's tests.

## The build (agreed 2026-12-15: "build order - ok", then "build")

One step, one checked push. A step's own forks are raised when found.

**The user, 2026-12-15, late** (while step 1 was being checked): "I'll be
out for the night. once you finish the tab, do the tree as well. keep in
mind ergonomics, ideal long term solution, performance, easy to
read/write/understand/maintail. any design choices lmk at the end with
explanation. keep things in trackers as soon as possible to survive
autocompacts." So: after TB13 to TB17 the Tree is built (todo-tree.md).
A fork found on the way is decided by Claude, written here as "DECIDED
by Claude … for the user's review", and listed for the user at the end
with its reason.

**Known red, not of this work.** `crates/storvald/tests/home.rs`,
`the_menus_buttons_come_in_one_after_the_other`, fails since the user's
commit `b4ef309` ("instant button show") took `on:show=play(menuIn)` off
the Home page's root: the test's own text says it is red without it.
Left as it is (the page is the user's); every round of this work counts
that one failure, twice (workspace run and packages run).

- P1 · <span style='color:lightgreen'>DONE</span> · **TB13: A List's `layout` is written by a `when` and by code.**
  Design E rule 3. `list.layout = Column` in a `when`, and
  `rt.set_prop(NAMES.list, prop::LAYOUT, …)` from code; the `layout`
  block states the base. The rows stay (keys, pick, focus).
  USER SEES: a strip of rows that turns into a column when its page
  asks, with the picked row still picked.
  Check: a test that switches a List's layout by a `when` and by code,
  and reads each row's rectangle and the pick before and after.
  - BUILT 2026-12-15, not pushed yet (round `tb13`). The word:
    `PropKey::Layout` (`layout`, last in `WORDS`), its words `Row`,
    `Column`, `Flow`, `Tiles`; from code `prop::LAYOUT` and
    `prop::Layout`. How: the box a `layout` block makes keeps the kind
    it was compiled with, and the layout pass asks `laying_kind(page,
    res, id)`, which reads the List's `layout` word for that one box
    (`layout::rows_box` finds it). No field was added to `Node`; a box
    that is no Row, Column, Flow or Tiles pays one compare.
    Files: `crates/gogo-ui/src/page.rs`, `prop.rs`, `layout.rs`,
    `compile.rs`; `tests/list_layout.rs` (6 tests); `docs/REFERENCE.md`
    (List), `docs/gogo-errors.md` (G9017), `docs/gogo-design.md` (the
    List's row of words).
  - DECIDED by Claude 2026-12-15, for the user's review:
    1. A List whose `layout` is written needs its `layout` block
       (G9017): with no block there is no box to lay out another way. A
       code write on such a List stops a debug build with a message.
    2. `layout=` on the List's own line is refused (G9017): the block is
       where a List says it, one way to write it.
    3. A `when` that turns a List onto its other axis (a strip into a
       column, or back) must have a size written for that axis, on the
       List's line or beside the write (`picker.height = fill`); else
       G9017. Why: a List takes the room of its scroll axis by default
       only for the layout its block writes, and a column with no
       height shows no row. A required line beats a default nobody
       sees; it also left the resolve untouched. A code write is not
       checked (the docs say to write the size).
    4. The offset of the axis a List no longer scrolls on is kept: a
       strip panned sideways, turned into a column and back, is panned
       as it was.
    5. The words on the block's line are its kind's own (`layout Tiles
       cols=3`): a List turned into another kind lays out with that
       kind's defaults, `spacing=` holding for each. A way to write
       `cols=` for a layout the block does not write: not built.
  - Checks run: `tests/list_layout.rs`, 6 green (a `when` there and
    back, code there and back, every word, a List that hugs its rows,
    a panned strip, the three build errors and what passes); gogo-ui's
    whole suite green (1628 in `suite`). A piece that marked the rows'
    box for the kept layout was deleted: the tests passed without it
    (the kept layout already measures a changed box's whole subtree).
  - SHIPPED 2026-12-15: Storvald `adea2e6`, pushed; FanRust's pins on
    it, the pin check passed. Round `tb13`: Storvald 2349 passed and 1
    failed (the known Home test), FanRust 2973 passed, 0 failed; clippy
    exit 0; perf counts unchanged. Two old clippy warnings of
    `layout.rs` fixed on the way (the test module moved to the file's
    end; a type alias for `grid_measure`).

- P1 · <span style='color:lightgreen'>DONE</span> · **TB14: `template ListItem` with `for_layout=` in a `List`.**
  Design E rules 4, 5, 6 and 11. A `ListItem` in the repeat that writes
  no body takes the template of the List's layout now; at a switch
  each row's body is made anew from the other template.
  USER SEES: a list whose rows are one short line each in the file, and
  whose rows look different as a strip and as a column.
  Check: tests of the selection rule (the template of the layout, else
  the one with no `for_layout=`), of each build error of rule 5, and
  of a switch (the bodies change, the pick stays).
  - PLAN and DECIDED by Claude 2026-12-15, for the user's review (not
    written yet):
    1. A `template` is compiled as a widget with no name, whose host is
       the row (`for=` the row's kind, as `widget RadioLook for=Radio`
       is today): `$params`, one root, and `when selected title.bold =
       true` beside the root answering the ROW's state. A row with no
       body places it by itself, and the row's words the template
       declares go to it. One difference from a widget: a handler's name
       in a template is the page's handler (a template is part of its
       page, a widget's file is not).
    2. With two templates, each row holds BOTH bodies, and the one not
       in use is gone: not laid out, not drawn, no touch. This differs
       from rule 6 as proposed ("bodies of the layout not in use do not
       exist"). Cost: such a List has a row's nodes once a template.
       Gain: a switch allocates nothing and moves no node, a row's node
       ids stay, what is inside a body (a text half typed) is there
       after a turn, and the build reuses what gogo has (no second
       pool, no rows made again, no focus moved to a new node). The
       bodies not in use can be made lazily later with no change to a
       file.
    3. How the body in use is picked: the List raises a state of its
       own for its layout now (named so that no file can write it), and
       each template's root is gone unless its state is on. A step
       before the resolve reads the List's layout (code's write, else
       its `when`s, else its block) and flips the state by the road
       `set_custom` uses, so the kept resolve follows it in the same
       frame.
    4. Names written inside a template are the template's own (its
       `when` uses them); code reaches a row's parts through the row's
       words. A `$param` named as a word the row itself takes is a
       build error. A template's `when selected` (and `focused`,
       `held`) takes the place of the row's default look for that
       state, as a `when` on the row does.
  - BUILT 2026-12-15 as planned above, not pushed yet (round `tb14`).
    `template` is a reserved word now (BREAKS: a widget or a node named
    `template` no longer builds; none in Storvald or FanRust). New
    error code G9019 (`docs/gogo-errors.md`). Files:
    `crates/gogo-ui/src/compile.rs` (`with_row_templates`,
    `row_template`, `give_rows_templates`, `show_template_by_layout`,
    `host_answered`), `runtime.rs` (`follow_layouts`, `layout_now`,
    `LayoutFollow`), `parser.rs`, `diag.rs`; `tests/row_templates.rs`
    (8 tests); `docs/REFERENCE.md` (List: `template`),
    `vscode/syntaxes/gogo.tmLanguage.json` (the word is colored; the
    extension's publish is the user's).
  - DECIDED by Claude 2026-12-15 while building, for the user's review:
    5. A `template` line takes `for_layout=` and `$params` and nothing
       else: a look goes on the node inside (one place to look).
    6. When a row leans on a template, every layout the List can have
       needs one: the layout its block writes, and each layout a `when`
       writes (G9019). A code write of a layout with no template shows
       rows with no body; not checked.
    7. The node of a template a layout takes no `visibility=` (G9019):
       the List writes that word on it to show and hide the body.
    8. The List's layout states are raised when the page's `Runtime` is
       made too, so the first look shows the right body on every road.
  - Checks run: `tests/row_templates.rs`, 8 green (a row takes the
    template with its words; a template's `when selected` answers the
    row and the default fill steps aside; two templates follow a `when`
    and a code write in the frame of the change; a handler in a
    template is the page's and carries the row; the template with no
    layout serves the rest and a row with a body keeps it; eleven build
    errors; what a build writes; the first look). RED check: with the
    call of `follow_layouts` taken out, three of them fail. gogo-ui's
    whole suite green (1636 in `suite`).
  - SHIPPED 2026-12-15: Storvald `ce385a4`, pushed. Round `tb14`:
    Storvald 2357 passed and 1 failed (the known Home test), FanRust
    2981 passed, 0 failed; clippy exit 0; perf counts unchanged.

- P1 · <span style='color:lightgreen'>DONE</span> · **TB15: The `Tabs` and `Tab` kinds.**
  - FOUND 2026-12-15, building the Tree: one more BREAK of this step,
    not listed then. `close` became an event word, so a widget's or a
    page's `signal close` no longer builds (G0077 says to name what
    happened: `closed`). The Tree's `on:open=` does the same to
    `signal open`.
  Design E rules 1, 2, 7, 8, 9, 10. Written `Tab` rows and one repeat
  may mix; a required `layout` block; the picked `Tab` drawn over the
  others; the keys, the wheel and the middle click of rule 8; the
  innermost `Tabs` that holds the keyboard takes Ctrl+Tab; the pick as
  an enum in the handler.
  USER SEES: a tab strip written in a few lines, with no page code for
  its scroll and its keys.
  Check: tests a rule, and a page of the perf app or the tour that
  shows a strip and side tabs.
  - PLAN and DECIDED by Claude 2026-12-15, for the user's review (being
    written):
    1. Two new kinds, `Tabs` and `Tab`, beside `List` and `ListItem`.
       What the family shares asks `Kind::holds_rows()` (a List, a
       Tabs; a Tree later) and `Kind::is_row()` (a ListItem, a Tab).
    2. A `Tabs`' body holds its `template` lines and one `layout` block
       (required; new error code G9020, whose text shows a strip and
       side tabs), and nothing else: a box beside the tabs is written
       beside the `Tabs`. The block holds `Tab` lines written out, each
       with a name, and at most one `repeat … by` whose row is a `Tab`.
       No `empty` and no `select=`: one tab is always picked.
    3. The pick: the first written `Tab` at the start, or the one that
       writes `selected=true`. It is kept by the written tab's node or
       by the repeat row's KEY. When the picked row's item is gone
       (`set_items`), the tab before it is picked; a write from code
       fires no event, the page reads `rt.picked_tab`.
    4. The pick's enum, one a `Tabs`: named from the `Tabs`' name with
       `Tab` at its end (`Tabs side` gives `SideTab`); a name that ends
       in `tabs` loses its `s` (`Tabs tabs` gives `Tab`, `Tabs
       fileTabs` gives `FileTab`). A written `Tab home` is `Tab::Home`,
       the repeat's `Tab open` is `Tab::Open(gogo_ui::ItemKey)`.
    5. Handlers: `on:change=TabPicked` and `on:close=TabClosed` on the
       `Tabs` line give `Handler::TabPicked(Tab)` and
       `Handler::TabClosed(Tab)`. ANY handler written inside a `Tab`
       (its body, its template) carries the tab first, in place of a
       row's number: so a template's close button and the `Tabs`'
       `on:close=` name ONE handler (`Button close
       on:activate=TabClosed`). Nothing closes by itself: the page's
       handler takes the item away.
    6. From code: `rt.pick_tab(&page, NAMES.tabs, &Tab::Open(key))`,
       `rt.picked_tab(&page, NAMES.tabs)`; `NAMES.tabs` is typed by the
       `Tabs`' own enum, so another `Tabs`' tab does not compile.
    7. The picked `Tab` is drawn over the others and takes the touch
       first, through the paint-order bump gogo has (`set_raise`).
    8. With no page code: the wheel pans the strip (fixed for a `List`
       strip too: TB6), the picked tab is brought into view, arrows
       move the keyboard's cursor among the tabs and Enter or Space
       picks (a List's rule, one for the family), Ctrl+Tab and
       Ctrl+Shift+Tab pick the next and the one before (wrapping), also
       while a field has the keyboard; Ctrl+W, and a press of the
       mouse's middle button on a tab, raise `on:close=`. The `Tabs`
       that takes those keys: the innermost one holding the keyboard,
       else the first one of the page, else one of the page that holds
       this page (TurboDot asks pages from the inside out).
    9. `template Tab …` is `template ListItem …` (step 2's code, with
       the row's word).
    10. Not in this step: a `Tabs` in a widget's body or in a repeat's
        row (a build error for now), `overflow=` (TB7), drag to
        reorder (TB10).
        - 2026-12-15: in a widget's body it is built (todo-dock.md
          DK13); in a repeat's row it stays a build error.
    11. A `Tab`'s name says which tab it is (`Tab home` is
        `Tab::Home`), so it is no handler name: a tap on a tab with no
        `on:activate=` reports its `Tabs`' change and nothing else. A
        close request is heard only by an `on:close=`.
  - PROGRESS 2026-12-15 (not committed yet, in the clone's tree): the
    kinds, the compile rules (G9020), the pick in `runtime.rs`
    (`TabPick`, `pick_tab`, `picked_tab`, `settle_tab_pick`), the keys
    and the middle button in `input.rs`, `src/tabs.rs` (`TabName`,
    `TabsName<T>`), and 3 green tests in `tests/tabs.rs` (start pick and
    tap; the pick follows its key; keys and middle button). LEFT: a
    Tabs' repeat must have `by`; emit (the enum, `NAMES`, handlers that
    carry the tab, `from_tab_event`); TurboDot (`NameUse::TakesTab`,
    keys asked from the inside page out, the wheel's axis); the picked
    tab brought into view (test); docs; round; ship.
  - PROGRESS 2 (2026-12-15, in the clone's tree): emit done
    (`emit.rs`: `tabs_enum_name`, `tabs_shape`, `tabs_enum`,
    `NameEntry::Tabs`, `HandlerVariant::tab`, `from_tab_event_arms`,
    `TAKES_TAB`); `HandlerName::TAKES_TAB` + `from_tab_event`;
    `Runtime::tab_of`; TurboDot `NameUse::TakesTab`, `Pages::key` asks
    pages topmost first at a Tabs' key (`Input::is_tabs_key`), stops
    under a modal page; `PageUi::wheel` pans a strip sideways (TB6),
    Shift+wheel pans sideways a box that pans both ways. `ItemKey` got
    `Eq, Hash`. LEFT: a Tabs' repeat must have `by`; tests of emit, of
    TurboDot's three changes, of the reveal; a tour page; docs
    (REFERENCE, gogo-errors G9020, gogo-design kinds, COOKBOOK, vscode
    grammar); round; ship.
    DECIDED by Claude: a `Tab`'s own body names (`#1/title`) are not in
    `NAMES`; a tab's text comes through its template's `$` words. A
    named press inside a written `Tab` (`Button x` with no `on:`) keeps
    its plain handler (`Handler::X`): only `on:` lines carry the tab.
    A widget with code in a repeat's `Tab` still carries the row's
    number (as in a `ListItem`): not changed in this step.
  - BUILT 2026-12-15 (in the clone's tree, round `tb15` next): all of
    the plan above. Added on the way:
    - `Tabs … height=hug` on a strip is as tall as its tallest tab
      (the tour's page uses it; no number to keep in step with a tab).
    - The reveal of a picked tab pans along the way the tabs lie only.
      Found by the tour's wheel test: a tab taller than its strip moved
      the strip 6 epx down, and nothing moved it back.
    - `Pages::key` (TurboDot) asks pages topmost first at a Tabs' key,
      and stops under a page that takes every touch (a dialog): pages
      under a dialog get no Ctrl+Tab.
    - Shift+wheel pans sideways a box that pans both ways.
    - The arrows walk a tab, its close button, the next tab (a List's
      rule: the nearest box that takes the keyboard).
    - `PageUi::pick_tab`, `PageUi::picked_tab` (TurboDot);
      `gogo_ui::ItemKey` at the crate's root, with `Eq` and `Hash`.
    - The tour got a tabs page (`examples/tour/ui/tabs_page.gogo`,
      module `tabs`, a button on the window's list): a strip with a
      written tab and a tab a note, and side tabs.
    Checks: `crates/gogo-ui/tests/tabs.rs` 11 tests (errors, start
    pick, tap, keys, middle button, the pick by key, reveal in the same
    frame, overlap, a template a layout, the generated Rust, hot
    reload, arrows); the tour 3 tests (a tap tells the page which tab,
    the keys reach the handlers, the wheel pans the strip). RED checks:
    with no `TakesTab` in TurboDot's handler table 2 tour tests fail;
    with the second layout of the reveal frame taken out the reveal
    test fails; the tab-name-is-no-handler rule and the reveal's axis
    were seen red before their fixes.
    Docs: REFERENCE "Tabs", the events table (`close`), the Scroll
    note on the wheel; gogo-errors G9020; COOKBOOK "How do I show
    tabs?"; the kind-words block; the VS Code grammar (`Tabs`, `Tab`).
    BREAKS: `EventKind` got `Close` (a `match` with no `_` arm stops
    compiling); `Kind` got `Tabs` and `Tab`; `NameEntry` got `Tabs`;
    the mouse wheel over a sideways strip pans it (before: nothing
    moved, the turn was taken); Ctrl+Tab and Ctrl+W go to a `Tabs`
    first on a page that has one.
    NOT CHECKED: how the tour's tabs page looks (the user's eyes); the
    keys with a child page that has the keyboard (TB17's test).
  - SHIPPED (2026-12-15): Storvald `8a08209` "Add Tabs and Tab kinds".
    Round `tb15`: Storvald's workspace 2371 passed, 1 failed (the Home
    test under "Known red, not of this work"); FanRust 2992 passed, 0
    failed; clippy clean in the files touched; `perf/expected_counts.txt`
    unchanged.

- P1 · <span style='color:lightgreen'>DONE</span> · **TB16: A `ChildPage` box keeps several pages, one shown, the others asleep.**
  TB3 as decided, with TB4. `Nav::show_child_page(box, key, make)` and
  `Nav::close_child_page(box, key)`; a page asleep hears `covered` and
  `show`; freed when memory is low, saved through `Restorable::save`.
  USER SEES: a tab picked again is as it was left: its scroll place,
  its caret, a text half typed.
  Check: tests that a page asleep gets no `frame`, keeps a field's
  text and a scroll place, hears `covered` and `show`, and comes back
  with its saved text after the engine freed it.
  - PLAN and DECIDED by Claude 2026-12-15, for the user's review (being
    built; TurboDot's `program.rs` and `page.rs`):
    1. Two calls (names Claude's).
       `host.nav.show_child_page(box, key, || ProjectPage::new(id))`
       shows the page kept under `key` in the box, or makes it with the
       closure when none is kept; the page shown before goes asleep.
       `host.nav.close_child_page(box, key)` frees the page kept under
       `key`, shown or asleep (its `left` first), and what the engine
       saved of it. The key is gogo's `ItemKey`, the key a `Tabs`'
       `repeat` gives a tab, so `Tab::Open(key)` names its page with no
       table between; `ItemKey` gets `From<i64>`, `From<&str>` and
       `From<String>` (`show_child_page(NAMES.content, "home", …)`).
       The closure is run when the request is carried out.
       `set_child_page` and `remove_child_page` stay "a box with one
       page": each frees every page the box keeps.
    2. A page asleep is out of draw order with its child pages: no
       `frame`, no `needs_frames`, no `after_layout`, no layout, no
       draw, no touch, no key. It hears what every live page hears
       (`paused`, `quitting`, `focus_lost`, `memory_low`,
       `language_changed`). Going asleep it hears `covered`, waking it
       hears `show`, each with its child pages; a page that wakes is
       laid out and drawn in that same frame.
    3. DIFFERENCE from the agreed proposal, which said a page asleep
       keeps "its caret": it keeps its scroll place and a text half
       typed, and lets go of the caret. Why: TurboDot's rule for a page
       another page covers ("a field holds the caret only on a page in
       view"): with a caret on a page nobody sees, an on-screen
       keyboard rises with no tap and typing goes into the hidden page.
       The field keeps what was typed.
    4. TB4, a child page in a box the file hides (`visibility=`):
       it gets no `Page::frame` call, is not asked `needs_frames`, and
       what moves in it asks for no frame; it hears `covered` when its
       box stops being drawn and `show` when it is drawn again. It
       STAYS laid out. Why: FanRust makes its brush dialog ahead, in a
       hidden box, so that its first open is fast
       (`MainScreenPage::make_brush_dialog`); with no layout while
       hidden that open would pay the dialog's first layout. The test
       for "hidden" is the one drawing uses (`Runtime::draw_run` of the
       box is `None`), read after the parent's layout of the frame; one
       `frame` call may still come in the frame the box hides. Read,
       not run: FanRust's three child pages write no `show` and no
       `covered`, and its brush dialog's `frame` works only while open.
    5. Memory low: after `App::memory_low` and each page's
       `memory_low`, the engine frees every page asleep: saved first
       through `Restorable::save` when its type is listed
       (`Program::restorable`), then its `left`, then freed.
       `show_child_page` for that key makes it again with
       `Restorable::restore`; with nothing saved, or `None` from
       `restore`, with the closure.
    6. Not in this step: pages a box keeps are not written by
       `Program::save_pages` (after a restart the page that holds the
       box opens its tabs again from the program's state); a page
       under a fullscreen page still runs its layout step each frame
       (`frame_pages`' first loop), as before.
    7. FOUND building it (TB15's rule was wrong): TB15 stopped a
       Tabs' key "under a page that takes every touch", and a child
       page is such a page, so Ctrl+W never reached the `Tabs` once the
       tab's page sat in a box under the strip. The rule moved from
       `Pages::key` to `Program::tabs_key`, which knows child pages:
       pages are asked topmost first, and the asking stops under a
       page of the BACK STACK that takes every touch.
  - BUILT 2026-12-15 (in the clone's tree, round `tb16` next): the
    plan above, in `crates/turbodot/src/program.rs`
    (`show_child_page`, `close_child_page`, `put_asleep`,
    `free_pages_asleep`, `tell_box_shown`, `tabs_key`, the fields
    `kept_key`, `is_asleep`, `is_box_hidden`, `sleeper_count`,
    `saved_asleep`) and `page.rs` (`Nav::show_child_page`,
    `Nav::close_child_page`). A program with no page asleep and no
    hidden box pays one compare a frame for all of it
    (`sleeper_count`), and one look at each child page's box.
    The tour's tabs page shows it: a box under the strip keeps a page
    a tab (`ui/note_page.gogo`, `ui/overview_page.gogo`, `NotePage`
    with its `Restorable`).
    Checks, in the tour (`examples/tour/src/lib.rs`):
    `a_tabs_page_is_as_it_was_left_when_its_tab_is_picked_again` (the
    typed text, the scroll place, two page types in one box, a closed
    tab's page gone), `a_page_asleep_freed_when_memory_is_short_comes_back_as_saved`,
    `a_page_asleep_gets_no_frame_and_asks_for_none` (ten frames with no
    call, `covered`, `paused`, `show`, `left`),
    `a_child_page_in_a_hidden_box_gets_no_frame` (TB4),
    `the_tab_keys_work_while_a_field_of_a_tabs_page_has_the_keyboard`
    (TB8's check). RED checks: with a page asleep left in draw order
    the asleep test fails; with `Program::tabs_key` off, two key tests
    fail. Tests of TurboDot, the notes and backdrop examples and
    Storvald: green but for the known Home test.
    Docs: COOKBOOK "How do I show a page a tab, and keep each as it
    was left?", the child-page recipe's line on a hidden box,
    REFERENCE "ChildPage" and "Tabs".
    BREAKS: a child page in a box that is not drawn gets no `frame`
    call and is not asked `needs_frames` (before: both ran), and hears
    `covered` and `show` as its box hides and shows (before: neither);
    `set_child_page` into a box frees every page the box keeps.
    NOT CHECKED: a phone (whether Android's memory warning reaches
    `Program::memory_low` with tabs asleep); FanRust's brush dialog by
    hand (its tests run in the round); Windows never raises
    `memory_low` as far as read.
  - Round `tb16` (2026-12-15): Storvald's workspace 2376 passed, 1
    failed (the known Home test); FanRust 2992 passed, 0 failed; clippy
    exit 0. FOUND by the round: `start_program` allocated 251 times in
    place of 248 (`perf/expected_counts.txt`): the three new lists by
    page's id were made at the first page. FIXED before the commit:
    each list is made when a page first needs it (`slot_of`, `is_set`),
    and the count is 248 again. That last change ran TurboDot's, the
    tour's, the notes', the backdrop's, Storvald's and the perf app's
    tests, not FanRust's: round `tb17` runs them with step 5, and both
    steps are pushed after it.
  - SHIPPED (2026-12-15): Storvald `72a6439` "Keep a page a tab in one
    ChildPage box", pushed with step 5 after round `tb17`.

- P1 · <span style='color:lightgreen'>DONE</span> · **TB17: Storvald's window shows Home and each open project as a tab.**
  Master plan MP7. A `Tabs` on top of Storvald's window, Home's tab
  first and never closed, a tab an open project, the content in one
  `ChildPage` box (TB16).
  USER SEES: Storvald's window with a tab strip on top; a project
  opened from Home gets a tab, and Home is a click away.
  Check: a test that opens two projects, picks each tab and closes
  one. How it looks is the user's eyes.
  - BUILT 2026-12-15, DECIDED by Claude where the plan was silent, for
    the user's review (in the clone's tree, round `tb17` next):
    1. A new first page, the window's (`crates/storvald/ui/shell_page.gogo`,
       `src/shell_page.rs`, `ShellPage`): a `Tabs` on top (`Tab home`
       written out, with no close button; a `repeat` of `Tab project`,
       each with its folder's name and a close button, in the order the
       projects were opened), and one `ChildPage content` box under it
       that keeps a page a tab (TB16). `storvald::program` opens on it;
       `program_on(HomePage::default(), …)` is Home alone, as the tests
       of Home have it.
    2. A project's page (`ui/project_page.gogo`, `ProjectPage`): its
       name, its folder's path, and one line that its files come next
       (master plan MP8). Nothing more yet.
    3. The open projects are in the program's state
       (`AppState::open_projects`, `open_project`, `close_project`).
       Home opens a project as before and then tells the window's page
       (`host.with_page::<ShellPage>(…show_project…)`), which picks the
       project's tab; Home says nothing under its menu then. Home alone
       still says "<name> is first among the recent projects."
       (`OPENED_NOTE`, reworded: its old second sentence, "Storvald
       cannot show a project yet", is no longer true).
    4. Master plan Q10, decided the small way for now: a project has
       ONE tab (opening an open project picks its tab; a tab's key is
       its folder's path), and open tabs do NOT come back at the next
       start (the recent projects do). Both are the user's to change.
    5. A picked tab has the color of the page under it: Home's sky
       under Home's tab, a project page's dark under a project's tab.
       No look blends (Storvald's rule in `look.gogo`).
    6. Home asleep under a project's tab: its stars stand still and the
       program asks for no frame (the "must" MP7 names).
    Checks: `crates/storvald/tests/shell.rs`:
    `the_window_opens_on_homes_tab_with_home_under_the_strip`,
    `an_opened_project_has_a_tab_and_each_tab_shows_its_page` (two
    projects, each tab picked, a project opened twice, the close
    button, Ctrl+W, Home never closes),
    `home_sleeps_under_a_projects_tab_and_is_as_it_was_when_picked_again`,
    and `the_window_is_drawn_with_its_tabs` (ignored unless asked: it
    needs a GPU; run once here on Vulkan, green; Claude looked at its
    two pictures, `target/pictures/shell_project.png` and
    `shell_home.png`: the strip, the tabs' names and close signs, the
    picked tab's color, Home's stars under the strip).
    `tests/allocations_home.rs` now runs the window as it opens: a
    frame of Home under the strip allocates nothing. RED check: with a
    project's tab made to show Home, two of the three tests fail.
    NOT CHECKED: the real window by hand (the user's eyes): the mouse
    over a tab, the strip with many projects, the looks.
  - SHIPPED (2026-12-15): Storvald `ba70d1b` "Show Home and open
    projects as tabs in Storvald's window". Round `tb17` (it ran step 4
    and step 5): Storvald's workspace 2379 passed, 1 failed (the known
    Home test); FanRust 2992 passed, 0 failed; clippy exit 0;
    `perf/expected_counts.txt` unchanged.

## Open questions for the user

1. Which design (TB1): the recipe now and a shipped widget later, as
   proposed, or a `Tabs` kind?
2. A hidden project tab (TB3): dropped and made again (no cost, view
   state saved by code), or kept alive (instant, costs memory)?
3. Tabs that do not fit (TB7): scroll, shrink, or a "more" menu?
4. Home: fixed leftmost and never closed, as written here. May projects
   be reordered by drag in the first version (TB10)?
5. Will a project's tab hold tabs of its own later (one a file, as in
   VS Code)? Two levels of tabs is the second copy that makes the
   shipped widget (Design C) worth building at once.
6. Should the strip sit in the window's title bar, as in VS Code? That
   is window work in TurboDot (a title bar the program draws), not in
   this file.

## Verified clean

Read and found to do what tabs need, with no change: a `Button` inside
a List's row takes its own presses; `set_items` keeps a kept key's row
and its selection; `remove_child_page` and a second `set_child_page`
into one box free the page that was there, after its `left`; a child
page in a gone or hidden box is not drawn and takes no touch.
