<!-- Made of docs/cards by tests/word_docs_copy.rs: change a card, then run it with STORVALD_WRITE_WORDS=1. -->

<!-- line AdBanner -->
The box an ad banner sits on. The program's ad service says how big the
banner is, and draws it over the box; what the file writes inside shows
while no ad is loaded.

```gogo
View home {
    Column width=fill, valign=top {
        AdBanner adRow width=fill {
            Row plate width=fill, height=fill, background=#3A3320 {
                Label text="Free version, with ads.", width=fill, padding=8
                Button buyAdFree text="Buy ad-free"
            }
            when ad_loaded plate.visibility = gone
        }
        Label title text="Notes", font_size=24
    }
}
```

- **Width** is yours: `width=fill` or a number asks for a banner that
  wide. With no width the box is the standard banner (320 dp wide on a
  phone).
- **Height** is the ad's: the ad service says how tall a banner is for
  the box's width, before any ad loads. Writing a height is an error
  (G7022). The box is never taller than its banner: in a seat or a Row
  that would stretch it, it stays at the top with the banner's height.
- **No ads, no room.** While the program shows no ads (the user bought
  the ad-free version, the platform has no ad service, the program was
  built without ads) the box takes no room and draws nothing. Here the
  title then sits at the top.
- **`when ad_loaded`** in the box's block applies while an ad is loaded.
  The banner is drawn over the box, so hide what you show meanwhile.
- **`visibility=space_only`** on the box keeps its room and shows
  neither banner nor content: for a page that waits before its first
  ad.
- The banner does not slide or fade with a page. It is hidden while a
  page is on its way in or out, and while another page is open above
  this one.

In a page shown here, with no program behind it, the box takes no room.

<!-- line Arc -->
A ring SEGMENT drawn in the box — the radial cousin of `Circle`'s ring.
The radius self-derives from the box (min side / 2); `thickness=` strokes
inward from the rim (`width=` stays the sizing key). Angles are degrees on
the compass: 0° = up, clockwise positive; defaults `from=0, sweep=360`
draw a full ring.

```gogo
Arc gauge 48x48, from=-90, sweep=180, thickness=3, color=red
```

Inside a widget, an arc slot's default content is typically a bare full
ring — the slot's WEDGE (`automatic=arc(from=..., sweep=...) by $value in $min..$max`)
does the revealing, so the aperture is written once, as the kind's config.
The wedge counts its angles as the `Arc` does: a ring drawn over exactly
the knob's range takes the same `from=` and `sweep=`.

<!-- line Button -->
Press / toggle. `activate` is the button's trigger gesture — a completed
tap (slide-off clears, slide-back re-arms) or Enter/Space while focused.
It reaches code as an `Activate` event; the handler it names is the
button's own name (`okButton`) unless `on:activate=` names another.
`toggle=true` gives it an on/off value: it holds `selected` while ON and
fires `change(bool)`.
Content minimums derive from free children, positive margins included
(an exact size clamps; a negative margin takes that much off the child's
claim, never below zero).
`wrap=true` folds the Button's own text where its width binds it, as on
a Label, and the Button grows as tall as its lines.

```gogo
style ToolButton min_height=36 {
    when held background=white/0.13
    when selected background=accent    // toggle=true holds it while ON
}
Row spacing=10 {
    Button okButton .ToolButton text="OK"
    Button paintButton .ToolButton text="Paint", toggle=true
    Button colorButton .ToolButton min_width=44 {
        Rectangle swatch color=#EB6428, margin=8
    }
}
```

<!-- line Check -->
Independent on/off — never joins an exclusive group (inside `choice`,
use `Radio`). Holds `selected` while ON; `change(bool)` fires once per
flip a tap or a key makes. A write from code flips it and reports nothing.
Its text takes `wrap=true`, in the width the box leaves.

```gogo
Check gridToggle text="Show grid", selected=true, on:change=gridChanged
// `on:change=gridChanged` gives `Handler::GridChanged(bool)`: the new side
```

A named Check on a page needs no `on:` line: `Check gridToggle text="Show grid"` gives `Handler::GridToggle(bool)`, called once a flip with the new side. With `on:change=` or `on:activate=` written, its name is no handler.

With no body of its own a Check is drawn by gogo: a box edged in its text color, filled with the theme's accent and a white check mark once on.

A task in Markdown on a Label or a Document (`- [ ] buy milk`) is a Check too, in its line. The page's `theme { Check … }` styles it as every Check, and a text theme's `task .TaskCheck` gives its tasks a style of their own. Its tap reaches the Label's or the Document's `on:task_toggle=`, not its own `change`; a tap on the task's words ticks it too.

<!-- line ChildPage -->
An empty box the program's code sets another page into: a child page.
The box says where that page goes, which page it is, and what this page
hears from it.

```gogo
View home {
    ChildPage welcome page="welcome.gogo", width=fill, height=fill,
        on:start_pressed=StartPressed
    Row bar valign=bottom, padding=16, spacing=8 {
        Button paint text="Paint"
        Button open text="Open"
    }
}
```

- **Where it shows.** The child page fills the box and is drawn at the
  box's place in the file: here the bar, written after the box, stays
  on top of it. A press on the bar is the bar's; a press beside it is
  the child page's.
- **`page=`** names the child page's file, in quotes: a page of the
  same folder. Code that sets a page of another file into the box does
  not compile. Leave `page=` out and the box takes any page.
- **`on:<signal>=<Handler>`** wires a signal of the child page to a
  handler of this page. The child page's file declares its signals in
  its `page` block: `page { signal start_pressed  View root { … } }`.
- **Empty until set.** The page's code sets the child page when it
  wants it and removes it when it is done. Until then the box draws
  nothing, takes no touch, and nothing of the child page is made.
- **`open_pages_inside=true`** keeps the pages that the child page opens
  in the box as well, so a title bar or a strip of tabs beside the box
  stays in reach. Without it they cover the whole window.
- **`visibility=gone`** or `space_only` on the box hides the child page
  with it.
- The box holds no nodes of its own (G7023).

In a page shown here, with no program behind it, the box is empty.

<!-- line Circle -->
Discs and rings — the radius self-derives from the box (min of the two
axes). Blank until told: `color=` fills, `border_color=` +
`border_thickness=` stroke a ring.

```gogo
Circle dot color=accent, width=12, height=12
Circle ring border_color=accent, border_thickness=1.5, width=50, height=50
```

<!-- line Column -->
Stacking on y. Children TOUCH unless the file says so: `spacing=`
separates every child (default 0 — no gap you didn't write); `gap` adds
space at one spot.

```gogo
Column spacing=4 {
    Label text="Size", font_size=14
    Slider sizeSlider min=1, max=300, value=80
}
```

<!-- line Divider -->
A thin line between the boxes of a `Row`, a `Column` or a `Toolbar`. Its stack says which way it runs: down in a Row and a Toolbar, across in a Column. It is as long as the stack is across, unless `height=` (in a Row) or `width=` (in a Column) says less.

```gogo
Column width=200, spacing=8 {
    Label title text="Brushes"
    Divider
    Label hint text="Pick one"
    Divider thickness=2, color=accent, width=80
}
```

It has the same weight everywhere on the page, on every screen: its thickness is a whole number of pixels. A `Rectangle` one unit high may be one pixel or two, by where it lands.

A Divider in any other box doesn't build (G7030). Placed by its margins over other boxes, a line is a `Rectangle`.

<!-- line Dock, line Pane -->
Panes a person arranges: they drag a pane by its tab to another place,
move the bars between panes and pick their tabs. The file says where the
panes are at the start.

```gogo
View page {
    Dock work width=fill, height=fill {
        template Tab $title="" {
            Label title text=$title, padding=8
            when selected background=#2C2F38
        }
        layout Row {
            Pane files title="Files", width=260, min_width=160 {
                Label one text="The files"
            }
            Tabs editors {
                Pane readme title="readme.md" { Label two text="Read me" }
                Pane plan title="plan.md" { Label three text="The plan" }
            }
            Column width=320 {
                Pane outline title="Outline" { Label four text="Outline" }
                Pane problems title="Problems", height=200 {
                    Label five text="No problems"
                }
            }
        }
    }
}
```

- `layout Row` puts panes side by side, `layout Column` one over the
  other; a `Row` or a `Column` inside splits a place again.
- A `Tabs` is one place for many panes. It may hold a `repeat … by` that
  makes one `Pane` an item, and an `empty { }` for when none is left.
- A size is a number, or `fill` (also with no size): `width=` in a `Row`,
  `height=` in a `Column`. `min_width=` says how small a pane goes; 40
  with none.
- The bars are there by themselves. `template Splitter color=…` and
  `template Tabs height=…` say how the bars and the strips look.
- A pane dropped on a strip goes between two tabs, in the middle of a
  place behind a tab there, near its side into half of it, at the Dock's
  edge beside everything. Escape puts it back.
- The build writes the panes as an enum: `Dock work` gives `WorkPane`,
  with `WorkPane::Files`. `on:change=` and `on:close=` carry it.
- The pane in use is the picked pane of the group pressed last:
  `host.ui.picked_tab(NAMES.work)` gives it. `on:change=` comes each time
  it is another: a tab picked, a press in another group's pane or on its
  picked tab.
- `host.ui.set_visible(NAMES.files, false)` hides a pane with its tab and
  its place; `true` puts it back. `visibility=gone` on its line hides it
  at the start.
- In a widget, each copy has its own panes and layout. The enum has the
  widget's name in front: `FrameWorkPane` for `Dock work` in `widget
  Frame`.
- `host.ui.save_layout()` gives the layout the person made;
  `host.ui.restore_layout(&saved)` puts it back,
  `host.ui.reset_layout()` goes back to the file's.

<!-- line Document -->
A long text that code writes, shown a block at a time: a Markdown file, a log, an AI's reply that grows a few words at a time. Only the blocks near its view are laid out, so a file of megabytes shows its first lines at the next frame. Code writes its text with `set_markdown`, `set_text` (a block a line) or `append_markdown` (words added to the end); its text theme gives each part its look. A long file is read into blocks on another thread: `text_reader` gives what that thread needs, and `set_read_text` shows what it read.

```gogo
Document notes width=fill, height=fill, padding=12, on:run_activate=linkPressed {
    Label title text="Changes", font_size=24
}
```

It scrolls itself, as a List does: never put it in a `Scroll`. With `height=hug, max_height=…` it is as tall as its words, to the cap, then it scrolls: a short text that may run long, such as an error the reader may copy. Nodes written inside it stack above its text and scroll with it. The reader selects its words with the mouse (a drag, a double or triple click) or a held finger, and copies them with Ctrl+C; the arrows, Page Up, Page Down, Home and End scroll it while it has the keyboard; code reads the selection with `selected_source` (as written) and `selected_words` (as copied), hears each change of it with `on:select=`, reads where a click put it with `selection_start`, and selects a part of the text and brings it into view with `select_places`. A press on a link reaches `on:run_activate=` first, then TurboDot opens its address if it is a web page's or a mail's; the mouse shows the system's hand over a link's words. A task (`- [ ] buy milk`) shows as a `Check`; with `on:task_toggle=` the reader ticks it with a tap on the Check or on the task's words, and code writes the tick into its text (`TaskToggle::write_into`). `selection_color=` paints the selection; code highlights places, every place a search found, with `highlight_places`, over `highlight_color=`; `bars=` takes a Scroll's words; `line_numbers=true` shows each line of a plain text with its number at its left, a code view's margin; `scroll_past_end=true` lets the text scroll on until its last line is at the top of the view, as a code editor's does. With `editable=true` a plain text or a file of code is typed in, with a code editor's keys (many carets, undo, lines moved with Alt and the arrows; the bracket that belongs to the one at the caret gets a frame, and `caret_line_color=` marks the line the caret is on): `on:edit=` hears each change, `on:change=` that the keyboard left a text that changed, `source_of` has the text, and code changes it beside the person with `edit_text`, `undo` and `redo`.

<!-- line DropDown -->
One of several in the room of one: a `choice` that shows the row picked,
and opens the list of all of them on a press.

```gogo
View page {
    DropDown paper value=a4, halign=left, valign=top, on:change=PaperPicked {
        Radio a3 text="A3"
        Radio a4 text="A4"
        Radio letter text="Letter"
        Divider
        Radio custom text="Custom size…"
    }
}
```

- **Everything is a `choice`'s**: the name names the enum
  (`Handler::PaperPicked(Paper::Letter)`), `value=` picks the start, and
  code picks with `rt.pick(NAMES.paper, Paper::Letter)`. A `choice` that
  got too long for its row becomes one by its first word.
- **A row is its words**: a `Radio` with `text=`, no body. The box is as
  wide as the widest one, so a pick moves nothing beside it.
- **Closed**, Up, Down, Home, End and letters pick. **Open**, they go from
  row to row, Enter picks and Escape leaves the pick as it was.
- A list longer than the page scrolls, and opens at the row picked.

Rows from code are a `repeat`, each with its own handler:

```gogo
View page {
    DropDown printers {
        repeat rows by $item.name {
            Radio text=$item.name, selected=$item.is_picked, on:activate=PrinterPicked
        }
    }
}
```

<!-- line Flow -->
Wrap-to-next-line: children flow like words in a paragraph. `spacing=`
covers both directions (default 0 — no gap you didn't write);
`orientation=vertical` flows in columns.

```gogo
Flow spacing=6 {
    Button tag1 text="red"
    Button tag2 text="green"
    Button tag3 text="blue"    // wraps when the row runs out of width
}
```

<!-- line Gradient -->
Generated gradient fills. `stops=` is required (one color is a
`Rectangle`); `fill=linear|radial|conic`; `@position` pins a stop,
`/opacity` is allowed; `angle=` aims linear fills (CSS compass: 0 = to
top, 90 = to right). Size the box — a Gradient has no natural size.

```gogo
Gradient fade fill=linear, angle=90, stops=[white@0, blue/0.5@0.24, accent@1],
    height=40, width=100
```

```gogo
Gradient flash fill=radial, stops=[#FFFFFF6B@0, #FFFFFF6B@0.94, #FFFFFF6B/0@1],
    width=100, height=40
```

<!-- line Grid -->
Shared tracks and spans — `cols=` is the signature every row is checked
against. Rows either spell structure (`row { }` blocks) or bind by name
(`areas=`); one Grid uses one form.

```gogo
Grid cols=[20, fill, 30] {
    row height=30 {
        Panel background=green
        Panel background=purple
        Panel background=yellow
    }
    row {
        Label text="hello"
    }
    row {
        Label text="world"
    }
}
```

```gogo
Grid cols=[200, fill], height=fill,
    areas = ["header header : 50",
            "sidebar body : fill",
            "footer footer : 80"] {
    Panel header background=red
    Panel sidebar background=blue
    Panel body background=green
    Panel footer background=purple
}
```

<!-- line Image -->
Bitmaps: the picture scales to fit the box (Uniform), centered. It gives
the box no minimum size unless the file asks: `width=hug` / `height=hug`
is the picture's own size, `aspect=natural` follows its shape, and a bare
Image (no size word) in a `Column` takes the Column's width and the
height the picture's shape gives there. `source=` names the picture
file, scheme first: `res://path` is an asset embedded at build time; an
`.svg` is drawn at the size the box shows it, sharp at any size (see
`source=`). A
picture the program's code makes goes in a `Surface draw=picture`, not
in an Image — see the `Surface` card.

```gogo
Image logo source="res://icon.svg", width=44, height=44
```

`loading=lazy` asks the host program to decode the picture off the frame,
starting at its first draw; the node shows empty until the pixels land.
gogo decodes nothing itself: the word is kept on the node for the host to
read. For image-heavy catalogs; default is `eager`.

<!-- line Input -->
Text entry of one line, or of many (`multiline=true`), with `placeholder_text=` for the hint and
`max_length=` for a limit (code may write it: typing, a paste and the phone keyboard stop at the last number written). `padding=` insets the text
within the field's box (WPF TextBox Padding, verbatim). Each keystroke
that changes the text fires `edit` (the live stream; a letter typed into
a full field changes nothing and fires nothing); Enter or focus loss commits and fires
`change(String)` — once per genuine change. With `on:key=` the field also raises `key` at every Enter, after a `change`, so Enter can act again on the same text (find the next match); the event's `mods` tell Shift+Enter apart. It raises `key` too for the keys the field does not use (Up, Down, Page Up, Page Down), which then stay in the field instead of moving the keyboard to the nearest box. `unused_keys_to=results` sends those keys to the List or Tree `results` instead: they pick its rows, scrolled into view, while the field keeps the keyboard and its typing, so a search field picks in the list it sorts out. A text written from code
(`Runtime::set_text`) shows and fires nothing at the write. The field's
plate takes the box words of a Panel: `background=`, a border,
`border_dash=`, `corner_radius=` and the four corner radii.

Ctrl+Z undoes what was typed a word at a time and Ctrl+Y brings it again; Ctrl with an arrow, Backspace or Delete goes by words. Letters being composed (Japanese, an accent typed before its letter) show at once, with a line under them.

With `multiline=true` the text has many lines and folds at the field's width. The field is as tall as its text (`height=hug`, the default) up to its `max_height=`, or has a height of its own (`height=fill`, a number); text taller than the field scrolls inside it. Enter starts a line and Ctrl+Enter commits; with `commit_on_enter=true` Enter commits and Shift+Enter starts a line. Up, Down, Home, End and the page keys go from line to line; with `on:key=` the field raises `key` for Up on the first line and Down on the last.

```gogo
Input nameInput placeholder_text="Painting name", width=fill
// a Change event carries the committed text (handler: `nameInput`);
// Edit events carry the text per keystroke that changes it, only when you need it
```

```gogo
Input prompt multiline=true, max_height=200, commit_on_enter=true,
    placeholder_text="What shall we make?", width=fill
// grows with its text to 200, then scrolls; Enter commits, Shift+Enter starts a line
```

<!-- line Label -->
Display text. A Label with no `font_size=` takes the nearest one above it
(a `theme font_size=` line in an ancestor's body, or the `font_size=` of
a Button it sits in), else the `theme { font_size = … }` default, else
15. `padding=` insets the text within the label's box (a list row
breathes without a wrapper); `background=` and a border draw a plate
behind the text, as on any box.

```gogo
Label title text="Brush size", font_size=18, font_color=text
Label row text="Round brush", font_size=15, padding=8
```

`bold=true` and `italic=true` turn the Label's whole text. A variable font file brings its own bold, with wider letters; any other font is drawn bold in the room its regular letters take. A Label a `when` turns bold keeps the room of its bold text, so the flip moves nothing; with `wrap=true` its lines end where the bold text ends them in both looks, so no word changes line.

```gogo
Label picked text="Files", bold=true
Label tab text="Notes" {
    when selected bold=true
}
```

A Label shows rich text too. `text=rich"…"` reads Markdown's marks: `**bold**`, `*italic*`, and `[words](name)` with a `Run` child that gives the words a look, a press or an address. Code writes Markdown on any Label with `set_markdown`, each part in the Label's `text_theme`. A long text belongs on a `Document`, which lays out only what is in view and lets the reader select and copy.

```gogo
Label saved wrap=true, width=fill, text=rich"Saved to **notes.md**. [Open it](open)" {
    Run open font_color=#2060FF, underline=true, on:activate=openNotes
}
```

<!-- line Layers -->
The depth container: children stack in z, each placed with
`halign`/`valign` + margins. Sized to its biggest child;
input-transparent by default. `padding=` (or `padding_left=` and its
three siblings) insets every child's placement (and grows the minimum)
— inner air with no `Panel` wrapper. A `background=` or a border draws
behind the children here too, as on any box.

```gogo
Layers padding_left=10, padding_right=10 {
    Image photo source="res://icon.svg"
    Label caption text="on top", halign=center, valign=bottom, font_size=13
}
```

<!-- line List -->
Selection over repeated items — the one control that owns "which one is
chosen". Its body: statics, the required `empty` view, and exactly ONE
`repeat` whose row root is a `ListItem` — arranged by the optional
`layout` panel (no block = a vertical column, `spacing=` like a Column's)
inside the List's own scroll viewport.

```gogo
style TaskLook padding=8 {
    when selected background=accent
    when held opacity=0.7
}
List picker select=many, spacing=4 {
    Label text="Today"
    empty { Layers { Label text="Nothing due today" } }
    repeat tasks by $item.id {
        ListItem .TaskLook { Label text=$item.title }
    }
}
```

The same surface arranges any way the `layout` panel says — an inventory
bag wrapping into a grid:

```gogo
List bag select=one {
    Label text="Inventory"
    empty { Label text="your bag is empty" }
    layout Flow spacing=6 {
        repeat loot by $item.id {
            ListItem padding=6 {
                Column spacing=2 {
                    Rectangle 48x48
                    Label text=$item.name
                }
            }
        }
    }
}
```

- **It scrolls itself** (WP feel: touch pan, fling, spring edges; with a mouse,
  the wheel and a drag of the scroll bar). The
  List's box is the VIEWPORT: unplaced, it takes the space its parent
  offers; `height=` pins it. Statics scroll with the
  rows, and the keyboard cursor stays in view. No `Scroll` wrapper — ever.
  The bar lies over the rows and comes and goes; `bars=never|always|reserve`
  says otherwise (D138 — the same word `Scroll` takes; `never` is the
  handheld look, the axis still pans). The axis itself is the layout's — `allow=` is Scroll vocabulary.
- **`layout` picks the items panel** (D128): `layout Row|Flow|Tiles { repeat
  ... }` — strips (horizontal pan, left/right cursor, `width=hug` +
  `max_width=`), wrap galleries and tile grids (vertical scroll, geometric
  2D arrows). No block = today's vertical column. Panel props live on the
  block (`layout Flow spacing=8` — row spacing, separate from the statics').
  See the `layout` keyword card.
- **`empty` lives on the List body** (D128): the zero-items view, REQUIRED
  (G9016) — shown beside the statics while no items are present, hidden
  when data arrives. Free placement inside (`Layers` for centered art).
  A List's repeat carries no inner `empty`.
- **Fixed content sizes the box; rows never do** (D127). Statics and the
  `empty` block count into the List's minimum like any authored content —
  a bare list in a centered menu shows its header and "none yet" text out
  of the box. The ROWS stay the viewport's business: in a hug parent they
  starve — provable cases warn at build time (G9015: `valign=`-anchored
  Column chains, `Scroll` pages); for the rest nothing warns at run time,
  and a host can ask `gogo_ui::layout::starved` which Lists got less than
  a row's worth of room.
- **`height=hug` sizes the box to the items** — the menu-sized list.
  `height=hug` flips the List's minimum to its whole content's, so the
  menu grows with its items; the explicit trade: a bare hug List does not
  scroll — content past the screen overflows.
- **`max_height=` bounds the hug** — `height=hug, max_height=400`: the box
  follows the items UP TO 400 epx, then stops and the internal scroll
  takes over. The centered-menu arc in one line: grows while there's room,
  scrolls when there isn't (WPF's `MaxHeight` answer — infinite-measure
  parents give a list no bound of its own, there either).
- **`ListItem` is the row root, always.** It is the unit selection
  (`selected`), the focus cursor and taps attach to — and a drawn box like
  `Panel` (`background=`/`padding=`), so the row's looks live ON it:
  `when selected` for selection, `when held` for press feedback (legal
  here, like on buttons), `when focused` for the keyboard cursor.
  Multi-part rows lay out with a `Row`/`Column` inside.
- **A bare list looks like a list.** Unstyled rows show selection, the
  cursor and the press out of the box — a white fill at 30% for the
  selection, a half-strength shade while held (it clears when the finger
  slides off the row), and a faint echo for the cursor that draws only
  when the KEYBOARD moved it — a tap parks the cursor silently (see the
  ListItem card). Your `when selected` / `when focused` / `when held`
  replaces that state's default entirely, per state.
- `select=` — `one` (default), `many`, or `off` (activation/focus only —
  menus).
- **A tap selects AND activates** — every completed tap on a row, and
  Enter or Space on the focused row, gives an `Activate` event whose node
  is the row; `Runtime::item_key(&page, ev.node)` is its key. Selection
  is the mode's business — `one` selects (tapping the selected item never
  deselects; code clears it with `Runtime::set_selected` and no keys),
  `many` toggles, `off` nothing. When the selection actually changed, a
  `Change` event on the List comes first (`on:change=` on the List line
  names its handler; `on:activate=` on the List line names one handler
  for every row, and a `ListItem` line may name its own). A
  `Button` inside a row takes its own presses — tapping it fires the
  button, not the row.
- **The selection** is read and written from code as a list of keys:
  `Runtime::selected_keys` reads it (empty = none, at most one key under
  `one`) and `Runtime::set_selected` writes it. Selected keys with no
  present item are **inert** — they render nothing, error nothing, and read
  back until the item arrives (select-then-load) or you reassign. Invalid
  writes are refused whole (G9104); the last good selection stays.
- **A screen reader** hears each row's words, its place among all the rows
  ("3 of 40"), and whether it is selected. See the Accessibility card.

Items arrive through the repeat's node, as always:
`rt.set_items(&mut page, tasks, &items)` — reconcile keeps selection by key
across reorders and edits. A hot reload carries the rows and the
selection.

<!-- line ListItem -->
A `List` row's root — the selectable, focusable, tappable unit, spelled by
you (WPF generates its ListBoxItem behind your back; gogo never inserts
wrappers). Required as the row template's root, legal nowhere else.

```gogo
style RowLook padding=8 {
    when selected background=accent
    when held opacity=0.7
}
List picker {
    empty { Label text="nothing yet" }
    repeat tasks by $item.id {
        ListItem .RowLook {
            Row spacing=8 {
                Label text=$item.title
                Button text="ok"
            }
        }
    }
}
```

- **The row's states live here.** The List flips `selected` on it
  (selection) and `held` while a press holds it (WP press feedback — legal
  on rows like on buttons); focus is the keyboard cursor
  (`when focused` styles it).
- **Default looks, out of the box** (D122): an unstyled row still SHOWS
  selection, the cursor and the press — `selected` fills the row with a
  selection color, `focused` with a quarter-strength echo, `held` with a
  half-strength fill while the press is held (an unselected row shades up, a
  selected one dims — `held` outranks `selected`). Same doctrine as
  a Button's default plate: the default is the base look, `when` overrides it —
  your `when selected` (or `when focused`/`when held`) replaces that
  state's default entirely, per state. `hovered` stays opt-in. Under
  `select=off` the selected default is skipped (no selection to show);
  menus still flash on press.
- **The press shade mirrors "release here would tap"**: it clears the
  moment the pointer slides off the row (or a pan takes over) and returns
  if it slides back — a release anywhere off the row leaves no residue.
- **The cursor echo obeys focus-visible**: it draws only while the
  KEYBOARD last moved the cursor. A tap moves focus to the row
  silently — no shade survives a press-and-wander. (Your authored
  `when focused` follows the same rule: after a tap it stays off until
  a key is pressed.)
- **A drawn box like `Panel`**: `background=`, `padding=`, `corner_radius=`,
  `border_color=`/`border_thickness=` — blank until told. One child fills
  it; multi-part rows lay out with a `Row`/`Column` inside.
- **One tap surface.** The row claims taps wherever the finger lands;
  interactive children (the `Button` above) take their own presses first —
  tapping the button fires the button, not the row.
- **Where a row sits is the List's to say.** `valign=`, `aspect=`,
  `overlay=` and the margins are build errors on a ListItem; a row takes
  `halign=`, `width=`, `max_width=` and `max_height=`.
- Names inside are per-item local; an event from inside the row carries
  the node it happened on, and `Runtime::item_key(&page, ev.node)` gives
  the row's key.

<!-- line Menu, line MenuItem -->
What a right click opens, at the mouse. Written inside what it belongs
to, so each kind of row has its own.

```gogo
View page {
    Tree files width=240, height=fill {
        Menu {
            MenuItem text="New file", on:activate=NewFile
        }
        template TreeItem for_type=folder, $title="" {
            Label text=$title, height=24
            Menu {
                MenuItem text="New file here", on:activate=NewFileIn
            }
        }
        template TreeItem for_type=file, $title="" {
            Label text=$title, height=24
            Menu {
                MenuItem text="Rename", keys=F2, on:activate=RenameFile
                Divider
                MenuItem text="Delete", keys=Delete, on:activate=DeleteFile
            }
        }
        empty { Label text="No files" }
        repeat rows by $item.path {
            TreeItem type=$item.type, leaf=true, title=$item.title
        }
    }
}
```

- **The innermost Menu opens**: a right click on a file's row opens the
  file's, on a folder's row the folder's, and beside the rows the Tree's
  own. A finger held still does the same, and the keyboard's menu key
  and Shift+F10 open the one of what has the keyboard.
- **The handler gets the row's key**: `RenameFile` above is
  `Handler::RenameFile(ItemKey)`, `NewFile` is `Handler::NewFile`.
- **`keys=`** stands at the right of the words, and works on the row
  with the menu closed: F2 renames, Delete deletes. Never while a text
  is typed in.
- A press beside it or Escape closes it. Up, Down and Enter pick.
- The node it was opened on gets a line around it, or the look of your
  own `when menu_opened`. What is selected stays selected.

It holds `MenuItem`s, `Divider`s and a `repeat` of `MenuItem`s. What
opens beside a control on a tap is a `Popup`.

<!-- line Panel -->
A styled box + padding — blank canvas until told (no theme gray leaks).
`background=`, `corner_radius=`, `border_color=`/`border_thickness=`,
`padding=` are its vocabulary.

```gogo
Panel card background=#27282C, corner_radius=6, padding=12 {
    Label text="content with breathing room", font_size=14
}
```

At a FILE's root, `Panel` announces a COMPONENT: the root IS the box (a
toast banner, a progress track), with no wrapper around it. Screens open
with `View` instead.

<!-- line Popup -->
What a control opens beside itself: a menu, a strip of choices, a hint.
Written inside the node it belongs to, drawn above the whole page.

```gogo
View page {
    Check more width=60, height=50 {
        Label text="More"
        Popup menu side=top, align=end, visibility=gone {
            Column background=#2C2F38, padding=6, spacing=4 {
                Button about text="About"
                Button help text="Help"
            }
        }
        when selected menu.visibility = visible
    }
}
```

- **`side=`** is required: `top`, `bottom`, `left` or `right` of the
  parent's rectangle. **`align=`** is where along that side: `start`,
  `center` (when unwritten) or `end`.
- It is as big as what it holds, and is moved back inside the page when
  it would reach past an edge.
- It shows and hides with `visibility=`. Here the Check shows it while
  it is checked: a tap opens the menu, the next tap closes it.
- A finger on it goes to what it holds; a finger beside it goes to the
  page, and the Popup stays open.
- Back closes the topmost Popup before it leaves the page.
- It is no part of its parent's look or size.

A dialog is a page, not a Popup: any page can open it, and it blocks
what is under it.

<!-- line Radio -->
One-of-N inside a `choice { }` scope — every Radio in the scope joins one
exclusive group and renders radio visuals. The NAME is a variant of the
choice's enum (`Size::Large`), the pick its handler carries;
the picked Radio holds `selected`. `on:change` lives on the GROUP — a
Radio refuses it (the value is "which one", not on/off).

```gogo
Column sizePick spacing=4 {
    choice size value=medium {
        Radio small  text="Small"
        Radio medium text="Medium"
        Radio large  text="Large"
    }
}
// the Change event comes from the picked Radio, names the handler `size`
// and carries that Radio's place: Handler::Size(Size::Large)
```

<!-- line Rectangle -->
One cheap solid fill — guaranteed to stay a plain color quad; it takes
`corner_radius=` and a border (`border_color=`, `border_thickness=`) too.
A fade is a `Gradient`; a box with padding is a `Panel`.

```gogo
Rectangle swatch color=#EB6428, width=24, height=24
```

<!-- line Row -->
Stacking on x. Children TOUCH unless the file says so: `spacing=`
separates every child (default 0 — no gap you didn't write); `gap` adds
space at one spot.

```gogo
Row spacing=10 {
    Button paintButton text="Paint", min_height=36
    gap fill
    Button undoButton text="Undo", min_height=36
}
```

<!-- line Run -->
Part of a Label's sentence (`text=rich"…"`): `[words](name)` gives the words the look of the `Run` named `name`. A Run takes no room and draws nothing of its own. It holds a look (`font=`, `font_size=`, `font_color=`, `background=`, `bold=`, `italic=`, `underline=`), the states `hovered` and `held`, a press (`on:activate=`) and an address (`url=`), which TurboDot opens in the system's browser after the handler, unless the handler calls `event.prevent_default()`.

```gogo
Label tip wrap=true, width=fill, text=rich"Read the [guide](guide) first." {
    Run guide font_color=#2060FF, underline=true,
        url="https://example.com/guide" {
        when hovered { font_color=#4080FF }
    }
}
```

A press counts on the words' letters, on every line they wrap to; a finger also counts a little above and below them. A recolor on hover lays nothing out. A `when` that turns the words bold (`when hovered { bold=true }`) moves no word after them: each of the Run's words keeps the room of its bold letters, bold or not.

<!-- line Scroll -->
Touch-pannable scrolling (a pan cancels the child's press). One child; size the Scroll, let the content grow. With no `allow=` a Scroll pans down only: its width is a box's width like any other, and a `hug` height fits the content, so nothing is left to scroll. `allow=vertical|horizontal|both` names the pan axes outright (listed axes scroll, the rest are off): a strip that pans sideways is `allow=horizontal`. A menu hugs its width and pans down:

```gogo
Scroll height=100, width=hug {
    Column spacing=8 {
        Label text="a long list..."
        // ...
    }
}
```

On an axis that does not pan, sideways by default, the content is held to the Scroll: a `fill` column is the Scroll's width, wrap text wraps there, and one line too long to wrap is cut at the edge on its own instead of widening every row with it.

`bars=auto|never|always|reserve` says when the scroll bar shows — `auto` (default) over the content, coming and going with the mouse and the scroll; `never` hides it but the axis still pans (the handheld look); `reserve` comes and goes beside the content, in room held for it; `always` is always there. The mouse drags a bar; a finger drags the content.

A capped hug axis scrolls PAST its cap: `height=hug, max_height=300` follows the content up to 300 epx, then the axis scrolls — the `List` doctrine, on Scroll. The Scroll's own minimum stops at the cap, so it works under containers too:

```gogo
Scroll menu width=hug, height=hug, max_height=300, bars=never {
    Column spacing=4 {
        Button newGame text="New Game"
        Button cont text="Continue"
    }
}
```

<!-- line Slider -->
Value drag (horizontal). `min=`/`max=`/`value=` set the range and the
start; `step=` snaps. `held` holds while the thumb is dragged (the drag IS
the press — style it like a button's). Each drag tick fires `edit` (the
live stream); release commits and fires `change` — once, only if the value
genuinely differs. Arrow-key steps are complete gestures and commit
directly (`change` per step). `on:press=` / `on:release=` bracket the drag
when you need the gesture itself.

```gogo
style Scrubby { when held scale=1.02 }
Slider sizeSlider .Scrubby min=1, max=300, value=80, width=fill,
    on:change=sizeChanged
// `on:change=sizeChanged` gives `Handler::SizeChanged(f32)`, the committed
// value; `on:edit=` is the live stream, only when you need it
```

<!-- line Splitter -->
The bar between two panes of a Row or a Column. Drag it to give one pane
more room and the other less.

```gogo
View page {
    Row width=fill, height=fill {
        Panel files width=260, min_width=160, max_width=480, background=#2C2F38 {
            Label one text="Files"
        }
        Splitter
        Panel preview width=fill, min_width=200 {
            Label two text="Preview"
        }
    }
}
```

- It moves the pane whose size is a number. Between two `fill` panes it
  trades their shares. Two numbers do not build: one pane must be `fill`.
- It stops at `min_width=` and `max_width=` of both panes; with no least
  size written a pane stops at 40.
- A pane cuts what does not fit it.
- The line is 1 thick and takes the page's `accent` under the mouse:
  `thickness=`, `color=`, `when hovered`, `when held`.
- Tab goes to it, and the arrow keys move it.
- `on:edit=` at each step, `on:change=` when it is let go, with the
  pane's new size.
- `host.ui.save_layout()` gives every size the person dragged on the
  page, by the panes' names; `host.ui.restore_layout(&saved)` puts them
  back.

<!-- line Surface -->
A box that the program's code draws: a painting, a chart, a game's world.
The file says where the box is, what is over it, and how the code fills
it. `draw=` is required, and there is no default:

- `draw=picture` — the code hands over one picture
  (`Runtime::set_picture`). The Surface draws it as an Image draws a
  file: `fit=`, `window=` and `sampling=` mean the same. A TurboDot page
  can hand one rectangle of a texture (`texture.slice(...)`), which is
  then the Surface's `window=`.
- `draw=commands` — the code writes gogo draw commands (rectangles,
  circles, arcs, text) in the Surface's own space, where (0, 0) is its
  top left corner. gogo keeps them and asks again only when the Surface's
  size changed or the code said its content changed.
  `clip_contents=true` cuts them at the Surface's edge.
- `draw=gpu` — the code makes GPU draw calls of its own (3D, a shader of
  its own), inside the pass that draws the pages, at the Surface's place
  among the nodes. gogo sets the viewport to the Surface's rectangle and
  the scissor to the part that shows, so the drawing moves with a page
  that slides and is cut where the Surface is cut. It cannot be turned:
  `rotate=` on it or on a node above it is an error (G7017).
  `depth=true` gives the calls a depth buffer, for 3D: what is nearer
  hides what is farther.

```gogo
Layers width=fill, height=fill {
    Surface painting draw=picture, fit=distort, width=fill, height=fill
    Surface chart draw=commands, width=200, height=120, halign=right, valign=top
    Panel toolbar valign=bottom, height=56 { }
}
```

A Surface has no size of its own (its line writes one, or `fill`) and
holds no child: what goes over it is a node after it in the same
`Layers`, as the toolbar above. gogo draws nothing of it, so it has no
`background=`.

With `interactive=true` and `on:pointer_multi=<name>` it takes every
finger that lands on it, each with a press of its own, so the code tells
one finger (a stroke) from two (a zoom). With `on:pointer=<name>` it
holds one finger at a time. Without either a finger goes through to what
is under it.

With `on:key=<name>` it takes the keyboard at a press on it, and its code hears every key, Tab and Esc too: a terminal is made so. Ctrl+Tab alone still goes to the next tab.

`capture_mouse=true` hides the cursor and hands every move of the mouse
to the Surface: a game turns its camera that way.

Its name in the code has a type by its `draw=` (`PictureSurface`,
`CommandSurface`, `GpuSurface`): code that fills it another way than
the file says does not compile.

<!-- line Tabs, line Tab -->
A row of tabs with one of them picked, always. `template Tab` says what a tab looks like, the `layout` block holds the tabs: written out, or a `repeat` over what the code gives.

```gogo
View page {
    Column width=fill, spacing=8 {
        Tabs side width=fill, height=hug, on:change=SidePicked {
            template Tab $title="" {
                Label words text=$title, padding=8
                when selected background=#2C2F38
            }
            layout Row spacing=2 {
                Tab files title="Files"
                Tab search title="Search"
            }
        }
    }
}
```

What belongs to a tab is written beside the Tabs, not in it. The code hears which tab is picked: `Handler::SidePicked(SideTab::Files)`.

- `on:close=` hears Ctrl+W and the mouse's middle button. No tab closes by itself: the code takes it out of its list.
- `on:reorder=` lets the person drag a tab to another place.
- `on:reselect=` hears a press on the tab that is picked already.
- Ctrl+Tab goes to the next tab, Ctrl+Shift+Tab to the one before.

<!-- line Tiles -->
A wrap panel over a unit lattice (the phone-launcher mosaic): `cols=` splits
the width into equal units; cells flow in declaration order and wrap —
first-fit, no backfill. A cell is one unit unless `span=N` widens it or
`full_row=true` takes the whole row. `spacing=N` puts N between the
columns and between the rows (none written: the cells touch). Cell HEIGHT
is the cell's own content:
give a tile an `Image` with `aspect=natural` and the bitmap's ratio sizes
it (square bitmaps make square tiles).

Cells never shrink content below its minimum — an oversized child OVERLAPS
its neighbors (nothing warns). Clip it: `clip_text=end` on a
Label caption, a `clip_contents=true` wrapper otherwise, or widen the cell
(`span=`).

```gogo
Tiles cols=2 {
    Label text="top picks", full_row=true, font_size=24
    Panel a background=teal { Image source="res://icon.svg", aspect=natural }
    Panel b background=purple { Image source="res://icon.svg", aspect=natural }
    Panel wide span=2, background=orange, height=60
}
```

<!-- line Toggle -->
The on/off switch. Its states (`selected`, `held`, plus the universal
hovered/focused/disabled) respond in styles.

```gogo
Toggle mute value=1, on:change=OnMuteChange
```

Under the hood one number is the truth: `value` runs 0..1, the thumb follows
it, and `selected` flips as it crosses the middle — live while a finger
drags (`held` holds through the drag, off the Toggle's box too). A tap
glides the knob to the other end in 0.12 s; a
drag settles on the side it lands. `change(bool)` fires on settle, and
only if the value differs from before the gesture — wiggling across the
middle is zero changes; state is live presentation, `change` is
commitment. `on:change=OnMuteChange` gives `Handler::OnMuteChange(bool)`,
the new side; code writes the value with `Runtime::set_value`.

A named Toggle on a page needs no `on:` line: `Toggle mute` gives `Handler::Mute(bool)`, called once a change with the new side. With `on:change=` or `on:activate=` written, its name is no handler.

```gogo
style DimWhenOff for=Toggle {
    when selected opacity=1
    when disabled opacity=0.3
}
Toggle wifi .DimWhenOff opacity=0.7
```

A `transition` line in the Toggle's block sets the knob's time
(`duration=0` makes it jump); a key and a write from code move the knob
the same way a tap does:

```gogo
Toggle slowSwitch text="Slow" {
    transition duration=0.3, easing=cubic_out
}
```

Its text takes `wrap=true`, in the width the pill leaves.

The pill and the knob take no restyle today: a `slot.` path on a Toggle is
build error G3002. A switch with its own look is a widget with
`behavior toggle` over a `slot track` holding a `slot thumb`.

<!-- line Toolbar -->
A row of tools, as over a text editor or a painting: buttons, a switch,
a few choices, a line between groups.

```gogo
View page {
    Toolbar tools width=fill, spacing=4, padding=4, background=#2C2F38, overflow=more {
        template More text="…", padding=4
        Button cut text="Cut"
        Button copy text="Copy"
        Rectangle line width=1, height=20, color=#5A5F6B
        Button bold text="Bold", toggle=true
    }
}
```

- It lays its tools out side by side, as a `Row` does, each in the
  middle of its height, and takes a Row's words. A large title beside
  small buttons: `valign=baseline` on each puts their letters on one line.
- The keyboard takes it as one stop: Tab goes in at the tool used last
  there and the next Tab leaves it. Left and Right go from tool to tool,
  Home and End to the first and the last; a tool that is off is passed.
- `overflow=` says where the tools that do not fit its width go, on
  every Toolbar: `more` keeps them in a list a "…" button at its end
  opens, `wrap` puts them on a new line. With `more`, the line `template
  More` in its body says how that button looks, as a Button's words.
- A tool takes a press up and down the whole Toolbar.
- It draws nothing of its own: its looks are its words.

<!-- line Tree, line TreeItem -->
Rows that open and close, as folders do. The rows are flat: each says how deep it is with `level=`, and belongs to the row above it that is less deep. A row that never opens says `leaf=true`.

```gogo
Tree settings width=240, height=160, indent=18 {
    template TreeItem $title="" {
        Row spacing=6, padding=4 {
            Label arrow text=">", width=14
            Label words text=$title
        }
        when opened arrow.text="v"
        when leaf arrow.visibility=space_only
    }
    TreeItem fonts title="Fonts"
    TreeItem size level=1, leaf=true, title="Size"
    TreeItem about leaf=true, title="About"
}
```

The arrow is the file's own: gogo draws none. For rows from the code, write a `repeat` with `by` in place of the `TreeItem` lines.

A press on a row picks it, opens or closes it, and then raises `activate`. The events carry the row's key, not its number, which changes as a row above it opens. A Tree scrolls by itself: never put it in a `Scroll`.

<!-- line View -->
THE root keyword — a view file opens with it: this node is the screen.
Children place freely (`halign`/`valign` + margins, no wrapper);
injects `width=fill`, `height=fill` and a transparent background unless the
file says otherwise (per axis). `background=`/`corner_radius=` draw the root
plate; `padding` insets every declared child's placement and counts into the
derived minimum.

```gogo
View settingsSheet {
    Panel card interactive=true, margin_left=40, margin_right=40,
            valign=center, background=#1F1F1FFF, padding=12 {
        Label text="Settings", font_size=24
    }
    Button closeButton text="X", 44x44, halign=right, valign=top
}
```

<!-- event activate -->
When a box is pressed: a click, a tap, or Enter and Space while it has the keyboard. The press counts when it lifts on the box.

```gogo
Button save text="Save", on:activate=SavePressed
```

The code hears `Handler::SavePressed`. In a row of a List, a Tree or a `repeat` it comes with the row's key.

In place of a handler it takes something gogo does itself: `play(anim)`, `go(arrangement)`, `toggle(arrangement)`, and in a widget `emit(signal)`.

A Button with no `on:` line is heard by its own name: `Handler::Save`.

<!-- event autorepeat -->
Again and again while a Button is held, at the pace that `autorepeat_after_sec=` and `autorepeat_per_sec=` say.

```gogo
Button plus text="+", 40x40, autorepeat_after_sec=0.5, autorepeat_per_sec=10,
    on:activate=StepUp, on:autorepeat=StepUp
```

The press itself raises `activate` when it lifts: name the same handler for both.

<!-- event change -->
When a box has a new value that counts: a slider that is let go of, a Check that is ticked, another row or tab picked, a field after Enter or when the keyboard leaves it.

```gogo
Column spacing=8 {
    Slider size min=1, max=100, value=20, on:change=SizeChanged
    Check grid text="Grid", on:change=GridChanged
}
```

The handler carries the value: `Handler::SizeChanged(f32)`, `Handler::GridChanged(bool)`. A field's carries none: read its text. While a drag goes on, `edit` comes.

A value that the code writes raises nothing.

<!-- event close -->
When the person asks to close a tab: Ctrl+W, or the mouse's middle button on it. Nothing closes by itself: the code takes the tab out of its list, or asks first whether to save.

```gogo
Tabs tabs width=fill, height=hug, on:close=TabClosed {
    template Tab $title="" {
        Label words text=$title, padding=8
    }
    layout Row {
        Tab notes title="Notes"
        Tab links title="Links"
    }
}
```

The handler carries the tab: `Handler::TabClosed(Tab::Notes)`. A cross on the tab names the same handler: `Button text="x", on:activate=TabClosed`.

<!-- event double_click -->
When a box is pressed twice in a row. Each of the two presses raises `activate` first: let that do what is right for both, such as showing a file, and the double click the rest.

```gogo
Button file text="Hero", on:activate=ShowFile, on:double_click=KeepFile
```

No key raises it: give the keyboard another way to the same thing.

<!-- event edit -->
While a value changes and nothing is decided yet: at each letter typed in a field, at each step of a slider's drag. `change` comes once at the end.

```gogo
Input search width=200, placeholder_text="Find", on:edit=SearchTyped
```

<!-- event hover -->
When the mouse moves over a box with no button down, and once more as it leaves. For code that draws under the mouse. The box needs `interactive=true`.

```gogo
Surface canvas 240x160, draw=commands, interactive=true, on:hover=MouseMoved
```

To change how a box looks under the mouse, no code is needed: `when hovered background=…`.

<!-- event key -->
When a key is pressed while the box has the keyboard. A `Surface` with this line hears every key, as a game or a terminal does. An `Input` tells of Enter at every press, and of the keys it has no use for: Up, Down, Page Up, Page Down.

```gogo
Column spacing=8 {
    Input find width=200, on:edit=FindTyped, on:key=FindKey
    Surface game 200x120, draw=commands, interactive=true, on:key=GameKey
}
```

The event has the key and the ones held with it (`EventKind::Key { key, mods }`).

<!-- event open -->
When a row of a `Tree` opens or closes, or as a `Menu` opens. The place for the code to read a folder only once somebody looks into it.

```gogo
Tree files width=240, height=120, on:open=FolderOpened {
    template TreeItem $title="" {
        Label words text=$title, padding=4
    }
    TreeItem art title="art"
}
```

The handler carries the row's key and whether it is open now: `Handler::FolderOpened(key, true)`.

<!-- event pointer, event pointer_multi -->
A press on a box that the code handles itself, from the touch to the lift, at each move: a drawing, a map, a knob. The box needs `interactive=true`.

```gogo
Surface canvas 240x160, draw=commands, interactive=true, on:pointer=Drawn
```

The sample says where the press is, how hard it is, which tool it is (mouse, finger, pen) and what is held. The press stays with the box until it lifts, wherever it goes.

`on:pointer=` follows one finger. `on:pointer_multi=` follows each finger on the box, to tell a drag from a pinch. A box has one of the two. `mouse_buttons=any` lets it hear the right button and the middle one too.

<!-- event press, event release -->
When a press on a box starts (`on:press=`) and when it ends (`on:release=`), wherever it is let go. Each start has one end, also when a scroll takes the finger over.

```gogo
Button talk text="Hold to talk", on:press=StartTalking, on:release=StopTalking
```

For something done once a press, take `on:activate=`.

<!-- event reorder -->
When the person drags a tab to another place. With this line, the tabs of a `repeat` can be dragged. Nothing has moved yet: the code puts the tab at its new place in its own list.

```gogo
Tabs tabs width=fill, height=hug, on:reorder=TabMoved {
    template Tab $title="" {
        Label words text=$title, padding=8
    }
    layout Row {
        repeat notes by $item.id {
            Tab note title=$item.title
        }
    }
}
```

The handler carries the tab and its new place, from 0: `Handler::TabMoved(tab, place)`.

<!-- event reselect -->
When the person presses the tab that is picked already: to go back to the start of what it shows, or to scroll it to the top.

```gogo
Tabs tabs width=fill, height=hug, on:reselect=TabPressedAgain {
    template Tab $title="" {
        Label words text=$title, padding=8
    }
    layout Row {
        Tab home title="Home"
        Tab search title="Search"
    }
}
```

A press on another tab raises `change`.

<!-- event run_activate -->
When a link in a text is pressed that the code put there: a Markdown link, on a Label or a `Document`. The handler carries which link: `Handler::LinkPressed(link)`.

```gogo
Document notes width=fill, height=fill, on:run_activate=LinkPressed
```

After it, TurboDot opens an address that starts with `https://`, `http://` or `mailto:`, unless the handler says not to (`event.prevent_default()`). `link_url` has the address of any other.

Tab goes from link to link, and Enter presses the one it is on. A link that the file writes itself is a `Run`, with its own `on:activate=`.

<!-- event select -->
When other words of a `Document` are selected, or its caret is somewhere else.

```gogo
Document code width=fill, height=fill, on:select=CodeSelected
```

The code asks where: `selection_start`, `selected_places`, `selected_words`.

<!-- event show, event hide -->
When a box comes into the page (`on:show=`) and when it leaves it (`on:hide=`). Both take `play(anim)` alone: how it comes in, how it goes. A box that hides stays until its anim has ended.

```gogo
anim comeIn {
    card.opacity from=0, to=1, duration=0.2
}

Panel card padding=12, background=panel, on:show=play(comeIn) {
    Label words text="Hello"
}
```

<!-- event task_toggle -->
When a task in a Markdown text is ticked: `- [ ] buy milk`. With this line the tasks of the text take a press, on the box or on the words.

```gogo
Document todo width=fill, height=fill, on:task_toggle=Ticked
```

The handler carries the task: its place, whether it is done, and `write_into`, which writes that into the Markdown.

<!-- event uncover -->
When the page shows again, after another page over it has left. It takes `play(anim)` alone, on the page's `View`.

```gogo
anim comeBack {
    page.opacity from=0.4, to=1, duration=0.2
}

View page on:uncover=play(comeBack) {
    Label words text="Back again", halign=center, valign=center
}
```

<!-- event wheel -->
When the mouse wheel turns over a box. The box needs `interactive=true`, and takes the turn before a Scroll around it does.

```gogo
Surface map 240x160, draw=commands, interactive=true, on:wheel=MapTurned
```

The event says how many notches (above 0: away from the person), where, and what is held.

<!-- event zoom -->
When the person zooms over a box: Ctrl and the wheel, two fingers on a touchpad, or Ctrl+0 for its own size. Nothing has changed yet: the code writes the box's `zoom=`.

```gogo
Scroll page width=240, height=160, on:zoom=PageZoomed {
    Label words text="Hold Ctrl and turn the wheel", wrap=true
}
```

The event has the zoom to take: `EventKind::Zoom { to, by, at }`. The innermost box with this line hears it.

<!-- line allow, state allow -->
`allow untranslated`, at the top of a file: its texts stay as they are in every language, and none needs a translation key. For a page that only the makers see, and for a program in one language.

```gogo
allow untranslated

View debugPage {
    Label note text="Frame times"
}
```

A Scroll's `allow=` is another word: which ways it scrolls.

<!-- line and, state and -->
The joining connective: `and` runs this anim step TOGETHER with the previous one — same start. A run of `and`-joined steps is a CLUSTER; a following `then` waits for every end in it. The first step of a chain stands alone (nothing before it to join), and a second step with no connective is an error — sequencing is always written, never defaulted.

```gogo
anim appear {
    card.translate.y from=40, to=0, duration=0.2
    and  card.opacity from=0, to=1, duration=0.3
    then card.scale.x to=1.05, duration=0.08, autoreverse=true
}
Panel card background=panel, padding=10, on:show=play(appear) {
    Label cardText text="slide and fade, then pop", font_size=14
}
```

<!-- line anim, state anim -->
Transient choreography on the motion channel (`translate`/`scale`/`rotate`/`opacity` + animatable props). An anim is a CHAIN of steps: property lines, `group { }`, `play <anim>`, `each ... { }` and `delay=` pauses. Every step after the first says when it runs — `and` (with the previous step) or `then` (after it) — or, on a `group`, carries `after=<group>` instead (on any other step `after=` is G0062). Play with `Runtime::play` from code, `on:show=play(x)` or a transition's `anim=`.

```gogo
// sidebar floats in and content fades in, then the title pops
anim appear {
    sidebar.translate.x from=-60, to=0, duration=0.5, easing=cubic_out
    and  content.opacity from=0,   to=1, duration=0.5
    then contentText.scale to=1.03, duration=0.08, autoreverse=true
}
Row strip spacing=8, on:show=play(appear) {
    Rectangle sidebar color=charcoal, width=60, height=80
    Panel content background=panel, padding=10, width=fill {
        Label contentText text="content", font_size=14
    }
}
```

```gogo
// staggered menu entrance: slide in, springy settle, then a little pop
style MenuButton min_width=160, min_height=48
anim enter duration_each=0.4 {
    each .MenuButton stagger_by=0.1 {
        translate.x from=140, to=0, easing=back_out   // settle = overshoot
        and opacity from=0,   to=1
        then scale.x to=1.05, duration=0.08, autoreverse=true
    }
}
Column menu spacing=12, on:show=play(enter) {
    Button newGameButton .MenuButton text="New Game"
    Button settingsButton .MenuButton text="Settings"
    Button quitButton     .MenuButton text="Quit"
}
```

```gogo
// attention pulse — autoreverse comes back to rest
anim nudge {
    saveButton.scale to=1.1, duration=0.12, autoreverse=true
}
Button saveButton text="Save", on:activate=play(nudge)
```

An `anim` beside the body of a `widget` is copied for every instance: `play(x)` in the body plays the copy of the instance the node is in, and code plays one instance's copy with `Runtime::play_in(page, &NAMES.<instance>, <Widget>Anim::<Name>, …)`.

The anim header carries playback (`repeat=forever`, `speed=`) and honestly-named defaults: `duration_each=` is EVERY step's default duration (the word says per-step — a `then`-chain can't make it lie), `easing=` and `autoreverse=true` distribute the same way, and a line's own words always win, through any depth of `group`s. The Main Menu example (the `_example-mainmenu` card) is the staggered entrance as a complete screen.

<!-- line any, state any -->
The `transition` wildcard — one side of a rule: `any -> held` times
every entry into held, `held -> any` every exit, and a bare
`transition duration=…` is `any -> any`, the default for every change.
Specificity: exact pair, then entering (`any -> X`), then leaving
(`X -> any`), then bare. `any` is never a pose — poses are declared with
`arrangement`.

```gogo
style Springy min_width=88, min_height=36 {
    transition any -> held duration=0.05, easing=cubic_out
    transition held -> any duration=0.3,  easing=back_out
    when held scale=0.94
}
Button pushButton .Springy text="Push"
```

<!-- line arrangement, state arrangement -->
Declares one named configuration of the view (drawer open, toolbar
expanded). Responses live in top-level `when <name> { }` blocks — dotted
`node.prop` pairs. Margin overlays need free (`Layers`) children; size
keys (`width`/`height`/`min_width`/`min_height`) pose ANY child and
behave exactly as if the file had declared them, for as long as the
block applies — a declared `min_width` floor still clamps every posed
width (D249). Timing comes from `transition` rules; flip with `go(name)`,
`toggle(name)` (between the arrangement and base — the disclosure button)
or `Runtime::go` from code. `base` is the predeclared declarations.

An arrangement NO `transition` rule times changes instantly. Its `when`
blocks may also re-anchor (`halign`/`valign`) and move seats
(`x.seat = <seatName>`), like a screen `when` — timed or not: under a
timed arrangement the box glides to its new anchor or its seat over the
rule's duration (the Godot addon refused both; the Rust crate accepts
them on purpose).

```gogo
arrangement expanded
transition any -> expanded duration=0.2, easing=cubic_out
when expanded {
    bar.height = 90
}
Layers stage width=220, height=160 {
    Rectangle bar color=accent, width=200, height=50, halign=center,
        valign=top
    Button dotsButton text="⋯", halign=center, valign=bottom,
        on:activate=toggle(expanded)
}
```

Inside a `widget` body the word declares an arrangement of
that widget. Each instance is in its own: `when name` in the body
answers it, `go(name)` in the body sets it for the instance the tapped
node is in, and code sets it with `Runtime::go_in`. A tap on the left
drawer below opens the left one only.

```gogo
widget Drawer {
    arrangement open
    transition any -> open duration=0.2, easing=cubic_out
    when open { tray.height = 60 }
    Column box width=120 {
        Button handle text="more", on:activate=toggle(open)
        Rectangle tray color=accent, width=fill, height=10
    }
}
Row drawers spacing=12, halign=center, valign=top {
    Drawer left
    Drawer right
}
```

<!-- line as, state as -->
The `repeat` rename clause — declares the item binding, sigil and all
(like every `$` introduction). Omitted, the binding is `$item` (defined
sugar). Keyword-anchored and comma-free; `as` comes before `by`.

```gogo
Column {
    Label text="Brushes"
    repeat brushes as $brush by $brush.id {
        empty { Label text="no brushes yet" }
        Label text=$brush.name
    }
}
```

Rename when `$item` would shadow a theme value or widget param in scope
(that collision is a build error pointing here), or for readability in
bigger templates.

<!-- line atlas, state atlas, line slice -->
One picture file that holds many small ones: a sheet of icons, of stickers. The picture is read once, however many of its parts show.

```gogo partial
// Squares of one size, counted from 0, left to right, then down.
atlas animals source="res://art/animals.png", cell=80x80

// Parts with a name each, in the picture's own pixels.
atlas tools source="res://art/tools.png" {
    slice play x=0, y=0, size=48x48
    slice pause x=48, y=0, size=48x48
}

View page {
    Image cat 40x40, source=animals[12]
    Image play 24x24, source=tools.play
}
```

`from="res://art/ui.json"` in place of `source=` takes the list that a packing program wrote. `edge=12` keeps the outer 12 pixels as they are when the picture is stretched: a frame, a speech bubble.

<!-- line base, state base -->
The predeclared resting arrangement: the declarations THEMSELVES. It needs
no `when` — every `when <pose>` override tweens home when the view returns
to base (`go(base)`, or `toggle(pose)` coming back). As a `transition`
endpoint it names one direction of a flip: `base -> expanded` times
leaving rest, and the way home takes the same timing unless a rule of its
own (`expanded -> base`) times it.

```gogo
arrangement expanded
transition base -> expanded duration=0.25, easing=cubic_out
transition expanded -> base duration=0.15, easing=cubic_out
when expanded {
    bar.height = 120
}
Layers stage width=220, height=160 {
    Rectangle bar color=accent, width=200, height=50, halign=center,
        valign=top
    Button moreButton text="More", min_width=88, halign=center,
        valign=bottom, on:activate=toggle(expanded)
}
```

<!-- line behavior, state behavior -->
In a widget: names the INPUT BEHAVIOR that answers every instance — the
runtime routes the finger, the keys and the wheel to it and takes back
one value write per event.

```gogo partial
widget Switch $value=0, $min=0, $max=1 {
    behavior toggle by $value in $min..$max
    ...
}
widget Vol $value=5, $min=0, $max=10, $step=0 {
    behavior slider by $value in $min..$max, step=$step, key_unit=5%
    ...
}
```

`by $value in $min..$max` is spelled in full; `step=` (0 = continuous)
and `key_unit=` (a continuous slider's key/wheel step — `5%` of the range
or a value amount) are the words. The behaviors gogo ships: `slider`
(press-jump, drag over the `track` slot, arrows/Home/End/wheel step) and
`toggle` (a tap glides to the other end, a drag settles nearest, Enter and
Space flip; reads `slot track` and `slot thumb`). A host adds its own in
Rust: a type implementing `gogo_ui::Behavior` with a `BehaviorSpec` (the
name, the slots it reads, the key groups it owns), named to the compiler
(`CompileOptions::behaviors`) and seated on the page's `Input`
(`input.register`).

The runtime owns the law around any behavior — `held`, `press` before
the first write, `edit` per changed write, `change` on a changed release,
restore on cancel, `release` after the commit (once per press, a
cancelled drag included), `selected` derived from the value when
declared, direct writes while held and a glide by the `transition` rule
otherwise — so a behavior is only pointer math and never sees nodes.
Those events are the body root's: `on:change=emit(value_changed)` there
raises a signal of the widget. One `behavior` line per widget; an unknown
name lists the behaviors the build knows; a `keys` claim on a group the
behavior owns refuses (G0082).

<!-- line by, state by -->
The `repeat` identity clause. With it, items reconcile by key: reorder,
insert and remove keep per-item state attached to the right items. A
repeat with no `by` is the counted form: code shows the first N rows with
`Runtime::set_count` and fills them itself.

```gogo
Column {
    Label text="three key shapes"
    repeat tasks by $item.id { empty { } Label text=$item.title }
    repeat names by $item { empty { } Label text=$item }
    repeat rows by $item.meta.uuid { empty { } Label text=$item.name }
}
```

The path starts at the item binding (pure by grammar — no calls, operators
or literals; a dotted path such as `$item.meta.uuid` names ONE field,
`meta.uuid`, because an item is a flat record; bare `by $item` = the item
IS its key), so every keyed repeat line shows its binding at least once.
Keys must be String or int; duplicates refuse the whole assignment,
loudly, and the last good items stay live.

<!-- line choice, state choice -->
The one-of-N scope: erased at build (children parent flat), every `Radio`
inside joins one exclusive group — nesting layout works. `value=` picks
the initial Radio by name; the group reports the chosen Radio, as the
choice's enum in code (`Size::Large`).

```gogo
Column pickHost spacing=4 {
    choice size value=medium {
        Row {
            Column { Radio small text="Small"; Radio medium text="Medium" }
            Column { Radio large text="Large" }
        }
    }
}
// a Change event carries the picked Radio's place; the handler is `size`
// (or on:change=Handler) and carries the pick: Handler::Size(Size::Large)
// on:change lives on the GROUP — a Radio inside refuses it
```

<!-- line code, state code -->
The Rust struct behind each of these widgets, by its full path. The widget's `on:` lines then name handlers of that struct, not of the page, and the struct raises the widget's signals.

```gogo
widget Stepper {
    code crate::stepper::Stepper
    signal changed(i32)
    Row spacing=8 {
        Button minus text="-", 40x40, on:activate=StepDown
        Label value text="0", width=40
        Button plus text="+", 40x40, on:activate=StepUp
    }
}
View counterPage {
    Stepper count on:changed=CountChanged
}
```

The build writes `StepperHandler`, `StepperSignal` and `StepperNames` for it. The struct implements `Widget`: `new` with its names, `handle` for its handlers. A placement needs a name (`count`): the page keeps the struct in a field of that name.

<!-- line control, state control -->
RETIRED — `control` is gone (G5006). gogo has one word, `widget`, and a
widget takes input by its own lines: `behavior`, `state_builtin`,
`state`, `keys`.

```gogo
widget Fader $value=0, $min=0, $max=100, $step=0 {
    behavior slider by $value in $min..$max, step=$step
    state_builtin hovered, focused, disabled, held   // held: the drag IS a press
    signal value_changed(f64), drag_started, drag_ended
    transition duration=0.12, easing=cubic_out       // default feel

    Layers on:change=emit(value_changed), on:press=emit(drag_started),
        on:release=emit(drag_ended) {
        slot track width=fill, height=24 {
            slot progress automatic=length by $value in $min..$max { Rectangle color=$accent }
            slot thumb automatic=position by $value in $min..$max { Circle 12x12 }
        }
        slot label { Label text=$value }
    }
}

Fader gain value=25, on:value_changed=GainChanged
```

The behavior takes the finger on the whole body and moves `$value`. Its
events are the body root's: `press` when a drag begins, `edit` for each
changed value, `change` once on the release when the value differs, and
`release` last, once per press, a cancelled drag included. A widget can
take its input in code instead: a `code` line, `on:pointer=<Handler>` on
a node in its body, and `keys`.

<!-- line disabled, state disabled -->
Holds while the node is disabled (`disabled=true`): it stops
receiving input, and the `when disabled` response
styles the grayed-out look. Flip it from code to gate actions.

```gogo
style Dimmy min_width=88, min_height=36 {
    when disabled opacity=0.4
}
Row spacing=8 {
    Button okButton .Dimmy text="OK"
    Button lockedButton .Dimmy text="Locked", disabled=true
}
```

<!-- line each, state each -->
Wearer fan-out inside an `anim`: `each <node|.Style|self>` names who its
step chain drives — every wearer of a style gets its own copy (in file
order: a wearer before the wearers inside it), shifted by `stagger_by=N`.
Lines inside an each are BARE (the
each names the target; prefixing errors). With `stagger_by` > 0 the
each's length depends on how many wearers it finds at play time, so
nothing may sequence AFTER it — keep it the tail of its chain. The Main
Menu example (the `_example-mainmenu` card) adds a `then` pop for a
settle-then-pop entrance.

```gogo
style Chip min_height=28
anim wave {
    each .Chip stagger_by=0.08 {
        group duration_each=0.2 {
            translate.y from=16, to=0, easing=back_out
            and opacity from=0,  to=1
        }
    }
}
Row spacing=6, on:show=play(wave) {
    Button aButton .Chip text="one"
    Button bButton .Chip text="two"
    Button cButton .Chip text="three"
}
```

<!-- line emit, state emit -->
Inside a widget, `on:<event>=emit(<signal>)` raises one of the widget's
signals (its `signal` line declares them). The line that places the
widget wires the signal: to the page's handler (`on:saved=Save`), or on
to a signal of the widget around it (`on:saved=emit(saved)`).

```gogo
widget EditBar {
    signal saved
    Row spacing=8 {
        Button save text="Save", min_width=88, min_height=36,
            on:activate=emit(saved)
    }
}
widget Editor {
    signal saved
    Column {
        EditBar tools on:saved=emit(saved)   // passed on as the Editor's own
        Label text="Draft"
    }
}

Editor editor on:saved=Save
```

`emit` takes the signal's name alone. A signal with a value takes it
from the event (the `signal` card says which). In a widget with a `code`
line, a node's `emit` goes straight out to the placement, past the code;
the code's handlers are the lines that name one (`on:activate=StepUp`).

On a page there is no widget around a node: write the handler's name,
`on:activate=Save`. `emit` there is refused (G5014).

<!-- line empty, state empty -->
A `repeat`'s zero-items content — shown iff the collection is empty (the
initial state included, before the first `set_items`). A plain repeat may
leave it out; a `List` must have one, on the List's body (G9016). Write
it FIRST in the body: the base case reads before the per-item case, and
everything after it is per-item. Genuinely nothing to show? A literal
`empty { }` says so explicitly.

```gogo
Column {
    repeat tasks by $item.id {
        empty {
            Label text="No tasks yet"
        }
        Label text=$item.title
    }
}
```

It replaces only the repeat's own expansion — static siblings (headers,
footers) stay regardless. A block, not a `when`: it swaps structure, which
property overlays can't.

<!-- line focus_within, state focus_within -->
True while the focus is on this node or anywhere inside it (CSS
`:focus_within`, WPF `IsKeyboardFocusWithin`). The game-menu staple: the
thing that HOLDS focus is a leaf (a slider, a button), but the thing that
should LIGHT UP is the container around it — the settings row, the active
pane, the shop card. Same visible-focus flavor as `focused`: key-driven
focus lights it, a tap into a descendant parks silently.

```gogo
// controller settings menu: D-pad up/down moves between rows, left/right
// drives the slider INSIDE the row — the whole row highlights.
style SettingsRow padding=8, corner_radius=4 {
    transition duration=0.08
    when focus_within background=#FFFFFF1E
}
Column spacing=2 {
    Panel musicRow .SettingsRow {
        Row spacing=12 {
            Label text="Music volume", width=fill
            Slider music value=40, min=0, max=100, width=160, valign=center
        }
    }
    Panel sfxRow .SettingsRow {
        Row spacing=12 {
            Label text="Effects volume", width=fill
            Slider sfx value=70, min=0, max=100, width=160, valign=center
        }
    }
}
```

Also the two-pane pattern: inventory + chest side by side, the pane whose
descendant holds focus brightens so the player knows where the D-pad
acts (`when` recolors — a border change is a second Panel state away):

```gogo
style ActivePane border_thickness=1, border_color=#FFFFFF30, background=#00000000 {
    when focus_within background=#FFFFFF14
}
```

Priority: `focus_within` ranks below every other state — it is ambience,
input feedback layers on top.

<!-- line focused, state focused -->
Holds while the node has focus AND an indicator is warranted (D129):
focus arrived by keyboard, or a key was pressed while focused — a
tap/click moves focus *without showing it*, so no ring or shade is left
standing after every touch. Text fields are the exception: a clicked
`Input` always indicates (the caret is coming). This is the CSS
`:focus-visible` model with the short name — there is no separate raw
spelling; code asks `Input::focused()` which node holds focus.

Buttons ship a default: a ring that shows only while `focused` holds.
Authoring `when focused` replaces that default — your response IS the
focus look.

```gogo
// keyboard menu: the focused entry pops, WP-style — replaces the ring
style MenuEntry min_height=44 {
    transition duration=0.1, easing=cubic_out
    when focused background=accent/0.3, scale=1.05
}
Column spacing=8 {
    Button startButton .MenuEntry text="Start"
    Button optionsButton .MenuEntry text="Options"
    Button quitButton .MenuEntry text="Quit"
}
```

The container flavor is `focus_within` — the row/pane lights while the
focus is anywhere inside it.

<!-- line gap, state gap -->
Space in a `Row`/`Column` stack — a lowercase structure word, never named.
Space you must style or animate is a layout element (use a real node).

```gogo
Column {
    Label a text="above", font_size=14
    gap 12        // fixed epx along the stack's axis
    Label b text="below", font_size=14
    gap fill      // elastic: pushes what follows to the far end
    Button okButton text="OK"
}
```

<!-- line go, state go -->
`on:<event>=go(arrangementName)` flips the view's arrangement — `go(base)`
returns home. The flip tweens with the matching `transition` rule, and the
active pose re-asserts on rotation and hot reload. From code:
`Runtime::go` (`rt.go(Arrangement::Expanded)`, the enum a build generates;
`Runtime::go_id` on a page compiled while the program runs). One button
that flips back AND forth is `toggle(name)`.

Written in the body of a `widget` that declares `arrangement` lines of
its own, `go(name)` sets that widget's arrangement for the instance the
node is in, and `go(base)` puts that instance back with none on.

```gogo
arrangement expanded
transition any -> expanded duration=0.2, easing=cubic_out
when expanded {
    bar.height = 90
}
Layers stage width=220, height=160 {
    Rectangle bar color=accent, width=200, height=50, halign=center,
        valign=top
    Button openButton text="Open", min_width=88, halign=center,
        valign=bottom, on:activate=go(expanded)
}
```

<!-- line group, state group -->
An anim step block with two jobs, neither of them sequencing: it DISTRIBUTES step words (`duration_each=`, `easing=`, `autoreverse=`) to the chain inside — a line resolves each word from the nearest enclosing scope that sets it (anim header included), a line's own always winning — and it CARRIES the name `after=` references. `duration_each` says what it means: each step's default, never the group's total. Names are opt-in: only a referenced group needs one. A group contains its own `and`/`then` chain; several properties running together is a chain of `and`s, never a bare block.

What a property line can drive:

| target | drives |
|---|---|
| `translate.x` / `translate.y` | visual offset in epx, one axis per line |
| `scale` | uniform scale from the center |
| `scale.x` / `scale.y` | one-axis scale |
| `rotate` | degrees, around the center |
| `opacity` | whole-node fade, 0..1 |
| `background`, `font_color`, … | the words a `transition` rule can time: the color words (whole, or `.a` for the alpha alone), `corner_radius`, `border_thickness`, `font_size`, a Gradient's `angle` and its live stops, and `width`, `height`, `min_width`, `min_height`, the `margin_*` and the `padding_*` sides (these move the box, which is laid out again on every frame). Not every number: `spacing=` is refused (G0063) |

An anim line on a size, a margin or a padding (`card.width to=200`) moves the box itself, and the box and what is around it are laid out again on every frame of the play. Where only the picture has to move, use `scale` or `translate`. A pose that changes and STAYS is arrangement + `when` + `transition` territory.

```gogo
anim open {
    group dim { veil.opacity to=0.5, duration=0.15 }
    then card.translate.y from=-30, to=0, duration=0.25, easing=back_out
}
Layers stage width=200, height=120, on:show=play(open) {
    Rectangle veil color=charcoal, width=fill, height=fill
    Panel card background=panel, padding=10, halign=center, valign=center {
        Label cardText text="hi", font_size=15
    }
}
```

<!-- line held, state held -->
Holds while the pointer or finger is DOWN on the node — momentary input
feedback (a quick tap is a brief flash). A look that should stick is
`selected` or an arrangement. Time it with `transition` rules; motion words
(`scale=`, `translate.x=`, `rotate=`) are legal standing responses.
Press surfaces only: the Button family, a `List` row's `ListItem` root,
`Slider` and `Toggle` (their drag IS the press — no separate word), and
composites that declare `state_builtin held`.

```gogo
style Pressy min_width=88, min_height=36 {
    transition any -> held duration=0.05, easing=cubic_out
    transition held -> any duration=0.2,  easing=cubic_out
    when held background=white/0.13, scale=0.97
}
Button tryButton .Pressy text="Press me"
```

<!-- line hovered, state hovered -->
Holds while the mouse is OVER the node — desktop-only feedback: touch
has no hover, so never hide functionality behind it; treat it as polish on
top of a look that works without it.

```gogo
style Hovery min_width=88, min_height=36 {
    transition duration=0.15, easing=cubic_out
    when hovered background=white/0.08
}
Button overButton .Hovery text="Hover me"
```

<!-- line key, state key -->
A keyframe inside a braced property line: `key t=<seconds>, v=<value>`
with optional `easing=` (into this key) and `jump=true` (snap). Times are
absolute from the line's start; the last key's `t=` is the line's
duration; the same `t` twice makes a hard step.

```gogo
anim bounce {
    dot.translate.y {
        key t=0,   v=0
        key t=0.15, v=-14, easing=cubic_out
        key t=0.3,  v=0,   easing=bounce_out
    }
}
Circle dot width=24, height=24, color=accent, on:show=play(bounce)
```

<!-- line keys, state keys -->
In a widget that takes input: the groups of keys it hears while it has the keyboard. The groups are `arrows`, `home_end`, `enter` and `space`. Each press comes as `on:key=` on the widget's box.

```gogo
widget Stepper {
    signal stepped
    state_builtin focused
    keys arrows, home_end
    Panel width=80, height=24, background=panel, corner_radius=6,
        on:key=emit(stepped)
}
Stepper count on:stepped=CountStepped
```

Tab is never one of them: it is the way out of the widget. A widget with a `behavior slider` or `behavior toggle` has that behavior's keys already. A `MenuItem`'s `keys=` is another word: the keys that do the same as a press on the item.

<!-- line layout, state layout -->
Picks a `List`'s items panel — how the rows arrange. A closed set, each
mode owning its scroll axis and cursor keys; the block's props style the
panel itself (`spacing=` here is ROW spacing, separate from the List's
statics spacing). An inventory bag — items wrap into a grid, arrows walk
it in 2D, taps select:

```gogo
List bag select=one {
    Label text="Inventory"
    empty { Label text="your bag is empty" }
    layout Flow spacing=6 {
        repeat loot by $item.id {
            ListItem padding=6 {
                Column spacing=2 {
                    Rectangle 48x48
                    Label text=$item.name
                }
            }
        }
    }
}
```

`Runtime::set_items` fills `loot`; a `Change` event on `bag` reports a
pick — the List's surface is unchanged by the panel choice.

| panel | rows | scrolls | arrows |
|---|---|---|---|
| `Column` | top-to-bottom — the default, no block needed | vertically | up/down |
| `Row` | left-to-right (a strip) | horizontally | left/right |
| `Flow` | wrap to the next line | vertically | geometric (2D) |
| `Tiles` | unit-lattice mosaic (`cols=`) | vertically | geometric (2D) |

The block holds exactly the List's one `repeat`; statics and `empty` sit
on the List body beside it (G9017 fences misuse). Under `layout Row` the
content-following words transpose: `width=hug` + `max_width=`.

<!-- line menu_opened, state menu_opened -->
The state of the box whose `Menu` is open: the row that was clicked, so the person sees what the menu is about. With no `when menu_opened`, gogo draws a line in the accent color around it.

```gogo
Panel card width=200, padding=12, background=panel {
    Label name text="Round brush"
    Menu {
        MenuItem text="Delete", on:activate=DeleteBrush
    }
    when menu_opened background=#5B8CFF33
}
```

<!-- line opened, state opened -->
The state of a Tree's row that is open. `when opened` turns its arrow, or shows another icon. A row that never opens is in the state `leaf` instead.

```gogo
Tree files width=240, height=120 {
    template TreeItem $title="" {
        Row spacing=6 {
            Label arrow text=">", width=14
            Label words text=$title
        }
        when opened arrow.text="v"
        when leaf arrow.visibility=space_only
    }
    TreeItem art title="art"
    TreeItem hero level=1, leaf=true, title="Hero"
}
```

Write what it changes in the file. A text that the code or the row gives wins over every `when`.

<!-- line page, state page, line backdrop -->
What this page is made of, beside its `View`: the signals it sends, and a page that stands still behind it. Without either, a file needs no `page` block.

```gogo
page {
    backdrop
    signal picked
    View menuPage {
        Button start text="Start", halign=center, valign=center,
            on:activate=StartPressed
    }
}
```

- `signal` names what the page tells the page that shows it. The `ChildPage` line that shows it hears it: `on:picked=…`. The page's code raises it: `host.emit(Signal::Picked)`.
- `backdrop` draws the page over the program's backdrop page, which stays still while this one slides. `backdrop in=stage` shows it in the box `stage` alone.

<!-- line play, state play -->
One word, two registers. As a trigger value, `on:<event>=play(animName)` runs an anim when the event fires — no host handler needed; `on:show`/`on:hide` are the visibility pair (show also plays when the node starts out visible, hide plays first and hides on finish); from code it's `Runtime::play`. As an anim STEP, `play <name>` runs another anim inline — a parallel arm gets internal sequence without nesting blocks. The played anim's internal names stay its own (never reachable from the caller), a `repeat=forever` anim can't be a step (it never completes), and its `speed=` is folded in.

```gogo
anim badgeIntro {
    badge.translate.y from=-10, to=0, duration=0.15
    then badge.scale to=1.2, duration=0.3, autoreverse=true
}
anim panelOpen {
    panel.translate.x from=-200, to=0, duration=0.3
    and  play badgeIntro
    then panel.scale to=1.0, duration=0.1
}
Layers stage width=240, height=100, on:show=play(panelOpen) {
    Panel panel background=panel, padding=10 {
        Label panelText text="hello", font_size=14
    }
    Circle badge width=16, height=16, color=danger, halign=right, valign=top
}
```

**Stopping from code.** `Runtime::stop` ends the anim without playing it
out — it is not reported as finished (`Runtime::take_finished`) — and,
with `restore = true`, puts every property it animated back to what the
file says without the anim: the declared value, or the `when` value
holding at the time, or a finished anim's end pose the play started from
(that is a standing value the author chose, so it stays). With
`restore = false` the values stay where the stop found them.
`Runtime::is_playing`
asks. One property has one writer: while an anim plays it owns what it
animates; when it ends its end pose stands until the next writer.

```gogo
anim pulse repeat=forever {
    dot.scale from=1, to=1.2, duration=0.4, autoreverse=true
}
style DotLook {
    when held scale=0.9
}
Layers stage2 width=120, height=60 {
    Button dotButton .DotLook width=40, height=40, halign=center, valign=center {
        Circle dot width=24, height=24, color=accent, halign=center, valign=center
    }
}
// code:  play `pulse`   the dot breathes 1 -> 1.2 -> 1 ...
//        stop `pulse`   back to scale 1 — declared, nothing held
//   (with the button held, `when held scale=0.9` is what the file says:
//   the dot lands on 0.9, not on 1)
```

<!-- line repeat, state repeat -->
N children from data — a lowercase structure word that draws nothing and
takes no room: the rows lay out as children of the repeat's parent (a
`Column`'s spacing spaces them). The collection arrives from code through
the repeat's node, found by its NAME; each assignment reconciles by key —
a kept key keeps its row, changed data is written onto that row, an
absent key frees its row, order follows the collection.

Default binding — the item is `$item`, `by` keys it, and the `empty`
block is the zero-items screen (a plain repeat may leave it out; a
literal `empty { }` is legal: "considered, show nothing"):

```gogo
Column spacing=8 {
    Label text="Today"
    repeat tasks by $item.id {
        empty { Label text="Nothing due today" }
        Label text=$item.title
    }
}
```

`as` renames the binding — for readability, or when `$item` would shadow a
theme value or widget param in scope:

```gogo
Column spacing=4 {
    Label text="Brushes"
    repeat brushes as $brush by $brush.id {
        empty { Label text="no brushes yet" }
        Button text=$brush.name, on:activate=OnBrushActivate
    }
}
```

**To wire it up**, code hands the repeat its collection by the repeat's
node (`page.find("brushes")`, or the generated `NAMES.brushes`), every
time the collection changes. An item is a record of named fields:

```rust
fn task(id: i64, title: &str, done: bool) -> Item {
    Item::Record(vec![("id".to_string(), ItemValue::Int(id)), ("title".to_string(), ItemValue::Str(title.to_string())), ("done".to_string(), ItemValue::Bool(done))])
}
```

```rust
    // The whole collection, every time it changes. Rows are matched by
    // key: a kept key keeps its row.
    host.rt.set_items(&mut host.page, tasks, &[task(1, "Buy milk", false), task(2, "Call mom", true)]).expect("two rows with different keys");
```

An event from inside a row carries the node it happened on, and
`Runtime::item_key(&page, ev.node)` is the key of the row around it. A
handler written in the row carries the row's place first:
`on:activate=CellPicked` gives `Handler::CellPicked(row)`.

`by` makes the repeat keyed — String or int keys; a duplicate key refuses
the whole assignment and the last good items stay live. A repeat with no
`by` is the counted form: code shows the first N rows with
`Runtime::set_count` and fills them itself (`capacity=` reserves rows up
front). Names inside the body are per-item local.

When the items need SELECTION (selected rows, a keyboard cursor,
activation) or SCROLLING, put the repeat inside a `List` instead of a
`Column` — there the row template's root must be a `ListItem`.

<!-- line row, state row -->
One Grid row — a lowercase structure word (never named; in the built page it is a plain `row` node between the Grid and its cells).
Cells walk the `cols=` signature left to right; `height=` goes on the row.

```gogo
Grid cols=[hug, fill] {
    row height=30 { Label k text="Name", font_size=14; Input v }
    row { skip; Label hint text="left track empty", font_size=12 }
}
```

<!-- line screen, state screen, state screen.portrait, state screen.landscape, state screen.portraitSmall, state screen.portraitMedium, state screen.portraitLarge, state screen.landscapeSmall, state screen.lotsOfSpace -->
Poses the view for the screen — two independent axes, one keyword:

- **Size class** — `when screen.<class> { ... }`: how much room there is.
  Five classes, fixed: `portraitSmall`, `portraitMedium`, `portraitLarge`,
  `landscapeSmall`, `lotsOfSpace`.
- **Orientation** — `when screen.portrait` / `when screen.landscape`
  (D265): which way the screen runs (landscape = wider than tall). Two
  values, fixed. A layout that asks "is it sideways?" keys the
  orientation; enumerating the landscape-ish classes instead silently
  catches big PORTRAIT tablets — `lotsOfSpace` covers both shapes.

The host program names both whenever the screen changes size
(`Runtime::set_screen`); nobody flips these from a button. No declaration
line; an unknown name is a build error listing both vocabularies.

```gogo
when screen.landscape {
    optionsPane.halign = left    // a posed alignment replaces the declared
    optionsPane.width = 280      // word only: declared margins and size stay
    optionsPane.margin_left = 60
    hintLabel.opacity = 0.5      // style props flip through the states
}

Layers stage {
    Panel optionsPane margin_left=60, margin_right=60, valign=top, height=200
    Label hintLabel text="rotate me", halign=center, valign=bottom
}
```

**One vocabulary per target (G3005).** A class and an orientation hold AT
THE SAME TIME, so one property, one node's placement, or one seat move
posed from both would be settled by file order alone, silently — that
mix is a build error. Say the intersection with the composed spelling
instead: `when screen.landscape screen.lotsOfSpace { ... }` (orientation
first, class second) — one condition, active only while both hold.

Independent of arrangements: a view can hold its expanded pose on a
rotated screen. Where both re-pin the SAME node, each contested key goes
to the block written LATER in the file (the two rank equal — one
condition each) and the other pose keeps its keys — and closing the
arrangement lands back on the screen pose, not on base. The whole rule:
more conditions win (a composed pair beats any single), equal count →
the later line in the file wins. Flips are instant by design (a rotation is the OS snapping
the window; `transition` rules don't apply).

A composed block holds only while BOTH its conditions do — `when expanded
screen.landscapeSmall { ... }` (arrangement first; the second slot takes a
class or an orientation), for a pose neither axis owns alone. It is more
specific than either half, so its keys win; either half dropping releases
it back to whichever single-axis pose still holds. Alignment keys are
legal here and in a plain arrangement `when`, timed or not: where a
`transition` rule times the arrangement, the box glides to its new anchor
over the rule's duration (the Godot addon refused that as G3004; the Rust
crate has no such error); the screen-first pair has no arrangement half
and is always instant.

A pose may also RESIZE any child — a `width`/`height`/`min_width`/
`min_height` written here behaves exactly as if the file had declared it,
for as long as the condition applies (D249), on flow and free children
alike; a posed `width`/`height` on a fill child stops it taking the
leftover, and the pose dropping restores the declared axis. A declared
`min_width`/`min_height` floor still clamps every posed size, and a posed
`min_*` replaces the declared floor. Margins on the children of a
`Column`, `Row`, `Flow`, `Grid` or `Tiles` stay build errors (G1014): the
parent seats its children. A posed alignment on a stack's child is
legal: it moves the child across the stack.

A `when` may also MOVE a node to a declared socket — `x.seat = sideSeat`
(see the seat card) — the one response that reparents. Legal from screen
whens, composed blocks and arrangement whens, timed or not (the Rust
crate has no G3003: under a timed arrangement the box glides to its
seat); `x.seat = home` sends it back while a more specific condition
holds. Contested seats follow the same rule as placement keys above.

The active class and orientation hold across a hot reload. A `screen.*`
condition also works in a style and in a node's own block
(`when screen.landscape opacity=0.5`), where it answers for that node.

<!-- line script, state script -->
RETIRED — the Godot addon's word: a widget's behavior was a GDScript file
there. A widget names its input behavior with `behavior` now:

```gogo partial
widget Knob $value=0, $min=0, $max=1 {
    behavior slider by $value in $min..$max   // or a behavior of your own
    ...
}
```

A `script` line is a build error pointing here (G0082); a widget that
takes its input in code has a `code` line and writes
`on:pointer=<Handler>` on a body node (plus `keys` for the groups it
wants).

<!-- line seat, state seat -->
An empty socket a `when` can move a declared node into —
`seat <name>` in the tree, `x.seat = <name>` in the response. Needed
because a margin can't reparent: the seat is the declared landing spot, so
the file tells the whole layout story (no code-behind RemoveChild/AddChild
half).

```gogo
Row {
    Column mainColumn {
        Rectangle recents color=#444444FF, 36x180
        // savedStack rests here, below the recents
        Column savedStack {
            Rectangle saved color=#888888FF, 36x36
        }
    }
    seat sideSeat                    // the landscape home, beside them
}

when screen.landscapeSmall {
    savedStack.seat = sideSeat
}
```

Rules (each one a build error when broken): a seat is EMPTY (its occupant
is declared in its own resting home) and takes a name; size words on its
line (`seat socket width=200`) size the socket, looks are refused —
it hugs to zero alone, to the occupant's minimum when occupied, fitting
the occupant to its full rect. A seat may sit under any parent, and so
may the occupant's resting home (a `Layers` as well as a `Row`). One
occupant per seat under one condition — two different arrangements are
exclusive, so their claims may share a seat; an arrangement claim and a
screen claim on one seat are legal too: while both hold, the later line
in the file wins. One occupant's `.seat` claimed by a
bare class `when` AND a bare orientation `when` refuses outright (G3005
— both hold at once and a node sits in one seat; compose them instead).
Gotcha: in a row with `spacing=N` an empty seat still costs ONE spacing
gap — zero wide, but a child slot. Bare rows have no gap (D244), and a
seat declared last leaves any gap trailing the visible content.

A move is legal from every top-level `when`: `when screen.<class>` /
`when screen.<orientation>`, the composed pairs
(`when <arrangement> screen.<class or orientation>`,
`when screen.<orientation> screen.<class>`), and a plain
`when <arrangement>`, timed or not. The node changes parent at once;
where a `transition` rule times the arrangement, its box glides from the
old spot to the seat over the rule's duration (the Godot addon refused
that with G3003; the Rust crate accepts it on purpose). Contested seats
follow the placement rule: more conditions win (a composed pair over a
single), equal count → the later line in the file. Dropping every
condition returns the node to its declared home, parent AND position.
Under a screen `when` or an untimed arrangement the move is instant; it
re-asserts on hot reload, and a view built after the class or
orientation was named starts seated.

```gogo
arrangement previewAbove             // no transition rule -> instant

when previewAbove {
    ball.seat = aboveSeat            // the host-driven move, one line
}

Row strip {
    Column ballHome {
        Rectangle ball color=#888888FF, 40x40
    }
    seat aboveSeat
}
```

`x.seat = home` is the reserved target: sit at the declared home — parent
and position — while THIS condition holds. Needed because a more specific
condition may want the node back where a less specific one moved it from:

```gogo
arrangement open

when screen.landscapeSmall {
    band.seat = barSlot        // rest: the band moves into the bar's slot
}
when open screen.landscapeSmall {
    band.seat = home           // open hides the bar — band back at its spot
}

Column page {
    Column homeCol {
        Rectangle band color=#444444FF, 120x30
    }
    Row bar {
        seat barSlot
        Rectangle dots color=#666666FF, 20x20
    }
}
```

`home` can't name a declared seat (a build error says so).

Not `slot`: a slot is where a widget's CALLER puts content at build time;
a seat is where a `when` puts an existing node at runtime.

<!-- line selected, state selected -->
"This one is chosen" — universal on every node, dormant until a provider
flips it: a toggle-mode button (`toggle=true`) holds it while ON, a
`choice`'s Radios carry it, `Check` and `Toggle` hold it while ON (Toggle
flips it live as the thumb crosses the middle), a `List` flips it on the
selected item's root. It persists until the next flip, unlike the
momentary `held`; a standing state of the whole screen is an
`arrangement`.

```gogo
style Chosen min_width=88, min_height=36 {
    transition any -> selected duration=0.1, easing=cubic_out
    when selected background=accent
}
Button muteButton .Chosen text="Mute", toggle=true
```

Inside a `List`, style the `ListItem` row root — the List drives the state
on the ROOT, so a `when selected` on a node inside the row never fires:

```gogo
style TaskLook { when selected background=accent }
List picker {
    empty { }
    repeat tasks by $item.id {
        ListItem .TaskLook { Label text=$item.title }
    }
}
```

<!-- line self, state self -->
In an animation played FOR a node — a style's `transition ... anim=x`,
a widget-scoped anim — `self` targets that node: the style can't know
its wearers' names, so `self` always means "the one this is happening
to". In plain view-level anims, target the node's real name instead.

```gogo
style Pressy min_height=36, min_width=120 {
    transition any -> held duration=0.15, easing=cubic_out, anim=squash
}
anim squash {
    self.scale to=0.95, duration=0.15
}
Column spacing=8 {
    Button go .Pressy text="Press me"
}
```

<!-- line signal, state signal -->
Declares what a widget tells the line that places it:
`signal <name>[(<type>)], …`. A node in the widget raises one with
`emit`, and the placement wires it to a handler of the page with
`on:<signal>=`.

```gogo
widget EditBar {
    signal saved, undone
    Row spacing=8 {
        Button save text="Save", on:activate=emit(saved)
        Button undo text="Undo", on:activate=emit(undone)
    }
}

EditBar tools on:saved=Save, on:undone=Undo
```

A signal carries at most one value, its type in parentheses:
`signal value_changed(f64)`. In a widget with no code the value comes
from the event that raises it, so the signal carries what the event
does: a Slider's `change` and `edit` (and those of a `behavior` root) a
number (`f64`, `f32`), a Check's or a Toggle's `change` on or off
(`bool`). A Button's tap carries nothing. Any other type (`i32`, a
struct of the app written by its full path, `crate::model::Pick`) comes
from the widget's code (`cx.emit`), G5007.

The page hears each wired signal as a variant of its `Handler`, with the
value: `Handler::VolumeChanged(0.5)`. A signal no placement wires goes
nowhere; one wired to `go(…)`, `toggle(…)` or `play(…)` runs the action
with no handler. A widget inside a widget passes its signal on with `emit`:
`CustomStepperWithInt32 stepper on:changed=emit(stepped)`, and the value keeps
its type.

A signal's name says what happened, in the widget's words
(`value_changed`, `undo_pressed`). An event word (`change`, `press`) is
refused (G0077): `on:change=` on a placement could not say which it
means.

<!-- line signals, state signals -->
RETIRED — the `signals` word is gone (G5010). It marked the node inside a
widget that an instance's `on:` line went to. A widget declares what it
tells the page with a `signal` line now; a node inside raises it with
`emit`, and the line that places the widget wires it:

```gogo
widget LabeledSlider $label="" {
    signal changed(f64)
    Column spacing=4 {
        Label text=$label, font_size=14
        Slider min=0, max=100, on:change=emit(changed)
    }
}

LabeledSlider sizeSlider label="Size", on:changed=SizeChanged
```

<!-- line skip, state skip -->
An empty Grid track — spells interior holes and the tracks a `row_span`
covers from above, so the bookkeeping stays visible.

```gogo
Grid cols=[60, 60] {
    row {
        Rectangle a color=red, height=24
        Rectangle tall color=blue, row_span=2
    }
    row {
        Rectangle b color=green, height=24
        skip                    // the span above owns this track
    }
}
```

<!-- line slot, state slot -->
Where a widget instance's children land. A body may also NAME slots
(`slot header { Label text="untitled" }`, the braces holding the default
content): an instance fills one with its own `slot header { ... }` child,
and its other children land in the bare `slot`.

```gogo
widget Card {
    Panel background=panel, corner_radius=6, padding=12 {
        slot
    }
}

Card { Label text="I fill the slot", font_size=14 }
```

<!-- line state, state state -->
In a widget: declares the widget's OWN states — what they mean is up to
the code, which raises and lowers them (`Runtime::set_custom`).

```gogo partial
widget Fader $value=0, $min=0, $max=100 {
    behavior slider by $value in $min..$max
    state clipping              // code: rt.set_custom(&page, fader, "clipping", true)
    ...
}

Fader vol { when clipping opacity=0.85 }   // styled like any state
```

Built-in names (`hovered`, `held`, ...) are reserved — opting into those is
`state_builtin`. Priority when several states hold: custom states sit between
`held` and `disabled`; among themselves a `when` on the instance beats
one a style or the widget's own body carries, and of two written in the
same place the later one wins.

At TOP level, `state` is the retired pose directive — declare an
`arrangement` instead.

<!-- line state_builtin, state state_builtin -->
In a widget: opts into RUNTIME-MAINTAINED states from the
built-in set — `hovered`, `focused`, `focus_within`, `disabled`, `held`,
`selected`. The runtime maintains them (hover's touch rules, focus order,
input blocking); nothing but the runtime writes them.

```gogo partial
widget Knob $value=0, $min=0, $max=1 {
    behavior slider by $value in $min..$max
    state_builtin hovered, focused, disabled   // focused: keyboard needs it
    ...
}
```

A `when` on a widget can name only what this line lists: any of the
six the line leaves out is a build error (G0036), on an instance and in
a style it wears — `hovered`, `focused`, `focus_within` and `disabled`
included. Listing `focused` also makes the widget reachable by Tab and
the arrows. `held` is maintained by the
runtime from the gesture bracket on the root (a behavior never flips it);
`selected` on a widget with a `behavior` line DERIVES from the value —
live, as a drag crosses the midpoint.

<!-- line style, state style -->
A named property bag worn with `.Name` (local props win). Holds `when`
condition responses and `transition` timing; `extends=` chains.

```gogo
style ToolButton min_height=36 {
    transition any -> held duration=0.05, easing=cubic_out
    transition held -> any duration=0.2,  easing=cubic_out
    when held background=white/0.13
}

Button paintButton .ToolButton text="Paint"
```

<!-- line template, state template -->
What each row looks like, written once: `template ListItem` in a List, `template TreeItem` in a Tree, `template Tab` in a Tabs or a Dock. The row's own line gives what differs, by the template's `$` names.

```gogo
List people width=240, height=120 {
    template ListItem $name="", $note="" {
        Column padding=6 {
            Label title text=$name, bold=true
            Label more text=$note, font_size=12
        }
    }
    empty { Label text="Nobody yet" }
    repeat rows by $item.id {
        ListItem name=$item.name, note=$item.note
    }
}
```

- `for_type=folder`, first on the line, makes it the template of the rows with `type=folder`: one template for each sort of row.
- `for_layout=Column` makes it the one while the rows lie that way.
- `template More` in a Toolbar is the "…" button for the tools that don't fit.

<!-- line text_theme, state text_theme, property text_theme, part h1, part h2, part h3, part h4, part h5, part h6, part code, part link, part quote, part code_block, part quote_bar, part rule, part list, part picture, part table, part task -->
The looks of a rich text's parts, written once: its headings (`h1` to `h6`), `code`, `link`, `quote`, list bullets and tasks' boxes (`task`), and on a Document its blocks of code (`code_block`), quote bars, rules, list indents, pictures and tables. A part it writes nothing for keeps gogo's look, made from the text's own size and color. A page picks one with `theme { text_theme = Reader }`, a box with `theme text_theme=Reader`, a Label or a Document with `text_theme=Reader`; the nearest pick wins.

```gogo
text_theme Reader spacing=12 {
    h1 font_size=28
    link font_color=#2060FF, underline=false
    code_block background=#F2F2F2, corner_radius=6, padding=10
}

text_theme Night extends=Reader {
    h1 font_color=#FFD27A
}

theme {
    text_theme = Reader
}

theme dark {
    text_theme = Night
}

View notesPage {
    Document notes width=fill, height=fill
}
```

`extends=` starts from another text theme's words. `theme dark { text_theme = Night }` gives the dark variant its own; a text theme is never named like a variant (G6007).

<!-- line theme, state theme -->
Three shapes, one keyword. Top level: `theme { }` holds document defaults,
`theme dark { }` a variant that wins while active. Inside a node's body:
`theme font_size=15` is the PROPAGATING subtree default: every Label
below with no `font_size=` of its own takes it.

```gogo
$accent = #E51400
theme dark {
    $accent = #FF6B4A     // wins while the variant "dark" is active
    red = #FF5C49         // built-in color keywords remap too
}

View root {
    theme font_size=15    // every descendant Label without its own size
    Column spacing=6 {
        Label themed text="reads the subtree default"
        Rectangle stripe color=$accent, size=140x10
    }
}
```

<!-- line then, state then -->
The sequencing connective: `then` starts this anim step AFTER the previous step — and everything `and`-joined to it — completes (autoreverse's way back included). A group placed by reference (`after=<group>`) stands outside this order: a `then` written after it waits for the step before that group, not for the group. Shift the start with `offset=` (negative overlaps the previous step's tail); a bare timed wait in the chain is the `delay=` step.

```gogo
anim toast {
    plate.translate.y from=40, to=0, duration=0.25, easing=back_out
    then delay=2
    then plate.opacity to=0, duration=0.2
}
Panel plate background=panel, padding=10, on:show=play(toast) {
    Label plateText text="saved", font_size=14
}
```

<!-- line toggle, state toggle -->
`on:<event>=toggle(arrangementName)` flips between the pose and base —
the disclosure button: press expands, press again collapses (from a
different pose it goes to the named one). Keep the button MOMENTARY and
style it through the pose; button `toggle=true` next to `toggle(pose)` is
two separate on/off states that drift apart.
`toggle(base)` is a build error (G0050) — `go(base)` returns home.

```gogo
arrangement expanded
transition duration=0.2, easing=cubic_out
when expanded {
    bar.height = 120
    moreButton.rotate = 180   // the chevron points back up
}
Layers stage width=240, height=200 {
    Rectangle bar color=accent, width=200, height=50, halign=center,
        valign=top
    Button moreButton text="v", min_width=88, halign=center,
        valign=bottom, on:activate=toggle(expanded)
}
```

<!-- line transition, state transition -->
How a condition flip FEELS — duration/easing (and optionally `anim=`)
for the standing values a `when` declares. Control scope times one side
at a time; arrangements are timed at the top level.

```gogo
style ToolButton {
    transition any -> held duration=0.05, easing=cubic_out
    transition held -> any duration=0.2,  easing=cubic_out
    when held background=white/0.13
}
arrangement expanded
transition base -> expanded duration=0.25, easing=expo_out
Button toolButton .ToolButton text="press me", min_height=36,
    on:activate=go(expanded)
```

A rule alone subscribes its endpoint state (D182) — a press pulse needs
no standing `when held` response:

```gogo
anim nudge { self.scale to=0.95, duration=0.1, autoreverse=true }
Button saveButton text="Save" {
    transition any -> held anim=nudge
}
```

<!-- line uses, state uses -->
Brings another file's theme values, styles, widgets and anims into scope.
A style or a widget defined again later replaces the earlier one; a
`$value`, an anim or an arrangement defined twice is a build error (G6002,
G0030, G0033). Paths are relative to THIS file.

```gogo partial
uses "styles/theme.gogo"
uses "widgets.gogo"
```

<!-- line when, state when -->
Standing values for as long as a condition applies. In a style or node
block the condition is a state of the node (`held`/`hovered`/`focused`/
`disabled`/`selected`); at the top level it's a declared arrangement (a
view pose — margin overlays there need free `Layers` children; size keys
pose any child and behave exactly as if declared, D249), a screen size
class or orientation (`when screen.landscapeSmall { ... }`,
`when screen.landscape { ... }` — see the screen card), or two composed
(`when expanded screen.landscapeSmall { ... }` arrangement first;
`when screen.landscape screen.lotsOfSpace { ... }` orientation first —
each applies only while BOTH do).

```gogo
style ToolButton {
    when held background=white/0.13, scale=0.97
}
arrangement expanded
when expanded {
    bar.height = 90     // top level: node.prop pairs, dots from the root
}
Layers stage width=220, height=160 {
    Rectangle bar color=teal, width=200, height=50, halign=center,
        valign=top
    Button goButton .ToolButton text="expand", min_height=36,
        halign=center, valign=bottom, on:activate=go(expanded)
}
```

<!-- line widget, state widget -->
A reusable part: `$params` with defaults, one body root, `slot`s where an
instance's children go, and a `signal` line for what it tells the page
that places it. A node inside raises a signal with `emit`; the line that
places the widget wires it to a handler with `on:<signal>=`.

```gogo
widget LabeledSlider $label="", $min=0, $max=100 {
    signal changed(f64)
    Column spacing=4 {
        Label text=$label, font_size=14
        Slider min=$min, max=$max, on:change=emit(changed)
    }
}

LabeledSlider sizeSlider label="Size", min=1, max=300,
    on:changed=SizeChanged
```

Lines beside the root say what else a widget does: `behavior` (a finger
moves its value), `state_builtin` and `state` (its states), `keys` (the
keys it takes), `code` (a Rust struct of its own). A `$value` on the
`widget` line is a live value: a behavior, the widget's code or the
page's code moves it, and every property that reads it follows. Scoped
`anim` and `style` directives sit beside the root too.

A signal no placement wires goes nowhere. A Button, Check, Toggle,
Slider or Input in a widget with no `on:` line sends nothing, and the
build warns (G5009).

<!-- property accessibility_name, step accessibility_name -->
What a screen reader says for a box. Needed where there are no words: a button with a picture alone, a slider with no Label before it.

```gogo
Row spacing=8 {
    Button undo text="↶", 44x44, accessibility_name="Undo"
    Label title text="Volume", valign=center
    Slider volume width=120, value=40
}
```

A box with words is called by them, and a control after a Label by that Label: the slider here is "Volume" already. Say what it does ("Undo"), not what it looks like.

<!-- property after, step after -->
Sequencing by NAME — the escape hatch for dependencies that CROSS the `and`/`then` flow: `group d after=b { }` starts d when group b's chain completes (its longest line, autoreverse's way back included), no matter what else is running. A referenced step stands alone — no connective; the reference IS its placement, and a connective plus `after=` on one step is an error (two placements). Only named `group`s can be referenced; names are anim-flat (forward references legal, wrappers reachable-into), unknown names and cycles refuse at build. To overlap the anchor's tail, add `offset=` (`after=b, offset=-0.05`).

```gogo
anim openMenu {
    group dim { backdrop.opacity to=0.6, duration=0.15 }
    and group drop {
        menu.translate.y from=-40, to=0, duration=0.25, easing=back_out
    }
    then menu.opacity from=0, to=1, duration=0.2
    group nudge after=dim { backdrop.scale to=1.02, duration=0.1 }
}
Layers stage width=200, height=140, on:show=play(openMenu) {
    Rectangle backdrop color=black/0.5, width=fill, height=fill
    Panel menu background=panel, padding=10, halign=center, valign=top,
        margin_top=12 {
        Label menuText text="menu", font_size=15
    }
}
```

<!-- property align, step align -->
Where a `Popup` sits along the side it opens on: `start`, `center` or
`end`. Unwritten: `center`.

```gogo
View page {
    Button more {
        Label text="More"
        Popup hint side=top, align=end {
            Label text="More choices"
        }
    }
}
```

- Along a `top` or `bottom` side: `start` puts the left edges in line,
  `end` the right edges.
- Along a `left` or `right` side: `start` puts the top edges in line,
  `end` the bottom edges.
- `center` puts the two middles in line.

<!-- property allow, step allow -->
Which axes a `Scroll` pans — `vertical`, `horizontal`, or `both`. Without it a Scroll pans down only, and only when its height is no bare `hug` (a `hug` height is content-sized: nothing to scroll). With it, `allow=` owns BOTH axes — the listed ones scroll, the rest are off. That is the word for a strip that pans sideways (`allow=horizontal`) or a picture that pans both ways (`allow=both`).

```gogo
Scroll page height=120, allow=vertical, bars=never {
    Column spacing=8 {
        Label text="row one"
        Label text="row two"
    }
}
```

The axis left out holds the content to the Scroll's size: with `allow=vertical`, or no `allow=`, a `fill` column is exactly the Scroll's width, so wrap text wraps on screen and one line too long to wrap is cut at the edge on its own.

Naming a bare `hug` axis is a build error (G1020): a side that pans asks its parent for no room, so the Scroll would be 0 long there. A capped hug axis (`width=hug, max_width=300`) is fine to name: it scrolls past its cap (see `max_width`). Leaving a capped axis OUT of a written `allow=` is the same error: what the cap cuts could not be reached.

`Scroll` only. A `List` picks its axis with `layout` (`layout Row` pans sideways); other nodes don't scroll.

<!-- property angle, step angle -->
Aims a LINEAR Gradient — the CSS compass: 0 = to top, 90 = to right,
degrees clockwise. Round fills have no direction (`angle=` on one is an
error); on a linear fill, spelling both `angle=` and `from=`/`to=` is an
error.

```gogo
Row spacing=8 {
    Gradient up    angle=0,  stops=[charcoal, accent], width=70, height=40
    Gradient right angle=90, stops=[charcoal, accent], width=70, height=40
}
```

<!-- property anim, step anim -->
On a `transition` rule: choreography played WITH the flip (`anim=pop`).
The condition ending cancels it and puts what it moved back at once.
One writer per property: an `anim=` here may not drive a property a
`when` in the same scope also holds — pick the held value or the
choreography.

```gogo
arrangement expanded
transition base -> expanded duration=0.25, anim=pop
anim pop { card.scale to=1.05, duration=0.2 }
when expanded {
    card.height = 90
}
Layers stage width=220, height=140 {
    Panel card background=panel, padding=10, width=200, height=60,
        halign=center, valign=top {
        Label cardText text="poses", font_size=15
    }
}
```

<!-- property areas, step areas -->
The Grid's placement-by-NAME form (CSS grid-template-areas with heights
riding each row): one quoted string per row — area names + `: height`
after the colon (REQUIRED on every row; `row_height=` belongs to the row
form); `.` marks an empty region; every area must be one contiguous
rectangle. Children bind by NODE NAME; an unbound area is a warning.
Heights are literals here ($refs need the row form). One Grid uses
cols= + row blocks OR areas=, never both.

```gogo
Grid cols=[90, fill], height=200,
    areas=["header header : 40",
           "nav    body   : fill"] {
    Rectangle header color=charcoal
    Rectangle nav    color=teal
    Rectangle body   color=purple
}
```

<!-- property aspect, step aspect -->
The shape of this node's OWN rectangle — the space layout gives the
node itself, not the Panel or Column holding it — as a relation between
its two axes: width/height as one number (`aspect=1` square,
`aspect=1.78` 16:9), or `natural` — an `Image` bitmap's own ratio. One
rule: **the axis you spelled drives, the axis you didn't is derived.**
`width=fill, aspect=1.78` — height follows whatever width turns out to
be, live across resizes. Both axes `fill` + aspect = the largest
ratio rectangle that fits the space the parent offers, centered (WPF
Uniform — the color-wheel shape). Both axes spelled + aspect is an
error (drop one); `hug` and `max_*=` don't combine with it (v1).

Numbers solve under free parents (Layers / slot).
`aspect=natural` works by the picture instead: the Image's MINIMUM follows
the bitmap's ratio from the driving axis (the WPF UniformToFill
measure) — works under containers and free parents alike. The layout
asks the host for the picture's size (`TextMeasure::image_size`): until
the host knows it (a `loading=lazy` picture it has not measured yet) the
Image has no ratio to follow and gets no height from it. Nothing
spelled: width drives.

```gogo
Layers {
    Rectangle wide color=#4488CCFF, width=fill, aspect=1.78,
        margin_left=12, margin_right=12
    Rectangle square color=#CC8844FF, width=fill, height=fill, aspect=1
}
```

```gogo
Tiles cols=2 {
    Panel a background=#222222FF { Image source="res://icon.svg", aspect=natural }
    Panel b background=#444444FF { Image source="res://icon.svg", aspect=natural }
}
```

<!-- property automatic, step automatic -->
# Automatic slots: restyle any part of a widget without breaking it

A slider is made of pieces:

- the **track** — the long bar
- the **progress** — the colored part showing how far along you are
- the **thumb** — the little circle you drag

In gogo, each piece is written with the `slot` keyword, and slots are the parts styles can reach — as `slot.` paths on the style line. A slot region takes placement (`width`/`height`/`halign`/`valign`/margins) and the box family (`background`/`corner_radius`/`border_*`/`padding`):

```gogo partial
style Chunky for=Fader, slot.thumb.width=32, slot.thumb.height=32
```

(`Fader` is the widget built just below.)

Size, background, corners — a style can set all of that. But there is one thing about the thumb no style may set: where it sits on the track.

## Why the thumb's position is off-limits

The thumb's position isn't decoration — it's how the slider shows you its value. If the value is 30%, the thumb sits 30% of the way along the track.

Now imagine a style could write it. Someone ships a theme with `slot.thumb.halign=left` in it. Every slider wearing that theme now has its thumb glued to the track's left edge. The value can be anything — the thumb's at the left. You drag it with your mouse, it snaps back. The slider still works inside, but you can't see the value and you can't really change it. The theme author didn't mean to do that, but they just broke every slider in the app.

Same with the progress part: its width *is* the value. Let a style set it, and you have a picture of a slider instead of a slider.

So a widget needs a way to say, for each part: styles can change anything about this part except this one thing — gogo will automatically update that one, from the widget's value.

## `automatic=` marks the property the widget's value drives

Here is a slider built from scratch — call it Fader. In the widget's declaration, the coupling goes on the slot line, fully spelled:

```gogo
widget Fader $value=0, $min=0, $max=100 {
    behavior slider by $value in $min..$max
    state_builtin held
    transition duration=0.12, easing=cubic_out
    Layers {
        slot track width=fill, height=24 {
            slot progress automatic=length by $value in $min..$max {
                Rectangle color=#4488FFFF
            }
            slot thumb automatic=position by $value in $min..$max {
                Circle 12x12, color=#FFFFFFFF
            }
        }
    }
}
```

Each coupling line reads complete: the kind after `automatic=` says what the part does (grow, slide), `by $value` names which value drives it, and `in $min..$max` says where that value's ends sit — at `$min` the progress is empty and the thumb at the start, at `$max` full and at the end. All three pieces are required; nothing about the coupling is left for you to remember from a manual.

That line does two things for you.

First, gogo now updates those parts by itself. Value at zero: the progress part has no width, the thumb sits at the start. Value at max: progress covers the track, thumb at the end. Drag with your finger and they follow instantly; set the value from code and they glide over smoothly, through the widget's `transition` rule. You never write that movement code — `automatic=` is the movement code.

Second, if a style sets one of those properties anyway, it doesn't build:

```text
ui/theme.gogo:1: error G3002: slot 'thumb' moves by itself — `halign=` is the driver's to write
```

The theme author from before finds out the moment they build, with a message pointing at the exact line — instead of shipping the theme and getting bug reports about sliders that won't drag.

## Build one: a progress bar

A progress bar is the simplest widget with an automatic slot — a track, and a progress part that grows with the value:

```gogo
widget Progress $value=0, $min=0, $max=100 {
    transition duration=0.12, easing=cubic_out
    Layers {
        slot track width=fill, height=8, background=#33333366 {
            slot progress automatic=length by $value in $min..$max {
                Rectangle color=#4488FFFF
            }
        }
    }
}
Progress dl 200x8, value=30
```

A progress bar takes no input, so it has no `behavior` line. Its `$value` is still a live value: the page's code moves it (`Runtime::set_value`), and the fill glides over through the `transition` rule. And nowhere is there a "when the value changes, set the width" function — `automatic=length` is that code.

Now style it. Everything except what the value drives is open:

```gogo partial
style Thicc for=Progress, slot.track.height=16
style Dark for=Progress, slot.track.background=#222222FF
```

Taller, or darker — and it still works, because neither style touched the driven property. Two things a style can NOT do:

Recolor the Rectangle inside the progress slot — content isn't the region. Restyling content IS filling, so bring your own node at the use site instead:

```gogo partial
Progress dl 200x8, value=30 {
    slot progress { Rectangle color=#44CC88FF }
}
```

And write the driven property:

```text
ui/theme.gogo:1: error G3002: slot 'progress' moves by itself — `width=` is the driver's to write
```

Gogo caught it before it could break a single progress bar. That's the whole system: the declaration says who updates what, styles change everything else freely, and the compiler referees.

## Why it says `length`, not `width`

A kind names what the value *does* to the part, not a property. On a horizontal widget, "grows with the value" means width; on a vertical one it would mean height. Because the declaration says `length`, one style serves both orientations without mentioning either — today's widgets run horizontal, and the vocabulary is already right for vertical when it arrives. Same for `position`: it claims the whole "where it sits" family (alignment, margins) along the travel axis, not one property name.

## The five kinds, and the forms at a glance

```gogo
slot fill  automatic=length by $value in $min..$max
slot thumb automatic=position by $value in $min..$max
slot mark  automatic=presence by selected
slot wedge automatic=arc(from=-135, sweep=270) by $value in $min..$max
slot dot   automatic=angle(from=-135, sweep=270) by $value in $min..$max
```

Two grammar rules cover all five: parens after the kind carry the kind's own config (only the radial kinds have any, and `from=`/`sweep=` are required there — nothing defaults invisibly), and `by` carries the driver — a `$param` with its `in` range for the four value kinds, a state name for `presence` (a bool has no range). Each kind takes over specific properties of its slot, which styles then can't touch:

- **`length`** — the part grows and shrinks with the value. That's a progress bar's fill.
  *Takes over:* its extent along the travel axis (`width`, `size`). Thickness stays yours — a fatter bar is a style choice (`height`).
- **`position`** — the part slides along with the value. That's the slider thumb.
  *Takes over:* placement along the travel axis (`halign`). Size stays yours — a bigger thumb is a style choice.
- **`presence by selected`** — the part only exists while the named state is on. That's the checkmark in a checkbox: there when `selected`, gone when not. And the mark still plays its `on:show` and `on:hide` anims, so it can fade or pop instead of blinking.
  *Takes over:* whether the part exists at all (`visibility`) — showing and hiding it is the widget's job.
- **`arc(from=…, sweep=…)`** — a pie-slice-shaped window opens wider as the value grows. This one's for round progress: you put a full ring inside the slot, and the window reveals more and more of it.
  *Takes over:* the window itself (`from`, `sweep`). The ring inside is fully yours (it's content — fill it).
- **`angle(from=…, sweep=…)`** — the part moves around a circle's edge with the value. That's the little dot on a volume knob.
  *Takes over:* the part's seat on the rim (`from`, `sweep`). Size, color, shape of the dot: still yours.

## Loops are animations, not automatic

There is no kind for a spinner going round or a caret blinking, on purpose. The rule that decides: **if the geometry displays data, it's `automatic=`; if it's presentational motion, it's an animation.** A spinner and a caret display nothing — no value you could read or drag — so they use the anim channel, which already loops: `anim spin repeat=forever { self.rotate …, duration=1.2 }` for the spinner, an opacity loop for the caret. An indeterminate progress bar is the same call: "still working" is a state, not an amount — a `when` shows the marquee part and a `repeat=forever` anim moves it. And when something loops *and* means something — a clock face's second hand — the meaning is a value, so it's data again: a Clock widget with `$value=0, $min=0, $max=60` and `automatic=angle(from=0, sweep=360) by $value in $min..$max`, with your code writing the seconds into `value` on a timer.

## One more: a knob, to see `arc` and `angle`

The round ones are more fun. A volume knob is a circle with a progress arc and a dot that moves around the rim:

```gogo
widget Knob $value=0, $min=0, $max=1, min_size=48x48 {
    transition duration=0.15, easing=cubic_out
    Layers {
        Circle color=#333333FF
        slot track width=fill, height=fill {
            slot progress automatic=arc(from=-135, sweep=270),
                    by $value in $min..$max {
                Arc thickness=4, color=#4488FFFF
            }
            slot thumb automatic=angle(from=-135, sweep=270),
                    by $value in $min..$max {
                Circle 8x8, color=#FFFFFFFF
            }
        }
    }
}
```

(The radial lines run long, so they wrap at a trailing comma — gogo's one line-continuation mechanism; the `by` clause picks up on the next line.)

This knob shows a value that code sets. To turn under a finger it needs a `behavior` line: turning is not what the stock `slider` behavior does, so that is a behavior the host program registers (the `behavior` card).

`from=` and `sweep=` are degrees on the compass, the dial an `Arc` is drawn on: 0° points up and positive turns clockwise. Value at min: the dot sits at `-135` — lower-left, the 7:30 mark on a clock face. The value sweeps it 270° clockwise to the 4:30 mark — the classic amp-knob range; at half, the dot points straight up. The arc's wedge opens over the same range, and it clips hits too: taps only land on the revealed part.

## Two placement rules the compiler holds you to

- A `length`/`position` slot lives in a free host — a `Layers` or another slot region — never directly in a `Column`/`Row`/`Grid`. Those measure their children, and a value that rewrites child geometry would re-run that measurement on every frame of a drag. Gogo refuses at build (G5105) and says where to seat it.
- A `position` slot is as wide as its content, so `width=fill` content gives it no width at all. Gogo refuses that too: size the content (`width=20`) or the slot line (`slot thumb width=20`).

## Why you can't add your own kinds

You might want a sixth kind — some custom formula from value to property. Gogo doesn't allow it:

```text
ui/knob.gogo:4: error G5107: unknown automatic kind 'sparkle' — the set is closed: length, position, presence, arc, angle
```

Because the list is fixed, gogo knows exactly which properties each kind owns, so when it reads a style it can say for certain: "this line touches a property the widget's value drives — error, here's the line." If widgets could claim any property through any formula, gogo couldn't tell what's claimed and what's free. Style mistakes would stop being build errors and become weird behavior you debug at runtime — and to know what's safe to style, you'd have to read the widget's insides. If a new kind ever earns its place, that's a deliberate language change, made when a real consumer shows up to pin its design.

## `automatic=` needs a widget with a value or states

A widget with no `$value` and no states has nothing for the part to follow:

```text
ui/card.gogo:2: error G5107: `automatic=` is automatic geometry — it needs the widget's value or its states to drive it: declare `$value` on the widget (`widget Gauge $value=0, $min=0, $max=1`), or a `state` line for `automatic=presence`
```

## Recap

- Widgets are built from `slot`s; styles restyle the regions (placement + the box family) and use sites fill the content.
- A slot line can mark one aspect `automatic=` — gogo updates it from the driver, and a style that touches it gets error G3002 at build. That's how any style stays safe on any widget.
- Every coupling is fully spelled: the kind (config in its parens), `by` the driver, `in` the range — `automatic=length by $value in $min..$max`. The line reads complete with nothing remembered from a manual.
- The kinds (`length`, `position`, `presence`, `arc`, `angle`) name what the value does, not a property — so one declaration serves both orientations. Loops that display no data are animations, not automatic.
- You get movement, dragging, and gliding for free. `automatic=` is the behavior; you just declare it.

You now know enough to build a progress bar, a slider, a checkbox mark, or a knob — and to style any of them without fear.

<!-- property autorepeat_after_sec, step autorepeat_after_sec, property autorepeat_per_sec, property autorepeat_speed_up_sec -->
A Button that repeats while it is held: the "+" of a number, an arrow that scrolls. `autorepeat_after_sec=` is how long the press lasts before it repeats, `autorepeat_per_sec=` how often it repeats then. `on:autorepeat=` hears each time.

```gogo
Button plus text="+", 40x40, autorepeat_after_sec=0.5,
    autorepeat_per_sec=[5, 30], autorepeat_speed_up_sec=0.9,
    on:activate=StepUp, on:autorepeat=StepUp
```

`autorepeat_per_sec=10` keeps one pace. `[5, 30]` starts at 5 a second and goes up to 30, in the seconds that `autorepeat_speed_up_sec=` says.

<!-- property autoreverse, step autoreverse -->
Plays the journey out and straight back (WPF AutoReverse) — pulse, breathe, pop. A step word: on a property line it doubles that line; on a `group` it distributes to every line inside (a line's own setting wins). `then` and `after=` wait for the return leg too. Pair with the header's `repeat=forever` for ambient loops.

```gogo
anim pulse repeat=forever {
    dot.scale to=1.25, duration=0.5, autoreverse=true
}
Circle dot width=24, height=24, color=accent, on:show=play(pulse)
```

<!-- property background, step background -->
The box's fill color — it RECOLORS, never reshapes. Panels (and `View`
roots) start as a blank canvas: nothing draws until a key says so.
A Button starts with a default plate (dark gray, 60% opaque);
`background=` changes only its color and leaves the corner radius and
borders as written. A Button has no press feedback of its own, with or
without `background=`: it is yours to author with `when held background=`.
Inside `when held` the tween starts from the button's resting color and
hands back when the press ends. Text color is `font_color=`; a
`Rectangle`/`Circle` fill is `color=`.

```gogo
Panel plate background=charcoal, corner_radius=6, padding=10 {
    Button okButton text="OK" {
        when held background=white/0.13
    }
}
```

<!-- property bars, step bars -->
When the scroll bar of a `Scroll` (or a `List`) shows. `auto` (default): it lies over the content and takes no room, fades in while the mouse is over the box or the box scrolls, and fades out after. `never`: hidden; the axis still pans — the handheld look. `reserve`: comes and goes as `auto` does, beside the content, in room that is held for it at all times. `always`: in that room, and always there.

```gogo
Scroll page height=120, bars=never {
    Column spacing=8 {
        Label text="glides with no bar"
    }
}
```

`bars=` never picks WHICH axes scroll — that is `allow=` or the sizing triad on a `Scroll`, `layout` on a `List` (`List picker bars=never { ... }` is about the List's own bar). On a non-scrolling axis it is inert.

Per-axis bar policy (auto vertical, hidden horizontal) is the one thing the word can't say.

<!-- property bold, step bold, property italic -->
`bold=true` makes a box's own words bold, `italic=true` makes them lean. In a `when` they change nothing but the letters: the box keeps the room of its bold words, so a tab that turns bold moves no other.

```gogo
Column spacing=6 {
    Label title text="Brushes", bold=true
    Label note text="Not saved yet", italic=true
}
```

The words are the box's own: a Label in a bold Button writes its own. A few words of a text are bold with stars: `text=rich"A **big** one"`.

<!-- property border_color, step border_color -->
The box's border stroke color — pairs with `border_thickness` (neither
draws alone on a blank panel until both say so; the border can never
paint over content because padding stacks inside it). On a `Circle` the
pair strokes the RING instead (inward — it never overflows the box).

```gogo
Row spacing=10 {
    Panel framed background=panel, border_color=accent, border_thickness=2,
        padding=10 {
        Label framedText text="framed", font_size=14
    }
    Circle ring width=44, height=44, border_color=accent, border_thickness=2
}
```

<!-- property border_dash, step border_dash -->
Makes a box's border dashes: the first number is how long a dash is, the second the room after it, and so on round the box. They count in thicknesses: `[4, 2]` on a border 2 thick is a dash of 8, then 4 of room. `[3]` is a dash and a gap alike.

```gogo
Panel drop 200x80, border_color=accent, border_thickness=2,
    border_dash=[4, 2]
```

It needs `border_thickness=` and `border_color=`: with no border there is nothing to cut.

<!-- property border_thickness, step border_thickness -->
The box's border stroke width (epx) — pairs with `border_color`. Content
sits `border_thickness + padding` from the edge, so a border never paints
over content. Fractional values keep their declared thickness, in layout
math and in the painted stroke alike. On a `Circle` it
strokes the ring (inward).

```gogo
Panel outlined background=panel, border_color=border, border_thickness=1.5,
    padding=10 {
    Label outlinedText text="outlined", font_size=14
}
```

<!-- property bullet, step bullet -->
In a `text_theme`, on `list`: the sign before each item of a list. `•` when not written. It is the same in every language, so it takes no translation key.

```gogo
text_theme Reader {
    list bullet="–", indent=20
}

View page {
    Document notes width=fill, height=fill, text_theme=Reader
}
```

<!-- property capture_mouse, step capture_mouse -->
Gives a `Surface` the mouse with no place: the cursor is hidden and
held, and the mouse's moves do not stop at the edge of the screen. A game
turns its camera that way, a 3D editor turns a model.

```gogo
Surface world draw=gpu, depth=true, width=fill, height=fill,
    interactive=true, on:pointer=turn, on:hover=turn, on:wheel=zoom,
    capture_mouse=true
```

- True or false like any other such word: the file's line, a `when` or
  the code writes it. Code writes true when play starts and false at a
  pause.
- In effect only while the word is true, the Surface's page is the top
  page, and the window has the keyboard. A page that opens over it (a
  pause menu) has the cursor with no code; when that page leaves, the
  Surface has the mouse again.
- While in effect, everything the mouse does goes to this Surface: a
  move with no button down to `on:hover=`, a move with one down and each
  button to `on:pointer=` (every button: `mouse_buttons=` is not read),
  the wheel to `on:wheel=`.
- A sample's `dx` and `dy` are then the mouse's own counts, before the
  system speeds a cursor up: multiply them by your own sensitivity. Every
  move the mouse reports is one event.
- With no cursor the user can press no button. Give them a key that ends
  it (Esc is the back request).
- One Surface of a page at a time: the first in the file whose word is
  true. On a device with no mouse the word does nothing.

<!-- property caret_line_color, step caret_line_color -->
The color behind the line the caret is on, in a `Document` with `editable=true`. Take a faint one: the words lie over it.

```gogo
Document code width=fill, height=fill, editable=true, line_numbers=true,
    caret_line_color=#FFFFFF0D
```

While words are selected no line is marked.

<!-- property cells, step cells -->
How wide the cells of a `Tiles` are. `lattice`, the default: all alike, in columns that line up. `natural`: each as wide as what is in it, and a row goes on in the next one where no more fits, as words do.

```gogo
Tiles tags cols=4, cells=natural, spacing=6, width=220 {
    Label art text="art", padding=6
    Label music text="music for games", padding=6
    Label code text="code", padding=6
}
```

<!-- property clip_contents, step clip_contents -->
With `clip_contents=true` what reaches past the box's edge is cut off, and takes no press there. Without it, a box draws what is in it whole.

```gogo
Panel frame 120x60, clip_contents=true, background=panel {
    Label big text="Much too wide for it", font_size=30
}
```

A `Scroll`, a `List` and a `Document` cut what they hold already. A long text has `clip_text=`.

<!-- property clip_text, step clip_text -->
Where a Label's text is cut when it is too long for its box. `end` cuts it at the edge. `path` keeps the name of a file and takes folders out of the middle: `art/…/hero.png`.

```gogo
Column width=160, spacing=6 {
    Label title text="A very long name for a level", width=fill, clip_text=end
    Label file text="res://art/people/heroes/hero.png", width=fill,
        clip_text=path
}
```

A cut Label asks for no width, so a long name doesn't push its neighbors away. In a `Row` it is as wide as its words while there is room.

For a text that goes on in the next line, write `wrap=true`. `clip_text=none` is for a `when` that ends the cut.

<!-- property col_span, step col_span -->
A Grid cell prop: cover N tracks to the right (plain WPF ColumnSpan, no
coordinates). Spans past the last column are build errors (WPF silently
clamps). Overlapping spans are unrepresentable by design — a whole-grid
overlay is a `Layers` sibling instead.

```gogo
Grid cols=[60, fill, 60] {
    row height=24 {
        Rectangle a color=teal
        Rectangle b color=purple
        Rectangle c color=orange
    }
    row height=30 {
        Rectangle wide color=accent, col_span=3
    }
}
```

<!-- property color, step color, property color.a -->
The fill of nodes that OWN a plain color — `Rectangle` and `Circle`,
whose fill IS their color; also an `Arc`'s stroke and the filled part of
a `Slider`. On anything else it errors and points to the
right channel: text is `font_color=`, a box fill is `background=`, a
`Gradient` paints its `stops=`, a whole-control fade is `opacity=`.

```gogo
Row spacing=10 {
    Rectangle swatch color=teal, size=60x28
    Circle    dot    color=accent, width=28, height=28
}
```

<!-- property cols, step cols -->
The Grid's track signature — every row is checked against it. Tracks are
the sizing triad: epx numbers, `hug` (max cell minimum), `fill(n)`
(weighted share of the leftover). There is no `rows=` list: row heights
come from each `row` block. Weights belong to TRACKS — `width=fill(2)` on a
cell errors and routes here.

```gogo
Grid cols=[hug, fill, 60] {
    row height=30 {
        Label nameLabel text="Size", font_size=14
        Rectangle bar color=accent
        Label valLabel text="80", font_size=14
    }
}
```

<!-- property commit_on_enter, step commit_on_enter -->
In an `Input` with `multiline=true`: Enter is done with the text (`on:change=` hears it), and Shift+Enter starts a line, as in a chat. Without it, Enter starts a line and Ctrl+Enter is done.

```gogo
Input message width=240, multiline=true, commit_on_enter=true
```

<!-- property corner_radius, step corner_radius, property corner_radius_top_left, property corner_radius_top_right, property corner_radius_bottom_right, property corner_radius_bottom_left -->
Rounds the box's corners (epx) — one knob of the box family (`background` / `corner_radius` / `padding` / `border_*`), each changing exactly its one thing. A `Circle` has no box to round — its error names what a Circle has instead: `color=` and a ring (`border_thickness=`, `border_color=`).

```gogo
Panel card background=panel, corner_radius=10, padding=12 {
    Label cardText text="rounded card", font_size=15
}
```

Each corner also has its own key — named, so there is no corner order to memorize: `corner_radius_top_left`, `corner_radius_top_right`, `corner_radius_bottom_right`, `corner_radius_bottom_left`. The uniform writes all four corners, a per-corner key writes one, and later on the line wins — exactly how `padding` and `padding_left` layer. A sheet docked to the screen's bottom edge rounds only its top:

```gogo
Panel sheet background=panel, corner_radius=12,
        corner_radius_bottom_right=0, corner_radius_bottom_left=0,
        padding=12 {
    Label sheetText text="bottom sheet", font_size=15
}
```

<!-- property dash, step dash -->
Makes an `Arc`'s line dashes: how long a dash is, then the room after it, both in thicknesses of the line: `[3, 2]` on a line 4 thick is a dash of 12, then 8 of room.

```gogo
Arc busy 48x48, sweep=270, thickness=4, color=accent, dash=[3, 2]
```

A box's border has `border_dash=`.

<!-- property delay, step delay -->
A PAUSE in an anim chain — `delay=N` is its own step, placed like any other (`then delay=0.5` waits, then waits half a second more). Always positive: a pause that starts something EARLY isn't a pause — that's `offset=` on the step you want shifted. The old delay ATTRIBUTE (on anim headers and track lines) retired with the connective grammar; a shift relative to placement is `offset=`.

```gogo
anim reveal {
    veil.opacity to=0.4, duration=0.15
    then delay=0.5
    then card.translate.y from=-30, to=0, duration=0.25, easing=back_out
}
Layers stage width=200, height=120, on:show=play(reveal) {
    Rectangle veil color=charcoal, width=fill, height=fill
    Panel card background=panel, padding=10, halign=center, valign=center {
        Label cardText text="hello", font_size=15
    }
}
```

<!-- property depth, step depth -->
Gives the GPU draw calls of a `Surface draw=gpu` a depth buffer: what
the code draws nearer hides what it draws farther, whatever the order of
its calls. For a 3D world.

```gogo
Layers width=fill, height=fill {
    Surface world draw=gpu, depth=true, width=fill, height=fill
    Label score text="0", halign=right, valign=top
}
```

- Only with `draw=gpu` (G7016): gogo's own drawing is in paint order and
  never tests or writes depth. The label above is drawn over the world,
  however near the code drew.
- One Surface that says `depth=true`, in any page, gives every frame of
  the program a depth buffer. A program with none never makes one and
  pays nothing. So the word is written on the Surface's own line, never
  in a `when` (G7018).
- The depth inside the Surface is 1.0, the far end, when its code is
  called. Two such Surfaces in one frame do not see each other's depth.
- In a program that has a depth buffer, every pipeline the code draws
  with in a `draw=gpu` Surface names the depth buffer's format, also in
  a Surface without `depth=true`. The code is handed the format.

<!-- property disabled, step disabled -->
The universal off-switch condition: `disabled=true` flips the `disabled`
state the node's `when disabled` responses read. On a control that takes
input (Button, Slider, Input, ...) it blocks the input and dims the
control; on any other box it dims the box and switches off every control
inside it. The dim is the theme's `disabled_opacity` (0.3 unless the file
sets it); a `when disabled opacity=` on the node replaces it.

```gogo
style ToolButton {
    when disabled opacity=0.3
}
Button saveButton .ToolButton text="Save", disabled=true
```

Code flips it while the program runs with
`rt.set_state(node, DISABLED, true)`; the `when disabled` responses follow
either way. `interactive=false` is the hit-invisible switch that never
restyles — `disabled` is the one that shows.

<!-- property disabled_opacity, step disabled_opacity -->
How faint a box is that can't be used (`disabled=true`): 1 as solid as ever, 0 gone. 0.3 when it is not written. One number for all pages: it stands in the `theme`.

```gogo
theme {
    disabled_opacity = 0.5
}

View page {
    Button save text="Save", disabled=true
}
```

<!-- property draw, step draw -->
How the program's code fills a `Surface`. Required on every Surface;
there is no default, so nobody gets one kind of drawing by forgetting to
ask for another (G7015).

- `draw=picture` — the code hands over one picture. The Surface draws it
  as an Image draws a file (`fit=`, `window=`, `sampling=`).
- `draw=commands` — the code writes gogo draw commands, which gogo keeps
  from frame to frame.
- `draw=gpu` — the code makes GPU draw calls of its own, inside the pass
  that draws the pages, in a viewport on the Surface.

```gogo
Surface preview 240x80, draw=picture, fit=distort
Surface chart draw=commands, width=200, height=120
```

Written on the Surface's own line only: a `when` cannot change it,
because the Surface's name in the code has a type by it.

<!-- property duration, step duration -->
Seconds — a property line's OWN length. Plain `duration=` lives on lines only: on an anim or `group` header it would read as the total ("this anim is 1 second") and a `then`-chain would make that reading false, so headers refuse it and take `duration_each=` instead — the distributing default every step falls back to, nearest scope first, a line's own always winning. On a `transition` it times the flip between standing truths. A keyframed line refuses it — the last key's `t=` IS the duration.

```gogo
anim disappear duration_each=0.25, easing=cubic_in {
    card.translate.x to=-60
    and card.opacity to=0, duration=0.4
}
Panel card background=panel, padding=10, on:hide=play(disappear) {
    Label cardText text="fades out", font_size=15
}
```

<!-- property duration_each, step duration_each -->
The distributing duration — on an anim or `group` header, `duration_each=N` is the default length of EACH step inside; a line's own `duration=` wins, nearest scope first. The word carries the law: it is never the container's total, so `anim x duration_each=0.2 { a then b then c }` honestly runs 0.6 seconds. Plain `duration=` on a header refuses and points here.

```gogo
anim appear duration_each=0.3, easing=cubic_out {
    card.opacity from=0, to=1
    and card.translate.y from=12, to=0
    then card.scale to=1.02, duration=0.08, autoreverse=true
}
Panel card background=panel, padding=10, on:show=play(appear) {
    Label cardText text="three steps, one default", font_size=14
}
```

<!-- property easing, step easing, step exponent, step power, step amplitude, step bounces, step bounciness, step oscillations, step springiness -->
The motion curve — WPF-compatible easing math. Set it on a `group` (shared by its chain), per property
line, per `key` (eases INTO that key), or on a `transition` rule.

| base | feel |
|---|---|
| `linear` | constant speed |
| `sine` | soft, gentle ease |
| `quad`, `cubic`, `quart`, `quint` | polynomial family, gentler to sharper |
| `circle` | quarter-circle arc — late, hard turn |
| `expo` | sharpest of the family (`exponent=` tunes it) |
| `power` | the polynomials with a fractional dial (`power=2.5`) |
| `back` | pulls past the target, then settles (`amplitude=`) |
| `bounce` | hits the target and bounces (`bounces=`, `bounciness=`) |
| `elastic` | springs around the target (`oscillations=`, `springiness=`) |

Every base takes a mode suffix: `_out` decelerates (UI entrances), `_in`
accelerates (exits), `_in_out` both ends. A bare name (`cubic`) means
`_out` — the friendly default. Tuning params are written as sibling properties:
`easing=bounce, bounces=2, bounciness=3`.

```gogo
anim drop {
    badge.translate.y from=-30, to=0, duration=0.3, easing=back_out
}
Circle badge width=24, height=24, color=danger, on:show=play(drop)
```

<!-- property editable, step editable -->
With `editable=true` a `Document`'s text can be typed in, with the keys of a code editor: many carets, undo, lines moved with Alt and the arrows. Without it, the text can be read, selected and copied.

```gogo
Document code width=fill, height=fill, editable=true, line_numbers=true,
    on:edit=TextTyped, on:change=TextLeft
```

`on:edit=` hears each change, `on:change=` that the keyboard left a text that changed. The code reads the text with `source_of`. For a name or a message, take an `Input`.

<!-- property extends, step extends -->
Single style inheritance: the parent's props and when/transition blocks
apply first, the child's override per key (the same last-writer rule as
listing two styles on a node). Chains work across `uses` imports; cycles
and unknown parents are build errors.

```gogo
style Base min_height=36, corner_radius=6
style Warn extends=Base, background=danger {
    when held background=danger/0.7
}
Button deleteButton .Warn text="Delete"
```

<!-- property fill, step fill -->
The Gradient's pattern: `linear` (default), `radial`, `conic`.
Round fills center in the box and reach its edges; `from=`/`to=` are
accepted on them and move nothing yet. A linear fill aims with `angle=`
or `from=`/`to=`. Not to be confused with the
sizing word `fill` on `width=`/`height=` — that one is a value, not this
key.

```gogo
Row spacing=8 {
    Gradient lin fill=linear, stops=[teal, purple], width=70, height=40
    Gradient rad fill=radial, stops=[accent, accent/0], width=70, height=40
    Gradient con fill=conic,  stops=[red, yellow, green, blue, red],
        width=70, height=40
}
```

<!-- property fit, step fit -->
How the bitmap maps into the Image's OWN rectangle when their shapes
disagree. "Rectangle" = the space layout gives the Image node itself —
NOT the Panel or Column holding it: in `Panel { Image width=96,
height=48 }` it is that 96x48 slot inside the panel. An `Image` prop
only (children are laid out, never scaled). `contain` letterboxes —
the whole bitmap stays visible, bars fill the slack (the default every
Image is built with); `cover` fills the rectangle and clips the
overhang; `distort` stretches the bitmap to the rectangle, named for
what it does (the CSS/WPF word for it is `fill`, which is gogo's
sizing word). Slack in `contain` centers (v1 — no alignment knob).

When the Image's rectangle already matches the bitmap's shape, all
three draw the same pixels — `fit=` only acts once you've forced a
mismatched rectangle (an exact `WxH`, or an `aspect=` that differs
from the asset). Pair with `aspect=natural` when you want the
rectangle ITSELF to take the bitmap's shape instead.

```gogo
Row spacing=8 {
    Image a source="res://icon.svg", width=96, height=48
    Image b source="res://icon.svg", width=96, height=48, fit=cover
    Image c source="res://icon.svg", width=96, height=48, fit=distort
}
```

<!-- property font, step font -->
The font of a box's words: a `.ttf` or `.otf` file of the program, by its `res://` path. The Labels in the box take it too, unless they name one.

```gogo partial
theme {
    font = "res://fonts/Light.ttf"
}

View page {
    Label code text="fn main()", font="res://fonts/Mono.ttf"
}
```

Written in the `theme`, it is the font of every page that `uses` the file. The build puts the font into the program. With none, gogo takes a plain one of its own.

<!-- property font_color, step font_color -->
Text color — the text half of `background=` (what
WPF calls Foreground and CSS calls color). Pairs with `font_size`. A
`font_color` response inside `when` slides under a `transition` rule and
hands back when the condition ends. With no `font_color=` on the node it
starts from the color the text shows: the one a box above it or the
theme gives, else white.

```gogo
Column spacing=6 {
    Label title text="Brush size", font_size=18, font_color=text
    Label hint  text="drag to adjust", font_size=13, font_color=text_muted
}
```

<!-- property font_size, step font_size -->
Font size in epx. Only a box that shows text takes it (Label, Button,
Check, Toggle, Radio, Input), and text inside that box follows it: a
Label in a `Button font_size=18` draws at 18. For a whole page the
spelling is a theme entry (`theme { font_size = 15 }` in a
shared include), with a node's own value still winning where set. Without
either, text is 15 epx.

```gogo
theme { font_size = 14 }
Column spacing=6 {
    Label title text="Brush size", font_size=18
    Label body  text="themed default size"
}
```

<!-- property for, step for -->
In a `style`: the kind of box the style is for, first on its line. The build then checks each word of the style against that kind, and the style can change a control's parts.

```gogo
style Loud for=Button, background=accent, font_size=18 {
    when hovered opacity=0.9
}

Button start .Loud text="Start"
```

In a `widget`: `widget Swatch for=Button` makes the widget a Button with another inside, so it takes a press as one.

<!-- property from, step from -->
Three homes. On an anim line, `from=` pins the journey's start. On the
first step that moves a property it also holds from play start —
staggered entrances never flash their base look — and on a later step it
is where that step starts; `to=`
alone starts from the live value read when its STEP begins (the
interruptible-fade capture rule — a `then` leg glides from wherever the
previous leg left the property). On a `Gradient`, `from=`/`to=` are box points (0..1 of the box,
`0.5x0.5` = center) aiming a linear pattern (a round fill accepts them and
stays centered). On an `Arc`, `from=` is the start ANGLE in degrees on the
compass: 0° points up, positive turns clockwise (`sweep=` says how far it
goes). Inside a radial kind's config,
`automatic=arc(from=-135, sweep=270)`, `from=` is on the same compass.

```gogo
anim slideIn { card.translate.x from=-40, to=0, duration=0.25 }
Panel card background=panel, padding=10, on:show=play(slideIn) {
    Label cardText text="slides in", font_size=15
}
```

```gogo
Gradient beam fill=linear, from=0x0.5, to=1x0.5,
    stops=[accent@0, accent/0@1], width=120, height=40
```

<!-- property full_row, step full_row -->
A Tiles cell prop: the cell takes the whole row regardless of `cols=` —
section headers, banners and list-style rows inside a tile mosaic. Height
stays the cell's own content. Exclusive with `span=` (a full row IS the
whole span).

```gogo
Tiles cols=2 {
    Label text="section", full_row=true, font_size=20
    Panel a background=teal, height=50
    Panel b background=purple, height=50
    Panel banner full_row=true, background=orange, height=32
}
```

<!-- property halign, step halign -->
WHERE the control sits on x: `left` / `center` / `right` — position only,
sizing stays with `width=`. `halign=center, width=fill` is an error (fill
leaves nothing to position — use hug), UNLESS the fill is capped: on a
`width=fill, max_width=380` axis the side says where the box sits when
the cap leaves space over, and with no side it is centered (D245, see
`max_width`). Don't confuse with
`horizontal_alignment`, which places TEXT inside a Label's own box.

```gogo
Column spacing=8, width=220 {
    Button leftButton   text="left",   halign=left
    Button centerButton text="center", halign=center
    Button rightButton  text="right",  halign=right
}
```

<!-- property header_background, step header_background -->
In a `text_theme`, on `table`: the color behind the first row of a table, which names its columns.

```gogo
text_theme Reader {
    table header_background=#F2F2F2, border_color=#CCCCCC, padding=6
}

View page {
    Document notes width=fill, height=fill, text_theme=Reader
}
```

<!-- property height, step height -->
HOW BIG on y — the sizing triad: a number = exactly that many epx (and
don't stretch); `hug` = natural content size; `fill` = take the leftover
space; `fill(2)` = a double-weighted share. An axis with NO placement key
takes what the parent gives (a Column's cross axis fills). "At least N but
stretchy" is `min_height=`. A number smaller than the content holds: the
box keeps that size and cuts what pokes past it, and the build says
nothing; scroll it (`Scroll height=100 { ... }`)
or let it `hug`. On a `Scroll`, `hug` fits the content and turns that
axis' scrolling off — unless capped: `height=hug, max_height=300` follows
the content to 300, then the axis scrolls (see `max_height`, `allow`).

```gogo
Column spacing=8, width=120, height=200 {
    Rectangle top    color=teal,   height=40
    Rectangle spring color=purple, height=fill
    Label     tag text="hugged", font_size=14, height=hug
}
```

<!-- property highlight_color, step highlight_color -->
The color behind the places of a `Document` that the code marks, such as every word a search found. Not written: `selection_color=` at half its strength, so that the place that is selected stands out.

```gogo
Document notes width=fill, height=fill, highlight_color=#FFE08055
```

The code marks them with `highlight_places`.

<!-- property horizontal_alignment, step horizontal_alignment, property vertical_alignment -->
Where the words are in their box: `left`, `center` or `right` across it with `horizontal_alignment=`, `top`, `center` or `bottom` with `vertical_alignment=`.

```gogo
Label title text="Level 3", width=200, height=60, background=panel,
    horizontal_alignment=center, vertical_alignment=center
```

They place the words in the box. `halign=` and `valign=` place the box itself. In a box as wide as its words there is nothing to see: give it a `width=`.

<!-- property indent, step indent -->
How far a row moves in for each level it is deep. On a `Tree`: 16 when not written. In a `text_theme`, on `list`: how far the items of a list stand in.

```gogo
Tree files width=240, height=100, indent=24 {
    template TreeItem $title="" {
        Label words text=$title, padding=4
    }
    TreeItem art title="art"
    TreeItem hero level=1, leaf=true, title="Hero"
}
```

What is in the row moves, not the row's own box: lit, it is lit from edge to edge.

<!-- property interactive, step interactive -->
THE input switch. Interactive controls (Button, Check, Toggle, Radio,
ListItem, Slider, Input, Scroll, List)
answer input by default, everything else is transparent — `interactive=`
overrides that for THIS control only, like any property. `true` claims
input (a drag surface, a blocking plate, a catcher); `false` makes an
interactive control hit-invisible — unlike `disabled`, nothing restyles.
Legal in `when` blocks (applies instantly, restores on release).

```gogo
Panel card interactive=true, background=#1F1F1FFF {
    Label text="taps stop here"
}
Rectangle shield interactive=true, color=#00000000   // the catcher idiom
Button ghost text="soon", interactive=false          // hit-invisible, undimmed
```

<!-- property jump, step jump -->
`jump=true` on a `key` line snaps to that key's value instead of easing
into it — the discrete step inside an otherwise smooth journey (WPF's
DiscreteKeyFrame).

```gogo
anim tick {
    dot.translate.x {
        key t=0,   v=0
        key t=0.2, v=20, jump=true
        key t=0.4, v=0,  easing=cubic_out
    }
}
Circle dot width=24, height=24, color=teal, on:show=play(tick)
```

<!-- property keyboard_target, step keyboard_target -->
Makes a deliberately TOUCH-ONLY button: with `keyboard_target=off` it takes
taps but never takes keyboard focus — Tab and the arrows skip it, and no
focus indicator ever shows. Right for WP-style app bars (phone surfaces
with no keyboard). The `touch_target=off` sibling marks the other
deliberate exception (a small target).

```gogo
Button dotsButton 50x90, keyboard_target=off, text="…"
```

Code may write the word too (`set_prop` with `off`): Tab, the arrows and
a tap's focus then skip the control, which keeps its look and still
takes taps — the way to take a control out of the Tab order without
disabling it.
`clear_prop` gives the file's word back. A control switched off while it
has the focus keeps its place, so Tab goes on from it, and answers no
key meanwhile.

<!-- property keys, step keys -->
The keys that do the same as a press on a `MenuItem`, while its menu is closed. They show at the item's right.

```gogo
Panel card width=200, padding=12, background=panel {
    Label name text="Round brush"
    Menu {
        MenuItem text="Rename", keys=F2, on:activate=RenameBrush
        MenuItem text="New brush", keys="Ctrl+Shift+N", on:activate=NewBrush
    }
}
```

They work for the box that has the keyboard and the boxes around it. While a field is typed in they do nothing: Delete takes a letter there.

<!-- property layout, step layout -->
In a `when`: lays the rows of a List or the tabs of a Tabs out another way while this is so. The `layout` block in the List says how they lie at first.

```gogo
when screen.landscape {
    brushes.layout = Column
}

View page {
    List brushes width=fill, height=120 {
        template ListItem $title="" {
            Label words text=$title, padding=8
        }
        empty { }
        layout Row spacing=4 {
            repeat rows by $item.id {
                ListItem title=$item.title
            }
        }
    }
}
```

`Row`, `Column`, `Flow` and `Tiles` are the ways. A `template ListItem for_layout=Column` gives the rows another look for one of them.

<!-- property leaf, step leaf, state leaf -->
With `leaf=true` a row of a `Tree` never opens: a file among folders. It is a state too: `when leaf` hides the row's arrow.

```gogo
Tree files width=240, height=120 {
    template TreeItem $title="" {
        Row spacing=6 {
            Label arrow text=">", width=14
            Label words text=$title
        }
        when leaf arrow.visibility=space_only
    }
    TreeItem art title="art"
    TreeItem hero level=1, leaf=true, title="Hero"
}
```

A folder with nothing in it yet is no leaf: it can be opened, and the code then fills it (`on:open=`).

<!-- property level, step level -->
How deep a row of a `Tree` is, from 0. The row belongs to the one above it that is less deep: it shows while that one is open.

```gogo
Tree files width=240, height=120 {
    template TreeItem $title="" {
        Label words text=$title, padding=4
    }
    TreeItem art title="art"
    TreeItem heroes level=1, title="heroes"
    TreeItem ann level=2, leaf=true, title="Ann"
}
```

A row from the code takes it from its item: `level=$item.level`.

<!-- property line_numbers, step line_numbers -->
With `line_numbers=true` each line of a `Document`'s plain text has its number at its left, dimmed: the margin of a code editor. A Markdown text shows none.

```gogo
Document code width=fill, height=fill, line_numbers=true
```

<!-- property loading, step loading -->
How an `Image`'s picture gets to the screen: `eager` (the default —
decoded before the first frame that shows it) or `lazy` — the host program
decodes it off the frame and it lands when ready, in declaration order, so
the top of the file fills first. Use it on
image-heavy pages (galleries, pickers) so the UI appears instantly and
the pictures stream in.

```gogo
Tiles cols=2 {
    Image a source="res://icon.svg", loading=lazy
    Image b source="res://icon.svg", loading=lazy
}
```

Only an `Image` loads lazily — `loading=` on anything else is a
build error. See the cookbook: "How do I open an image-heavy page fast
(lazy images)?"

<!-- property margin, step margin, property margin_left, property margin_top, property margin_right, property margin_bottom -->
Margins CARVE the box the other keys produce, on a free (`Layers`)
child — SIGNED distances from the parent's matching edge:
positive sits inside, negative hangs past it. On a filled axis they inset;
on an aligned axis they offset the near edge; on a centered axis the box
is centered in the room the margins leave, so one margin shifts it by
half (`halign=center, margin_left=20` sits 10 right of center); on a
hug/exact axis they pin. `margin=N` alone is breathing room all around;
per-edge keys are `margin_left/-top/-right/-bottom`; `margin=safe` reads
the safe-area insets. A box that places its children itself (Column, Row,
Choice, Flow, Grid, Tiles, a List's rows) refuses margins on them (G1014)
— space them with `spacing`, `gap` or `padding`. The one body of a
`Scroll` takes margins: they inset it and scroll with it.

```gogo
Layers screen width=240, height=160 {
    Rectangle bg color=charcoal, width=fill, height=fill
    Panel toast background=panel, padding=8, halign=center, valign=top,
        margin_top=16 {
        Label toastText text="Saved", font_size=14
    }
}
```

<!-- property max, step max -->
A value control's upper bound — Sliders mostly. Pairs with
`min=` and `value=`.

```gogo
Slider opacitySlider min=0, max=1, value=0.5, step=0.01, width=220
```

<!-- property max_height, step max_height -->
The size cap, height edition. On `height=hug` (D132): natural content size, at most the cap, re-fitting live as content changes. On `height=fill` (D245): the available space, at most the cap, with `valign` stating where the box sits when the cap binds (centered when none is stated) — see `max_width` for the full shape (margins inset the measuring space; floor beats cap). `max_height=fill` caps at what a `fill` axis would get (parent frame minus region padding minus margins, live across resizes). The cap holds for any box under any parent, free or container: the box never reports more than its cap, and content taller than the cap is cut at the box's edge. `Scroll` and `List` scroll past the cap instead — see below. Two shapes are refused: a cap that reads the parent's space (`max_height=fill`, or any cap on `height=fill`) on a Column child — along the Column's own axis the slot is the frame; cap the Column itself — and `max_height=fill` inside a `Flow`. Adding `min_height` forms the min/max band (D135) — the floor beats the cap (WPF clamp order); see `max_width`.

On a `List` (and since D138 a `Scroll` — the same doctrine) it is the upper bound when the box sizes to its content: it follows the content up to the cap (epx), then stops and the scroll takes over — the centered menu grows while there's room, scrolls when there isn't (WPF's `MaxHeight` answer). The minimum stops at the cap, so the parent gives it exactly that.

```gogo
Column menu {
    Button newGame text="New Game"
    List picker height=hug, max_height=400 {
        empty { Label text="nothing yet" }
        repeat tasks by $item.id {
            ListItem { Label text=$item.title }
        }
    }
}
```

On a List the cap requires `height=hug` (the capped-fill pairing stays
off Lists — a plain viewport List already takes exactly what its parent
offers; cap that with `height=`). Bare `height=hug` is the uncapped
form: it grows with the items forever, and content past the screen
overflows instead of scrolling.

<!-- property max_length, step max_length -->
How many letters fit in an `Input`. At the last one, typing, a paste and a phone's keyboard add no more. A line break counts as a letter.

```gogo
Input name width=200, placeholder_text="Your name", max_length=20
```

The code may change it while the page shows. A text that is longer already stays as it is.

<!-- property max_width, step max_width -->
The size cap — pairs with `width=hug` (content size, at most the cap) or `width=fill` (available space, at most the cap; D245 — see below).

On a hug axis: natural content size, at most the cap. Wrap-capable text hugs its UNWRAPPED extent and starts wrapping only when the cap binds; that is how a wrapping `Label` hugs instead of collapsing toward its longest word. Once the cap binds the box is as wide as the cap (a number and `fill` alike) and as tall as the wrapped lines, and a parent that hugs it is that tall too. The box re-fits live when code-behind swaps its text. The cap holds for any box under any parent, free or container: the box never reports more than its cap, and content wider than the cap is cut at the box's edge. `Scroll` and `List` carry it by their own doctrine: the capped axis SCROLLS past its cap (D138/D124). Two shapes are refused: a cap that reads the parent's space (`max_width=fill`, or any cap on `width=fill`) on a Row child — along the Row's own axis the slot is the frame; cap the Row itself — and `max_width=fill` inside a `Flow`.

Adding `min_width` forms the band (D135): `width=hug, min_width=100, max_width=300` clamps the natural size into the pair. The floor beats the cap (WPF clamp order) — a runtime `$param` floor that crosses above the cap wins; a literal floor above a literal cap refuses at build (G1013: "`min_width` above `max_width`").

`max_width=fill` caps at what a `fill` axis would get — parent frame minus region padding minus margins, live across resizes. On a `Scroll`, `width=hug, max_width=fill` is a build error (G1020): that side would grow with its content and never scroll — for a Scroll that fills its frame and scrolls, spell `width=fill`; for one that follows its content up to a size and then scrolls, cap at a number. On a fill-capped axis margins bind the measuring frame like they inset fill, whatever the alignment (a centered box sits in the middle of the room they leave):

```gogo
Layers {
    Panel toast width=hug, max_width=fill, halign=center,
            margin_left=12, margin_right=12, padding=12 {
        Label tipText text="Saved!", wrap=true
    }
}
```

**Capped fill (D245)** — `width=fill, max_width=N`: take the available space, never more than N. On screens narrower than the cap the box fills edge to edge exactly like plain `fill`; when the screen is wider, the box stops at N and the stated side places it in the leftover (`halign=center`/`left`/`right`). With no side stated the box is centered, as in WPF: the compiler does not ask for one. This is the classic centered-column-with-a-maximum shape (CSS `width:100%; max-width:N; margin:auto`, WPF `MaxWidth` + Stretch):

```gogo
Layers {
    Tiles catalog width=fill, max_width=380, halign=center, cols=2 {
        // fills a phone edge to edge; stops at 380 and centers on a tablet
    }
}
```

A capped fill works under a free parent (Layers/View root/slot) and across a stack (a Column child's width, a Row child's height). Along the stack's own axis (a Row child's `width=fill, max_width=N`) the compiler refuses it: wrap the box in a `Layers` (the Layers takes the Row's slot, the capped box places itself inside). Margins inset the measuring space on every side choice, like they inset plain fill. A `min_width` floor still beats the cap (D135); content wider than N does not: it is cut at the box's edge. A `Scroll` takes a capped fill too and still scrolls. `width=fill, max_width=fill` builds and changes nothing, since a fill axis already takes that room; with `halign=center` it is refused like a centered plain fill (G1011): nothing is left to position. A cap beside an EXACT width on the same line is a build error (G1019): the exact width is the width and the cap is never read — a box that takes the room it is given up to 40 is `width=fill, max_width=40`.

<!-- property min, step min -->
A value control's lower bound — Sliders mostly. Pairs with
`max=` and `value=`. Not a size — minimum sizing is `min_width=` /
`min_height=` / `min_size=`.

```gogo
Slider brushSlider min=1, max=300, value=80, width=220
```

<!-- property min_height, step min_height -->
Minimum height only (epx) — the control still stretches with its container: the "at least N, stretchy" spelling. An exact `height=N` means N and no stretching; `min_height` sets the floor and keeps the flex. The usual home for touch-friendly control heights (36–44 epx), often in a style every button wears.

```gogo
style ToolButton min_height=36
Row spacing=10 {
    Button paintButton .ToolButton text="Paint"
    Button undoButton  .ToolButton text="Undo"
}
```

Next to an exact `height=` on the same line the floor is a build error (G1019): an exact height is the height. Two forms build, and in both the floor wins in every parent (WPF's MinHeight-over-Height order): a `when` block poses the height on the node, or the floor comes from another line (the style above beside `height=30` on a Button that wears it: the Button is 36 tall). With a hug cap it forms the min/max band (D135); the floor beats the cap (WPF clamp order) — see `min_width`/`max_width`.

<!-- property min_size, step min_size -->
Minimum size on both axes at once — `min_size=WxH` is the two-axis spelling of `min_width` + `min_height` (epx; the control still stretches). Omit a component to leave that axis alone: `min_size=44x` / `min_size=x36` (a `min_width` or `min_height` written on the same line stays). One number is both sides: `min_size=44` is `min_size=44x44`. The bare `WxH` shorthand (`Button b 44x36`) is the EXACT size instead — min_size keeps the flex. Each declared component follows the same laws as `min_width`/`min_height` (D135): refused beside an exact size for that side on the same line (G1019), and forming the min/max band under a hug cap.

```gogo
Row spacing=8 {
    Button aButton text="A", min_size=44x44
    Button bButton text="B", min_size=44x44
}
```

<!-- property min_width, step min_width -->
Minimum width only (epx) — the control still stretches with its container: the "at least N, stretchy" spelling. An exact `width=N` means N and no stretching; `min_width` sets the floor and keeps the flex. On a button it merges with the derived content minimum via max.

```gogo
Column spacing=8 {
    Button okButton     text="OK",     min_width=120
    Button cancelButton text="Cancel", min_width=120
}
```

Next to an exact `width=` on the same line the floor is a build error (G1019): an exact width is the width, so the floor says nothing or contradicts it. Two forms build, because there the floor has a job, and in both the floor wins in every parent (WPF's MinWidth-over-Width order). One: a `when` block poses the width on the node (`min_width=30, width=50` with `when small { n.width=20 }` renders 30). Two: the floor and the width come from different lines — a style or a widget's body carries `min_width=48` and the line that uses it writes `width=20`: the box is 48 wide. With a hug cap it forms the min/max band (D135): `width=hug, min_width=100, max_width=300` clamps the natural size into the pair, and the floor beats the cap (WPF clamp order) — see `max_width`.

<!-- property mouse_buttons, step mouse_buttons -->
Lets a press of any button of the mouse into a box's `on:pointer=` (or
`on:pointer_multi=`) code. A painting pans with the middle button that way.

```gogo
Layers painting width=fill, height=fill, interactive=true,
    on:pointer_multi=paint, on:wheel=zoom, mouse_buttons=any
```

- `any`: the right and the middle button reach the box too. The
  sample's `buttons` says which are down; a button that goes down or
  lifts during a press comes as a move with another set.
- `primary`, or no word: the primary button alone, as every control
  takes it. A press of another button lands nowhere: its moves and its
  lift reach no code either, so code that knows only the primary button
  keeps no flag for the others.
- Beside `on:pointer=` or `on:pointer_multi=` alone (G0088).
- A Surface that has the mouse (`capture_mouse=true`) hears every button
  whatever this word says.

<!-- property multiline, step multiline -->
With `multiline=true` an `Input` takes many lines: a message, a note. It is as high as its text, or as `height=` says, and scrolls when there is more.

```gogo
Input message width=240, multiline=true, max_height=120,
    placeholder_text="Write a message", commit_on_enter=true
```

Enter starts a line, Ctrl+Enter raises `change`. With `commit_on_enter=true` it is Shift+Enter and Enter.

<!-- property offset, step offset -->
A SIGNED shift on an anim step (a property line, with or without `key` children, a `group`, an `each` or a `play` step): moves the step's start relative to wherever it was placed — by a connective or by `after=`. Positive is later, negative is earlier; negative creates overlap (`then card.scale ..., offset=-0.05` bites into the previous step's tail; `after=b, offset=-0.05` into b's). One sign convention, every placement; a shifted start never goes before the anim's own start (it clamps at 0). Use negative offsets sparingly — they reintroduce read-the-numbers timing. A pause is a different word: `delay=` is a step, always positive.

```gogo
anim landing {
    card.translate.y from=30, to=0, duration=0.3, easing=back_out
    then card.scale to=1.03, duration=0.08, autoreverse=true, offset=-0.05
}
Panel card background=panel, padding=10, on:show=play(landing) {
    Label cardText text="lands, pops early", font_size=14
}
```

<!-- property on, step on -->
Wiring: `on:<event>=` binds a discrete moment. The events are bare stems —
`activate` (a node's trigger gesture: a Button's completed tap or
Enter/Space, a List row's tap), `press` / `release` (a finger landed on a
press surface, and that gesture ended), `change` (the committed value is
now different — once per genuine change a finger or key makes; a write
from code raises no event), `edit`
(the live uncommitted stream: Slider drag ticks, Input keystrokes that change the text), the
visibility pair `show`/`hide` (show also plays when a node starts out
visible; hide plays first, then hides), `uncover` (plays when the host
says the page shows again after the page that covered it left), and
`pointer` (every touch phase with its position, for a box the host draws
itself). Any other word after `on:` is build error G0049.

The value is a handler name (`on:activate=SaveBrush`), or a call (`on:show`, `on:hide` and `on:uncover` take `play(anim)` only, G0084):
`play(anim)` runs a flourish, `go(arrangement)` flips the view's pose,
`toggle(arrangement)` flips between the pose and base (press expands,
press again collapses), and inside a widget `emit(<signal>)` raises one
of the widget's signals.

On a page, a named node needs no `on:` line to be heard: with none, the
handler an event names is the node's own name (`okButton`, `brushSize`).
A Check's or a Toggle's name hears its change and carries its new side
(`Toggle mute` gives `Handler::Mute(bool)`).
So `on:` is for another name and for the declarative calls. Inside a
widget, a node is heard only through its `on:` line: the page knows the
widget's signals, not the nodes inside it (G5009).

On the line that places a widget, `on:<signal>=` wires one of the
widget's signals instead of an event:
`Fader volume on:value_changed=VolumeChanged` (G5005).

```gogo
anim appear {
    panel.opacity from=0, to=1, duration=0.3, easing=cubic_out
}
Panel panel background=panel, padding=10, on:show=play(appear) {
    Button okButton text="OK", on:activate=OnConfirm
    Slider brushSize min=1, max=300, value=80, width=fill
    // no on: line needed: its Change and Edit events name `brushSize`
}
```

<!-- property opacity, step opacity -->
Whole-node fade, 0..1. It is also a motion word — anims
and `when` responses drive it (`when disabled opacity=0.4`), and it
tweens under `transition` rules. Per-color alpha belongs to the color
itself: the `/opacity` suffix (`black/0.5`).

```gogo
Row spacing=10 {
    Rectangle solid color=accent, size=60x28
    Rectangle faded color=accent, size=60x28, opacity=0.35
}
```

<!-- property open_pages_inside, step open_pages_inside -->
With `open_pages_inside=true` a page that is opened from the page in a `ChildPage` opens in that box too. What is beside the box stays: the tabs over it, a side pane.

```gogo
ChildPage content width=fill, height=fill, open_pages_inside=true
```

Without it, the new page covers the whole window.

<!-- property orientation, step orientation -->
A Flow's wrap direction: `horizontal` (default — fill a row, wrap to the
next) or `vertical` (fill a column, wrap to the next). Rows and Columns
don't take it — they ARE their direction.

```gogo
Flow chips orientation=horizontal, spacing=6, width=200 {
    Button aButton text="red"
    Button bButton text="green"
    Button cButton text="blue"
    Button dButton text="wraps"
}
```

<!-- property overflow, step overflow -->
Where the tools of a `Toolbar` go when they don't fit. `more`: into a list behind a "…" button at its end. `wrap`: into a second line.

```gogo
Toolbar tools width=160, height=32, spacing=4, overflow=more {
    template More text="…"
    Button pen text="Pen"
    Button pencil text="Pencil"
    Button eraser text="Eraser"
}
```

With `more`, a `template More` says how the "…" button looks. The tools in the list are the same ones, with their state.

<!-- property overlay, step overlay -->
THE layout-negotiation switch, completing the node-role trio: `interactive=`
is a control's relationship to input routing, `overlay=` to layout
negotiation, `visibility=` to rendering presence. `overlay=true` cuts
exactly one thing — the box's upward size contribution: no ancestor
hug/minimum (and no scroll range) counts it. Everything else is untouched:
placement works as declared (signed margins may hang the box past the
parent's edges), draw order stays declaration order, a `Scroll` viewport
still clips it (a box that must beat a scroller is a popup — a different
concept), hit order stays draw order, focus and event routing don't change.
For boxes that sit on a parent without sizing it: a touch-slop surface wider
than the strip it serves, a finger puck, a drag marker, a corner badge.

```gogo
Panel chip width=120, height=48, background=#1F1F1FFF {
    Layers {
        Label text="inbox", halign=center, valign=center
        Circle badge overlay=true, 16x16, color=#E51400FF,
            halign=right, valign=top, margin_right=-6, margin_top=-6
    }
}
```

The badge hangs past the chip's corner and the chip never grows for it.
A box with a written size cuts a child that pokes past it; an overlay
child is never cut. Free parents only (permanent law): under `Column`/`Row`/`Grid`
a child holds a seat it can't refuse — wrap the flowed content in `Layers`
and declare the overlay beside it. The overlay's own inside is a box like
any other: its written size cuts its own children, and a nested overlay
is left alone only by its own parent. Two contradictions refuse at build:
`overlay` with `visibility=space_only` (a seat-holder is not an overlay — a
hidden overlay is `visibility=gone`), and `overlay` with `fill` on an axis
the parent hugs with no non-overlay child (nothing determines the size).

<!-- property padding, step padding, property padding_left, property padding_top, property padding_right, property padding_bottom -->
Air between a node's box and its CONTENT — children or text. Inside the
border, part of the box family: content sits `border_thickness +
padding` from the edge (WPF/CSS stacking), and padding counts into a
hug/derived minimum. Per-side variants mirror margins:
`padding_left/-top/-right/-bottom`; `padding=safe` reads the safe-area
insets (scroll content that must glide under a cutout pads the CONTENT,
not the viewport). Measured air around button content also goes here —
`Panel padding=6 { Row { ... } }` is the WPF Padding analog — and text
leaves inset their own text: `Label`/`Input` pad like buttons (WPF's
TextBlock/TextBox Padding, verbatim). On free-placement regions —
`Layers`, the `View` root, slot lines — the same word insets every
declared child's placement instead. Containers
(`Column`/`Row`/`Grid`/...) take it too, as air between their edges and
their children; space between children is
`spacing=`/`gap`. Drawing leaves (`Rectangle`,
`Circle`, `Image`) have nothing inside — outer air is `margin`.

```gogo
Panel plate background=panel, corner_radius=6, padding=12 {
    Label plateText text="padded content", font_size=15
}
Label chip text="padded text", font_size=15, padding=8
```

<!-- property page, step page -->
Which page a `ChildPage` shows: the page's file, in the same folder. The page itself is made and handed over by the code.

```gogo partial
ChildPage preview page="preview_page.gogo", width=fill, height=fill,
    on:picked=BoxPicked
```

With the file named, the build checks the page that the code puts there, and the line can hear the page's signals (`on:picked=`). Without it, any page may go there.

<!-- property pivot, step pivot -->
The point of a box that stays in place while `scale=` and `rotate=` change it: `0x0` is its top left corner, `1x1` its bottom right, `0.5x0.5` its middle, which it is when not written.

```gogo
Panel door 60x90, background=accent, pivot=0x0.5 {
    when hovered scale.x=0.4
}
```

This door turns on its left edge.

<!-- property placeholder_text, step placeholder_text -->
An Input's hint text, shown while it's empty. The typed content is `text=`.

```gogo
Input searchBox placeholder_text="Search brushes…", width=220
```

<!-- property release, step release -->
With `release=unused` the memory of an Image's picture is freed once no page has it any more, and it is read again when one does. For large pictures that show now and then. Without it a picture stays ready until the program ends.

```gogo
Image photo source="res://icon.svg", width=200, loading=lazy, release=unused
```

Every line that names the picture must say it: one without keeps the picture. For an atlas, write it on the `atlas` line. A box that hides or scrolls away frees nothing: its page still has the picture.

<!-- property repeat, step repeat -->
Two homes, one word. On a `Gradient`: `repeat=none|repeat|mirror` — how
the ramp tiles past its end (mirrored stops declare only the first half,
positions up to 0.5). On an `anim` header: `repeat=forever` loops the
whole animation (pair with a line's `autoreverse=true` for breathing).

```gogo
Gradient stripes fill=linear, angle=90, repeat=mirror,
    stops=[charcoal@0, silver@0.5], width=120, height=40
```

```gogo
anim breathe repeat=forever {
    dot.opacity to=0.3, duration=0.8, autoreverse=true
}
Circle dot width=28, height=28, color=accent, on:show=play(breathe)
```

<!-- property reveal, step reveal, property reveal_x, property reveal_y -->
The node's LAYOUT SPACE as a fraction, 0..1 — the smooth-slide primitive.
`reveal_y=0` conceals (no height earned, still alive);
a pose reveals it and the `transition` rule tweens the slide, parent
reflowing included. `reveal_x=` is the horizontal twin. It works under any
parent: in a stack the siblings close up, under `Layers` the box shows its
fraction from the edge its alignment names (`halign=right` keeps the
right end, `halign=center` the middle). What the box holds is cut at the
part it shows, and takes no touch outside it; it keeps its size and
travels with the box, so a sheet with `valign=bottom` slides out through
the bottom. Pair with `opacity` for the
fade. `visibility=gone` stays the
instant switch.

```gogo
arrangement open
transition duration=0.2, easing=cubic_out
when open {
    hello.reveal_y = 1
    hello.opacity = 1
}
Panel box padding=8 {
    Column {
        Button more text="v", 50x50, on:activate=toggle(open)
        Label hello text="Hello, Gogo", reveal_y=0, opacity=0
    }
}
```

<!-- property rotate, step rotate -->
Visual rotation on the motion channel — degrees, clockwise, around the
node's center; rendering only. Takes no component (`rotate to=90`, never
`rotate.x`). A motion word, so an anim and the layout never share a
writer.

```gogo
anim spin repeat=forever {
    dial.rotate from=0, to=360, duration=1, easing=linear
}
Circle dial width=40, height=40, color=accent, on:show=play(spin)
```

<!-- property row_height, step row_height -->
A uniform default height for every `row { }` block: an epx number,
`hug` (as tall as the row's cells), `fill` or `fill(n)` (the rows share
the Grid's height). A `row height=` on one block overrides it for that
row. Row-form only: areas rows each carry their own `: height` instead.

```gogo
Grid cols=[hug, fill], row_height=28 {
    row {
        Label aLabel text="Size", font_size=14
        Rectangle aBar color=accent
    }
    row {
        Label bLabel text="Flow", font_size=14
        Rectangle bBar color=teal
    }
}
```

<!-- property row_span, step row_span -->
A Grid cell prop: cover N rows downward. A row_span OWNS the tracks it
covers below — each covered track is written `skip` in those rows (the
error walks you through it). Spans past the last row are build errors.

```gogo
Grid cols=[60, fill] {
    row height=24 {
        Rectangle side color=teal, row_span=2
        Rectangle top  color=purple
    }
    row height=24 {
        skip
        Rectangle bottom color=orange
    }
}
```

<!-- property sampling, step sampling -->
How a picture is drawn larger than it is. `smooth`, the default, runs its pixels into each other. `pixel` keeps each one a hard square: for pixel art, and for a view that shows a picture's pixels.

```gogo
Image hero source="res://icon.svg", 128x128, sampling=pixel
```

<!-- property scale, step scale, property scale.x, property scale.y -->
Visual scale on the motion channel, from the node's center (pivot 0.5) —
rendering only, layout never moves. `scale=0.97` is uniform (the classic
press dip); `scale.x` / `scale.y` take one axis. In a `when` response it
holds; in an anim it tweens.

```gogo
style Pressy {
    transition any -> held duration=0.05
    transition held -> any duration=0.2
    when held scale=0.97
}
Button okButton .Pressy text="OK"
```

<!-- property scroll_past_end, step scroll_past_end -->
With `scroll_past_end=true` a `Document` scrolls on until its last line is at the top of the view, as a code editor's text does: the last lines can stand where they are easy to read.

```gogo
Document code width=fill, height=fill, scroll_past_end=true
```

<!-- property scrollbar_side, step scrollbar_side -->
Which side of its box a scroll bar lies at. `top` and `bottom` place the bar that goes sideways, `left` and `right` the one that goes down. With no word: at the bottom and at the right, and at the top of a `Tabs`.

```gogo
Scroll strip width=200, height=60, allow=horizontal, scrollbar_side=top {
    Row spacing=8 {
        Label text="a strip that is wider than its box"
    }
}
```

A side the box never has a bar at is an error: `top` on a `Tree`, which scrolls down only. `bars=` says when the bar shows.

<!-- property seat, step seat -->
In a `when`: moves the box to another place of the page, which a `seat` line keeps for it. `home` is where its own line is. For a pane that is beside the page on a wide screen and under it on a narrow one.

```gogo
when screen.landscape {
    tools.seat = side
}

View page {
    Row width=fill, height=fill {
        seat side
        Column width=fill {
            Label title text="Paint"
            Panel tools padding=8, background=panel {
                Label pens text="Pens"
            }
        }
    }
}
```

A `seat` with nothing in it takes no room. One box fits in it at a time.

<!-- property select, step select -->
A `List`'s selection mode — `one` (default), `many`, or `off`. Closed set;
`off` is gogo's shipped opt-out word (activation and focus still work —
menus).

```gogo
List picker select=many {
    empty { Label text="no tags" }
    repeat tags by $item {
        ListItem { Label text=$item }
    }
}
```

Under `one`, a tap selects the row and tapping the selected row never
deselects (only code clears it); under `many` taps toggle; under `off`
code writes are refused. Code reads the selection with
`Runtime::selected_keys` and writes it with `Runtime::set_selected`. A
`Change` event on the List fires on genuine selection change, and every
completed tap (or Enter/Space on a focused row) then fires `Activate` on
the row, under `off` too.

<!-- property selected, step selected -->
What is on, or picked, as the page starts: a `Check`, a `Toggle`, a Button with `toggle=true`, a row of a List, a tab.

```gogo
Column spacing=6 {
    Check music text="Music", selected=true
    Check sounds text="Sounds"
}
```

After that the person and the code change it. How it looks while it is on is a `when selected`.

Which Radio of a `choice` starts picked is the choice's `value=`.

<!-- property selection_color, step selection_color -->
The color behind the words that are selected, in an `Input` and in a `Document`. Not written: the words' own color at a quarter, which shows on a light page and on a dark one.

```gogo
Input name text="Select me", width=200, selection_color=#5B8CFF66
```

Give it an alpha: the words lie over it.

<!-- property side, step side -->
The side of its parent's rectangle a `Popup` opens on: `top`, `bottom`,
`left` or `right`. Required: there is no default (G7020).

```gogo
View page {
    Button more {
        Label text="More"
        Popup hint side=right {
            Label text="More choices"
        }
    }
}
```

- `side=top`: the Popup's bottom edge on the parent's top edge.
  `side=right`: its left edge on the parent's right edge. And so on.
- A Popup that would reach past the page is moved back inside it. It
  then covers a part of its parent; it is not flipped to the other
  side.
- A `when` may write it: `when screen.landscape hint.side = left`.

<!-- property size, step size -->
Exact-size shorthand for both axes (epx): `size=220x110`, or bare on the
node line (`Button b 44x36`). Omit a component to leave that axis alone
(`size=x72` sets height only). Exact means exact — containers don't
stretch it; the stretchy spelling is `min_size=`.

```gogo
Column spacing=8 {
    Rectangle chip color=teal, size=120x28
    Rectangle tall color=purple, size=60x44
}
```

<!-- property source, step source -->
An Image's picture, named by a path string that always carries a scheme:

- `res://path` — an asset under the build's resource root, checked and
  embedded at build time. A bare `icon.png` is refused (G0071; the check
  knows `.png`, `.jpg`, `.jpeg` and `.svg` names): a bare
  word could be a label or a path, the scheme says which.
- An atlas slice: `animals[12]`, `toolbar.play`.

Any other name is an error (G2023): an Image shows a file. A picture the
program's code makes (a live brush preview, the tiles of a canvas) goes
in a `Surface draw=picture`, which takes no `source=`: the code hands it
the picture.

A `.png` or `.jpg` is carried as it is and decoded at its first show. An
`.svg` is carried as outlines: the build imports it (TurboDot's `import`
feature, under `[build-dependencies]`), and its pixels are drawn at the
size the Image shows it, so it is sharp at any size. Its own size, for
`width=hug` and `aspect=natural`, is its `width` and `height` (its view
box when it has none). An SVG with a filter, text or a picture inside is
refused at the build, with its line (`docs/asset-errors.md`).

An empty string means no picture (no load attempt — safe widget
`$icon=""` defaults). The box sizes with the normal vocabulary; the
picture fits `contain`, centered, unless `fit=` says otherwise.

```gogo
Image logo source="res://icon.svg", width=48, height=48
```

<!-- property spacing, step spacing -->
Uniform air between EVERY pair of a container's children (epx). The
one-off bigger break between groups is `gap`; air inside a box's own
edges is `padding`.

```gogo
Column spacing=8 {
    Label first  text="one",   font_size=15
    Label second text="two",   font_size=15
    Label third  text="three", font_size=15
}
```

<!-- property span, step span -->
A Tiles cell prop: take N lattice units of width (default 1). A span wider
than the remaining row wraps whole to the next row — first-fit, the vacated
tail stays empty. `span=` past the Tiles' `cols=` is a build error. The whole
row is `full_row=true`, not a maximal span (it survives `cols=` changes).

```gogo
Tiles cols=3 {
    Panel a background=teal, height=40
    Panel b background=purple, height=40
    Panel wide span=2, background=orange, height=40
    Panel c background=yellow, height=40
}
```

<!-- property speed, step speed -->
A rate multiplier on the anim envelope: `speed=2` plays the whole anim
twice as fast without retiming every lane (durations, delays and `after=`
anchors all scale together). Tuning one journey is its own `duration=`.

```gogo
anim zip speed=2 {
    chip.translate.x from=-40, to=0, duration=0.4
}
Rectangle chip color=teal, size=80x28, on:show=play(zip)
```

<!-- property stagger_by, step stagger_by -->
On an `each` block: shifts successive wearers' copies of its step chain
by N seconds (in file order) — the cascading-entrance one-liner. Pair with
a pinned `from=` so waiting wearers hold their start pose instead of
flashing the base look.

```gogo
style MenuItem min_height=32
anim cascade {
    each .MenuItem stagger_by=0.1 {
        group duration_each=0.2 {
            translate.y from=24, to=0, easing=back_out
            and opacity from=0,  to=1
        }
    }
}
Column menu spacing=6, on:show=play(cascade) {
    Button aButton .MenuItem text="New"
    Button bButton .MenuItem text="Open"
    Button cButton .MenuItem text="Save"
}
```

<!-- property step, step step -->
The grid a slider's value snaps to, counted from `min=`. With `min=0,
max=100, step=5` a drag lands on 0, 5, 10, … 100 — never 7.3. Arrow keys
move by exactly one step. `step=0` turns snapping off (continuous values);
the default is 1.

```gogo
Slider volume value=30, min=0, max=100, step=5
```

The same word appears inside `round($value, step)` — there it is the
unit a shown number is rounded to, not this property.

<!-- property stops, step stops -->
The Gradient's color ramp — REQUIRED (no hidden default). Entries are any
color spelling (hex, palette names, `$refs`, the `/opacity` suffix is allowed),
optionally pinned with `@position` (0..1, always after any `/`): no
positions = even spacing; if one entry is pinned, ALL must be; positions
never decrease (equal = a hard step); under `repeat=mirror` they stop at
0.5. One stop errors with a machine fix — a solid is a `Rectangle`. Stops
stay live: `stop_1_color`, `stop_1_offset`, ... are real per-stop
properties whens and anims drive — numbered from 1 in declaration order
(`stop_1` = the first stop in `stops=[...]`, not an array index).

Fading out: stops mix with their alpha multiplied in (premultiplied
Oklab), so the RGB under alpha 0 adds nothing — `white/0` and `#00000000`
both fade the neighboring color out clean. Bare `transparent` is still
refused in `stops=` (G2006): write `white/0` or `black/0`. (Porting note:
WPF's DEFAULT stop color is transparent black, and in WPF such a stop
fades dark; in gogo it fades clean.)

```gogo
Gradient fade fill=linear, angle=90,
    stops=[white@0, blue/0.5@0.24, accent@1], height=40, width=100
```

<!-- property sweep, step sweep -->
How many degrees of turn something covers. Two homes:

- On an `Arc`: the length of the drawn ring segment (`from=` says where it
  starts; `sweep=360` is a full ring).
- Inside a radial kind's config — `automatic=arc(from=-135, sweep=270)`
  or `angle(...)`: how far the full `$min`→`$max` travel of the value
  goes around the circle — a knob with `sweep=270` turns three quarters
  of a circle from its minimum to its maximum.

Degrees, clockwise, counted from the top (the compass) in both homes.

```gogo
Arc gauge 48x48, from=-90, sweep=180, thickness=3, color=red
```

<!-- property t, step t -->
A `key` line's time in seconds — ABSOLUTE from the line's start, not
relative to the previous key. A keyframed line's duration IS its last
key's `t=` (a `duration=` alongside keys is an error — keys own the
timeline). The same `t` twice makes a hard step.

```gogo
anim nod {
    dot.translate.y {
        key t=0,   v=0
        key t=0.1, v=6, easing=cubic_out
        key t=0.2, v=0, easing=cubic_in
    }
}
Circle dot width=24, height=24, color=accent, on:show=play(nod)
```

<!-- property tap_pulse, step tap_pulse -->
With `tap_pulse=true` a Button swings a little each time it is tapped, so the person sees that the tap was heard. It plays by itself and moves nothing else on the page.

```gogo
style ToolButton min_height=36, tap_pulse=true

Button save .ToolButton text="Save"
```

<!-- property text, step text -->
The label/button/input literal. A `/key` suffix marks a translation term:
the literal is the English source text, the key indexes the locale tables
(`text="new stroke"/newStroke`). Escapes: `\"` `\\` `\n` `\t`. Text
inside a Label's own box aligns with `horizontal_alignment=` /
`vertical_alignment=` (not `halign=`, which places the control).

```gogo
Column spacing=6 {
    Label greeting text="Hello, Gogo", font_size=16
    Button okButton text="OK", min_width=100
}
```

<!-- property text_fit, step text_fit, property text_flip -->
`text_fit=stretch` pulls a Label's one letter over the whole box: a big quote mark, an ornament from a font. `text_flip=horizontal`, `vertical` or `both` then shows it as in a mirror.

```gogo
Row spacing=8 {
    Label opens text="{", width=20, height=80, text_fit=stretch
    Label closes text="{", width=20, height=80, text_fit=stretch,
        text_flip=horizontal
}
```

For one letter alone. Words are made larger with `font_size=`.

<!-- property thickness, step thickness -->
How thick an `Arc`'s stroke is, in epx. The ring strokes INWARD from the
rim, so it never overflows the box — same rule as `Circle`'s
`border_thickness=`. Not `width=`: width sizes the node, thickness paints
the line.

```gogo
Arc gauge 48x48, from=-90, sweep=180, thickness=3, color=red
```

<!-- property to, step to -->
Two homes. On an anim line, `to=` is the journey's destination — alone it
starts from the LIVE value when the step begins (WPF "To" animations,
perfect for interruptible fades); add `from=` to pin the start. On a
`Gradient`, `from=`/`to=` are box points (0..1) aiming a linear pattern (a
round fill accepts them and stays centered).

```gogo
anim fadeOut { veil.opacity to=0, duration=0.4 }
Rectangle veil color=charcoal, size=120x40, on:show=play(fadeOut)
```

<!-- property toggle, step toggle -->
`toggle=true` makes a Button latch — activating
flips it and the `selected` condition styles the latched look (it
persists, where `held` is only while the press is held); each genuine flip
fires `change(bool)`. One-of-N latching is `choice` + `Radio`, not
toggles.

```gogo
Button paintButton text="Paint", toggle=true, min_height=36 {
    when selected background=accent
}
```

<!-- property touch_margin, step touch_margin, property touch_margin_left, property touch_margin_top, property touch_margin_right, property touch_margin_bottom -->
Lets a box that takes input take the mouse and a finger past its rectangle. Two buttons with room between them then leave no place where a mouse that crosses them is over neither.

```gogo
Button newGame text="New Game", height=52, touch_margin=7
```

- `touch_margin=7`: 7 past the box's rectangle on every side. A side has a word of its own, which wins over `touch_margin=`: `touch_margin_left=`, `touch_margin_top=`, `touch_margin_right=`, `touch_margin_bottom=`.
- What the box draws, its size and its place in the layout stay as they are. The margin is where a hover, a press and a press's lift count as on the box.
- Two margins that hold one place: the box whose rectangle is nearer takes it, and the one drawn later when both are as near.
- A margin never takes a place another control draws on beside it, and a control drawn over a margin takes what it draws on. A margin does take its place from what its box sits on: the list a row is in, a surface a button floats over.
- A parent that clips (`clip_contents=true`, a `Scroll`, a `List`) cuts a margin where it cuts the picture.
- A `when` can write it (`when hovered touch_margin=20` makes a button hard to leave), and so can code (`prop::TOUCH_MARGIN`).
- On a box that takes input alone, and 0 or more (G0090).

<!-- property touch_target, step touch_target -->
`touch_target=off` marks a deliberately small interactive control: small
is the design (a dense desktop toolbar). The Godot addon warned about any
control under 44 epx and this word silenced the warning; the Rust crate
accepts the word and has no such warning yet, so keeping phone controls
at least 44 epx is yours to do.

```gogo
Button tinyButton text="×", size=20x20, touch_target=off
```

<!-- property translate, step translate, property translate.x, property translate.y -->
Visual offset on the motion channel — moves the node's RENDERING in epx;
layout never sees it, so nothing reflows. One axis per line:
`translate.x` / `translate.y` (positive x right, positive y down). In an
anim it tweens (`from=`/`to=`); in a `when` response it holds while the
condition does.

```gogo
anim slidein {
    card.translate.x from=-60, to=0, duration=0.3, easing=cubic_out
}
Panel card background=panel, padding=10, on:show=play(slidein) {
    Label cardText text="hi", font_size=15
}
```

<!-- property type, step type -->
Which `template` a row takes, where a List or a Tree has one for each sort of row: `type=folder` takes `template TreeItem for_type=folder`.

```gogo
List shelf width=240, height=120 {
    template ListItem for_type=head, $title="" {
        Label words text=$title, bold=true, padding=6
    }
    template ListItem for_type=book, $title="" {
        Label words text=$title, padding=6
    }
    empty { }
    repeat rows by $item.id {
        ListItem type=$item.type, title=$item.title
    }
}
```

The item says which one: the code gives each its `type`.

<!-- property underline, step underline -->
With `underline=true` a line is under the words, `false` takes it away from a link. For a `Run` and for the parts of a `text_theme`.

```gogo
Label legal text=rich"Read the [terms](terms) first." {
    Run terms underline=true, font_color=accent, on:activate=OpenTerms
}
```

<!-- property unused_keys_to, step unused_keys_to -->
The List or the Tree that Up, Down, Page Up and Page Down go to while this field is typed in: a search field whose results are picked without leaving it.

```gogo
Column width=240, spacing=6 {
    Input search placeholder_text="Find", unused_keys_to=results
    List results height=120, select=one {
        template ListItem $title="" {
            Label words text=$title, padding=6
        }
        empty { Label text="Nothing found" }
        repeat rows by $item.id {
            ListItem title=$item.title
        }
    }
}
```

<!-- property url, step url -->
The address that a press on a `Run`'s words opens, in the person's browser or mail program: `https://`, `http://` or `mailto:`.

```gogo
Label help text=rich"More in the [guide](guide)." {
    Run guide url="https://example.com/guide", underline=true
}
```

With `on:activate=` too, the code hears the press first and can keep the address from opening (`event.prevent_default()`).

<!-- property v, step v -->
A `key` line's value at its time `t=` — a number (epx on length
properties). A color line takes no keys: it spells its legs as chained
steps (`then box.background to=red, duration=0.2`).
The journey eases INTO each key with that key's `easing=`.

```gogo
anim blink {
    dot.opacity {
        key t=0,   v=1
        key t=0.2, v=0.3, easing=cubic_out
        key t=0.4, v=1,   easing=cubic_in
    }
}
Circle dot width=24, height=24, color=accent, on:show=play(blink)
```

<!-- property valign, step valign -->
WHERE the control sits on y: `top` / `center` / `bottom`, and in a Row
`baseline` — position only, sizing stays with `height=`. The classic Row use: `valign=center` on a
label next to a taller control. `valign=center` on a `height=fill` axis
is an error (`top`/`bottom` there are accepted and move nothing) — unless
the fill is capped (`max_height=`), where the side places the box and no
side means centered (D245, see `max_width`). Don't confuse with `vertical_alignment`,
which places TEXT inside a Label's own box.

```gogo
Row spacing=8, height=44 {
    Label sizeLabel text="Size", font_size=15, valign=center
    Slider sizeSlider min=1, max=100, value=40, width=fill, valign=center
}
```

`baseline` stands the letters of a Row's or a Toolbar's boxes on one line,
whatever their font sizes. Write it on each box that shares the line: a text,
a button or a field stands with its first line of letters, a picture with its
bottom. No other word lines up two sizes: each text stands on a pixel of its
own. Out of both, and on a box that holds boxes, it does not build (G1022).

```gogo
Row spacing=8 {
    Label title text="Boss fight", font_size=20, valign=baseline
    Label status text="busy", font_size=12, valign=baseline
}
```

<!-- property value, step value -->
Two homes. On a `Slider`: the current value, between `min=` and `max=`
(a `Toggle` takes it too: `value=1` starts it on). On a `choice` line:
the pre-selected Radio's NAME (omit for
none selected) — the same name its `change` wiring reports.

```gogo
Slider sizeSlider min=1, max=100, value=40, width=200
```

```gogo
Column sizePick spacing=4 {
    choice size value=medium {
        Radio small  text="Small"
        Radio medium text="Medium"
        Radio large  text="Large"
    }
}
```

<!-- property visibility, step visibility -->
Three-state visibility: `visible` shows; `gone` hides and RELEASES the
space (siblings and hug parents close over it); `space_only` hides but
the node keeps holding its layout slot — toggling `visible <->
space_only` never moves a neighbor (WPF `Visibility="Hidden"`). Hidden
is hidden either way: hit-inert and unfocusable. Initial `visibility=gone` is state, never identity — `on:show`
/ `on:hide` track the pixels, so entering `visible` from either hidden
mode plays the show.

`space_only` holds its space under any parent. Code flips between
`visible` and `gone` with `Runtime::set_visible`.

```gogo
Layers strip width=hug, height=hug, halign=left, valign=top {
    Rectangle a color=#4488CCFF, width=120, height=24
    // hidden, but the strip still hugs this 200x48 seat
    Rectangle seat color=#CC8844FF, width=200, height=48, visibility=space_only
}
```

<!-- property width, step width -->
HOW BIG on x — the sizing triad: a number = exactly that many epx (and
don't stretch); `hug` = natural content size; `fill` = take the leftover
space; `fill(2)` = a double-weighted share of it. Weights split what
remains AFTER fixed/hug siblings take their minimums. "At least N but
stretchy" is `min_width=`, not a number here. A number smaller than the
content holds: the box keeps that size and cuts what pokes past it, and
the build says nothing; scroll it or let
it `hug`. On a `Scroll`, `hug` fits the content and turns that axis'
scrolling off — unless capped: `width=hug, max_width=300` follows the
content to 300, then the axis scrolls (see `max_width`, `allow`).
`fill` takes a cap too (D245): `width=fill, max_width=380, halign=center`
fills up to 380, then the stated side places the box — see `max_width`.

```gogo
Row spacing=8, height=40 {
    Rectangle fixed color=teal,   width=90
    Rectangle rest  color=purple, width=fill
    Rectangle twice color=orange, width=fill(2)
}
```

<!-- property window, step window -->
Which part of its picture an `Image` shows: `[left, top, width, height]`, in the picture's own pixels. `fit=` then fits that part.

```gogo
Image face source="res://icon.svg", 64x64, window=[0, 0, 32, 32]
```

For many parts of one picture, name them in an `atlas`.

<!-- property wrap, step wrap -->
With `wrap=true` a text that is too long for its box goes on in the next line. Without it, a Label is one line, as wide as its words.

```gogo
Label help text="Hold Ctrl and turn the wheel to zoom the page.", width=160,
    wrap=true
```

It needs a width to fold at: `width=`, `max_width=`, or `width=fill` in a box that has one. To cut a long text in place of folding it, write `clip_text=end`.

<!-- property zoom, step zoom -->
Shows a box and all in it larger, and lays it out again: letters, padding, gaps, row heights. 1 is the size as written, 0.1 the least, 10 the most. A zoomed box in a zoomed box multiplies.

```gogo
Column zoom=1.5, padding=8, spacing=4, background=#202830 {
    Label text="Half as large again", font_size=14
    Button text="OK"
}
```

With `on:zoom=<name>` on the box, Ctrl and the mouse wheel zoom it: the code hears the zoom to take, and writes it (`prop::ZOOM`). To make a picture of the box larger and move nothing around it, use `scale=`.
