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
  the box's width, before any ad loads: write none. The box is never taller than its banner: in a seat or a Row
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
A part of a ring. `from=` is where it starts and `sweep=` how far it goes: degrees, clockwise, with 0 at the top. Without them it is a whole ring.

```gogo
Arc gauge 48x48, from=-90, sweep=180, thickness=3, color=red
```

It is as large as fits its box, and `thickness=` goes inward from there.

In a knob, draw the whole ring in a `slot` and let the slot show a part of it: `automatic=arc(from=…, sweep=…) by $value in $min..$max`. A ring that covers no more than the knob's range takes the same `from=` and `sweep=`.

<!-- line Button -->
Does something when it is pressed: a click, a tap, or Enter and Space while it has the keyboard. The press counts when it is let go over the button.

```gogo
style ToolButton min_height=36 {
    when held background=white/0.13
    when selected background=accent    // while it is on
}
Row spacing=10 {
    Button okButton .ToolButton text="OK"
    Button paintButton .ToolButton text="Paint", toggle=true
    Button colorButton .ToolButton min_width=44 {
        Rectangle swatch color=#EB6428, margin=8
    }
}
```

- **In code** the press is `Handler::OkButton`, by the button's name, or what `on:activate=` names.
- **`toggle=true`** makes a button that stays on until the next press. `when selected` is how it looks then, and `on:change=` hears on and off.
- **Its size** is that of its words or of what is in it, at least `min_width=` and `min_height=`.
- **`wrap=true`** lets its words go on in the next line. The button grows with them.

<!-- line Check -->
A box to tick. Each is on or off for itself: for one answer of several take a `Radio`.

```gogo
Check gridToggle text="Show grid", selected=true, on:change=gridChanged
// in code: Handler::GridChanged(true)
```

- **`on:change=`** comes each time the person turns it. Without an `on:` line the handler has the Check's name: `Check gridToggle` gives `Handler::GridToggle(bool)`. When code turns it, nothing comes.
- **Its look**: gogo draws a box, with a check mark on the theme's accent while it is on. Put boxes in it to draw your own, and `when selected` for how it looks while on.
- `wrap=true` lets its words go on in the next line.
- A task in a Markdown text (`- [ ] buy milk`) is a Check too and looks like the others. A press on it, or on its words, goes to the text's `on:task_toggle=`. `task .TaskCheck` in the `text_theme` gives tasks a style of their own.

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
- Write no boxes in it: it holds the child page alone.

In a page shown here, with no program behind it, the box is empty.

<!-- line Circle -->
A disc with `color=`, a ring with `border_color=` and `border_thickness=`, or both. It is as large as fits its box. With no color it draws nothing.

```gogo
Circle dot color=accent, width=12, height=12
Circle ring border_color=accent, border_thickness=1.5, width=50, height=50
```

<!-- line Column -->
Puts boxes one below the other. They touch, unless you write `spacing=`: the room between each two of them. `gap` makes room at one place.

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

In any other box, or placed by its margins over other boxes, a line is a `Rectangle`.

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
Shows a long text: a Markdown file, a log, an AI's reply that grows. Only what is in view is laid out, so a file of megabytes shows at once.

```gogo
Document notes width=fill, height=fill, padding=12, on:run_activate=linkPressed {
    Label title text="Changes", font_size=24
}
```

- **It scrolls itself**: never put it in a `Scroll`. With `height=hug` and `max_height=` it is as high as its words up to there, then scrolls. Boxes written in it stand above its text and scroll with it.
- **Its text** comes from code: `set_markdown`, `set_text` for plain text, `append_markdown` for words at the end. `text_reader` and `set_read_text` read a long file on another thread.
- **The person** selects its words with the mouse or a held finger, and copies them. The arrows, Page Up, Page Down, Home and End scroll it. A press on a link goes to `on:run_activate=`, then a web address opens in the browser. With `on:task_toggle=` a task (`- [ ] buy milk`) can be ticked, and `TaskToggle::write_into` writes the tick into the text.
- **Code** reads what is selected with `selected_source` or `selected_words`, and hears of it with `on:select=`. `select_places` selects a place and scrolls to it, `highlight_places` marks many, such as all that a search found.
- **Its look**: `text_theme=` for the parts of a Markdown text, `selection_color=`, `highlight_color=`, `bars=`.
- **As a code editor**: `editable=true`, to type in it with many carets and undo, `line_numbers=true`, `caret_line_color=`, `scroll_past_end=true`. `on:edit=` hears each change, `on:change=` that the keyboard left a changed text. `source_of` reads the text; `edit_text`, `undo` and `redo` change it from code.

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

- **It works as a `choice`**: `value=` is picked at first, and the code
  hears `Handler::PaperPicked(Paper::Letter)` and picks with
  `rt.pick(NAMES.paper, Paper::Letter)`. For a `choice` that is too long
  for its row, change that word to `DropDown`.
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
Puts boxes side by side, and goes on in the next row when one is full, as words do. `spacing=` is the room between them, both ways.

```gogo
Flow spacing=6 {
    Button tag1 text="red"
    Button tag2 text="green"
    Button tag3 text="blue"    // in the next row, when this one is full
}
```

With `orientation=vertical` they go down, then on in the next column.

<!-- line Gradient -->
Colors that run into each other. `stops=` lists them. After a color, `/0.5` says how solid it is and `@0.24` where it is, from 0 to 1.

```gogo
Gradient fade fill=linear, angle=90, stops=[white@0, blue/0.5@0.24, accent@1],
    height=40, width=100
```

- **`fill=`** says how they run: `linear` along a line, `radial` from the middle out, `conic` around the middle.
- **`angle=`** turns a linear one: at 0 it runs up, at 90 to the right.
- Give it a size: it has none of its own.

```gogo
Gradient flash fill=radial, stops=[#FFFFFF6B@0, #FFFFFF6B@0.94, #FFFFFF6B/0@1],
    width=100, height=40
```

<!-- line Grid -->
Boxes in rows and columns that line up. `cols=` says how wide the columns are: a number, `hug` for as wide as the widest cell, `fill` for the room that is left. The boxes of each `row` go into them from left to right.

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

Or give each cell a name. Each text of `areas=` is a row: names, then the row's height. A box goes where its name is, and a name written twice makes it that much wider.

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

One Grid takes one of the two ways.

<!-- line Image -->
Shows a picture file. `source=` names it: `res://`, then its path in the program. An `.svg` is sharp at every size.

```gogo
Image logo source="res://icon.svg", width=44, height=44
```

- **All of the picture shows**, in the middle of the box. `fit=` says otherwise.
- **Its size** is what you write. `width=hug` and `height=hug` take the picture's own, `aspect=natural` its shape. In a `Column`, an Image with no size is as wide as the Column and as high as its shape asks.
- **`loading=lazy`** shows the page first, and the picture once it is ready. For a page of many pictures.
- A picture that code makes goes into a `Surface draw=picture`.

<!-- line Input -->
A field to type in. `placeholder_text=` is the hint while it is empty, `max_length=` is how many letters fit. It takes the look of a `Panel`: `background=`, a border, `corner_radius=`, `padding=`.

```gogo
Input nameInput placeholder_text="Painting name", width=fill
// in code: Handler::NameInput(text), once it is done
```

- **`on:change=`** comes once the text is done and is another: at Enter, or when the keyboard leaves the field. **`on:edit=`** comes at every letter.
- **`on:key=`** hears every Enter, on the same text too, and tells Shift+Enter apart. It also hears the keys that a field does not use: Up, Down, Page Up, Page Down.
- **`unused_keys_to=results`** gives those keys to the List `results`: they pick its rows while the person types on.
- Ctrl+Z and Ctrl+Y undo and redo. Ctrl with an arrow, Backspace or Delete goes by words.
- A text that code writes (`set_text`) raises nothing.

**Many lines**: `multiline=true`. The field grows with its text up to `max_height=`, then scrolls. Enter starts a line and Ctrl+Enter is done with the text. With `commit_on_enter=true` Enter is done and Shift+Enter starts a line, as in a chat. `on:key=` then hears Up on the first line and Down on the last.

```gogo
Input prompt multiline=true, max_height=200, commit_on_enter=true,
    placeholder_text="What shall we make?", width=fill
// grows with its text to 200, then scrolls
```

<!-- line Label -->
Shows words.

```gogo
Label title text="Brush size", font_size=18, font_color=text
Label row text="Round brush", font_size=15, padding=8
```

- Their size is `font_size=`, else that of the nearest box around the Label that has one, else the theme's, else 15.
- `padding=`, `background=` and a border make a plate for the words.
- `bold=true` and `italic=true` are for all of its words. A Label that a `when` turns bold has the room of its bold words from the start, so nothing moves.

```gogo
Label picked text="Files", bold=true
Label tab text="Notes" {
    when selected bold=true
}
```

A few words can look different, or be a link. Write `text=rich"…"` with Markdown's marks: `**bold**`, `*italic*`, `[words](name)`. The `Run` with that name says how those words look and what a press on them does.

```gogo
Label saved wrap=true, width=fill, text=rich"Saved to **notes.md**. [Open it](open)" {
    Run open font_color=#2060FF, underline=true, on:activate=openNotes
}
```

Code shows Markdown in any Label with `set_markdown`. For a long text, or one to select and copy, take a `Document`.

<!-- line Layers -->
Puts boxes over each other: the last one written is on top. `halign=`, `valign=` and margins say where each one is.

```gogo
Layers padding_left=10, padding_right=10 {
    Image photo source="res://icon.svg"
    Label caption text="on top", halign=center, valign=bottom, font_size=13
}
```

It is as big as its biggest box. A press goes through it to what is under it, except on a box in it that takes the press.

`padding=` keeps every box in it away from its edges. `background=` and a border are drawn behind them.

<!-- line List -->
Rows to pick from, one for each item that the code gives. In it stand `empty`, what shows while there are no rows, and one `repeat` with a `ListItem`, the row.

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

The rows go down. `layout` puts them another way: `layout Row` side by side, `layout Flow` on in the next row when one is full, `layout Tiles` in columns.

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

- **It scrolls itself**: never put it in a `Scroll`. What stands in the List beside its rows scrolls with them. `bars=` says when its scroll bar shows.
- **How high it is**: `height=`, or the room that is left for it. `height=hug` is as high as all its rows. With `max_height=` it grows up to there, then scrolls. In a box that is only as big as what is in it, give the List a height: its rows alone ask for no room.
- **How many can be picked**: `select=one`, the default, `many`, or `off` for a menu.
- **A press on a row**, or Enter: `on:change=` if another one is picked, then `on:activate=`. On the List's line they hear all rows, and `Runtime::item_key(&page, event.node)` says which. A Button in a row takes its own press.
- **The look of a row**: gogo shows the picked one, the pressed one and where the keyboard is. A `when selected`, `when held` or `when focused` of yours takes the place of that one.
- **From code**: `rt.set_items(&mut page, tasks, &items)` gives the rows. `Runtime::selected_keys` and `Runtime::set_selected` read and write the pick, by the rows' keys. A key with no row yet is picked once its row comes.
- **A screen reader** says a row's words, "3 of 40", and whether it is picked.

<!-- line ListItem -->
One row of a `List`. The `repeat` of a List holds it, with the rest of the row in it.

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

- **Its look** is that of a `Panel`: `background=`, `padding=`, `corner_radius=`, a border. One box in it fills it. Put more than one into a `Row` or a `Column`.
- **Its states**: `selected` while it is picked, `held` while it is pressed, `focused` while the keyboard is on it. gogo shows all three by itself, until a `when` of yours says how. `hovered` shows nothing until you write one.
- **The pressed look goes** when the finger slides off the row: lifting it there does nothing.
- **Where the keyboard is** shows after a key only. A press puts it on the row unseen.
- **A press counts anywhere on the row**, except on a control in it, such as a Button, which takes its own.
- **Where it is** the List says: it takes `halign=`, `width=`, `max_width=` and `max_height=`, but no `valign=`, `aspect=`, `overlay=` or margins.
- `Runtime::item_key(&page, event.node)` says which row an event came from.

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

It holds `MenuItem`s, a `repeat` of `MenuItem`s, `Divider`s, and `Label`s
as headings.

A button can open one too: write the Menu in the Button, and call
`host.ui.open_menu(NAMES.sort)` where its press is heard. An item with
`selected=true` has a check mark:

```gogo
Button sort text="Sort", on:activate=SortPressed {
    Menu {
        Label text="Sort by", font_size=11, padding_left=12
        MenuItem byName text="Name", selected=true, on:activate=ByName
        MenuItem byDate text="Date", selected=false, on:activate=ByDate
    }
}
```

A strip of tools or pictures beside a control is a `Popup`.

<!-- line Panel -->
A box with a look: `background=`, `corner_radius=`, and `border_color=` with `border_thickness=`. `padding=` keeps what is in it away from its edges. With none of these it draws nothing.

```gogo
Panel card background=#27282C, corner_radius=6, padding=12 {
    Label text="content with breathing room", font_size=14
}
```

A file can start with a `Panel` instead of a `View`. It then makes a part, such as a toast or a progress bar, not a whole page.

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
One of the answers in a `choice` or a `DropDown`. To pick one lets go of the others.

```gogo
Column sizePick spacing=4 {
    choice size value=medium {
        Radio small  text="Small"
        Radio medium text="Medium"
        Radio large  text="Large"
    }
}
// in code: Handler::Size(Size::Large)
```

- The `choice` hears the pick, not the Radio: `Handler::Size(Size::Large)`, by the names of both.
- `when selected` is how the picked one looks.

<!-- line Rectangle -->
One flat color. It can have a `corner_radius=` and a border.

```gogo
Rectangle swatch color=#EB6428, width=24, height=24
```

For colors that run into each other take a `Gradient`, for a box with something in it a `Panel`.

<!-- line Row -->
Puts boxes side by side. They touch, unless you write `spacing=`: the room between each two of them. `gap` makes room at one place.

```gogo
Row spacing=10 {
    Button paintButton text="Paint", min_height=36
    gap fill
    Button undoButton text="Undo", min_height=36
}
```

<!-- line Run -->
How a few words of a Label look, and what a press on them does. The words are `[words](name)` in the Label's `text=rich"…"`, and the `Run` has that name.

```gogo
Label tip wrap=true, width=fill, text=rich"Read the [guide](guide) first." {
    Run guide font_color=#2060FF, underline=true,
        url="https://example.com/guide" {
        when hovered { font_color=#4080FF }
    }
}
```

- It takes `font=`, `font_size=`, `font_color=`, `background=`, `bold=`, `italic=`, `underline=`, `when hovered` and `when held`.
- `on:activate=` hears the press. `url=` then opens the address in the browser, unless the handler calls `event.prevent_default()`.
- A press counts on the letters, on every line they are on. For a finger, a little above and below them too.
- Words that turn bold under the mouse move nothing: they have the room of their bold letters from the start.

<!-- line Scroll -->
Scrolls one box that is larger than itself. Give the `Scroll` a size and let what is in it grow. A finger drags it, the mouse's wheel turns it. A drag that starts on a button scrolls, and does not press the button.

```gogo
Scroll height=100, width=hug {
    Column spacing=8 {
        Label text="a long list..."
        // ...
    }
}
```

- **Which way**: down. `allow=horizontal` scrolls sideways, `allow=both` both ways.
- **The way it does not scroll**, what is in it is as wide as the `Scroll`: a text with `wrap=true` goes on in the next line there, and a long line is cut at the edge.
- **Its bars**: `bars=auto`, the default, shows them over the content, while the mouse is on it or it scrolls. `reserve` keeps room for them beside it, `always` and `never` do as they say. It scrolls with `never` too.
- **As high as what is in it, up to a limit**: `height=hug` with `max_height=`. With `height=hug` alone it never scrolls.

```gogo
Scroll menu width=hug, height=hug, max_height=300, bars=never {
    Column spacing=4 {
        Button newGame text="New Game"
        Button cont text="Continue"
    }
}
```

<!-- line Slider -->
Picks a number with a drag. `min=` and `max=` are its ends, `value=` is where it starts. With `step=` it takes only the numbers of those steps.

```gogo
style Scrubby { when held scale=1.02 }
Slider sizeSlider .Scrubby min=1, max=300, value=80, width=fill,
    on:change=sizeChanged
// in code: Handler::SizeChanged(80.0)
```

- **`on:change=`** comes once, when it is let go at another number. **`on:edit=`** comes at every step of the drag.
- The arrow keys move it one step, and each is a `change`.
- `when held` is how it looks during the drag.
- `on:press=` and `on:release=` hear the drag start and end.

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
  no `rotate=` on it or on a box it is in.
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
Tiles in columns that are all as wide, as on a phone's start page. `cols=` says how many columns. The tiles go in the order you write them, and on in the next row when one does not fit.

```gogo
Tiles cols=2 {
    Label text="top picks", full_row=true, font_size=24
    Panel a background=teal { Image source="res://icon.svg", aspect=natural }
    Panel b background=purple { Image source="res://icon.svg", aspect=natural }
    Panel wide span=2, background=orange, height=60
}
```

- `span=2` makes a tile two columns wide, `full_row=true` as wide as the row.
- `spacing=` is the room between tiles, both ways. Without it they touch.
- A tile is as high as what is in it. With `aspect=natural` an `Image` keeps its shape, so square pictures make square tiles.
- What is too wide for its tile lies over the next one. Cut it, with `clip_text=end` on a Label or `clip_contents=true` on a box, or make the tile wider.

<!-- line Toggle -->
A switch, on or off. `value=1` starts it on.

```gogo
Toggle mute value=1, on:change=OnMuteChange
```

- **`on:change=`** comes once the switch rests on its other side: `Handler::OnMuteChange(bool)`. Without an `on:` line the handler has its name: `Toggle mute` gives `Handler::Mute(bool)`.
- **`when selected`** is how it looks while on. It follows the knob during a drag too; `change` waits until the knob is let go.
- Code turns it with `Runtime::set_value`.
- `wrap=true` lets its words go on in the next line.

```gogo
style DimWhenOff for=Toggle {
    when selected opacity=1
    when disabled opacity=0.3
}
Toggle wifi .DimWhenOff opacity=0.7
```

A tap moves the knob over in 0.12 seconds. A `transition` says how long it takes, `duration=0` makes it jump:

```gogo
Toggle slowSwitch text="Slow" {
    transition duration=0.3, easing=cubic_out
}
```

The switch and the knob keep their look. For another one, write a widget with `behavior toggle`, and in it a `slot track` with a `slot thumb`.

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
The page: every other box is inside it. A file that makes a page starts with `View`.

It fills the window and has no color of its own. You place what is in it freely, with `halign=`, `valign=` and margins, and boxes may lie over each other. `padding=` keeps them away from the page's edges.

```gogo
View settingsSheet {
    Panel card interactive=true, margin_left=40, margin_right=40,
            valign=center, background=#1F1F1FFF, padding=12 {
        Label text="Settings", font_size=24
    }
    Button closeButton text="X", 44x44, halign=right, valign=top
}
```

`background=` and `corner_radius=` give the page a plate of its own.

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
In an `anim`: starts this step together with the one before it. `then` starts it after that one instead. The first step has neither, and each later one needs one of the two.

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

A `then` after some `and`s waits for all of them.

<!-- line anim, state anim -->
A movement that plays and is over. Each step says what moves, `from=` where, `to=` where, and for how long. `and` starts a step together with the one before it, `then` after it.

```gogo
// the side pane comes in and the content appears, then the title grows a little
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

**To play it**: `on:show=play(appear)` as the page shows, `on:activate=play(nudge)` at a press, `anim=` in a `transition` as a state changes, or `Runtime::play` from code.

`each .MenuButton` moves every box with that style, one after the other:

```gogo
// each button slides in, a little too far and back, then grows a little
style MenuButton min_width=160, min_height=48
anim enter duration_each=0.4 {
    each .MenuButton stagger_by=0.1 {
        translate.x from=140, to=0, easing=back_out   // too far, and back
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

`autoreverse=true` goes there and back:

```gogo
// a button that asks to be seen
anim nudge {
    saveButton.scale to=1.1, duration=0.12, autoreverse=true
}
Button saveButton text="Save", on:activate=play(nudge)
```

- **What can move**: the place (`translate`), the size (`scale`), the turn (`rotate`), `opacity`, and the numbers and colors of a box.
- **On the `anim` line**, for all steps: `duration_each=`, `easing=`, `autoreverse=true`. What a step says itself counts more. `repeat=forever` and `speed=` are for the whole.
- **More steps**: `group { }` holds some that belong together, `play other` plays another anim, `delay=` waits.
- **In a widget** each one placed has its own: `play(x)` in it plays that one, `Runtime::play_in` does it from code.

<!-- line any, state any -->
In a `transition`: every state. `any -> held` is for each way into `held`, `held -> any` for each way out of it. A `transition` with no arrow is for every change.

```gogo
style Springy min_width=88, min_height=36 {
    transition any -> held duration=0.05, easing=cubic_out
    transition held -> any duration=0.3,  easing=back_out
    when held scale=0.94
}
Button pushButton .Springy text="Push"
```

Where more than one fits, the most exact counts: `hovered -> held` before `any -> held`, that before `held -> any`, and the one with no arrow last.

<!-- line arrangement, state arrangement -->
A name for another way that the page can be: a drawer open, a toolbar large. `when <name>` at the top of the file says what is different then, by box and property.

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

- **To change to it**: `go(name)` at a press, `toggle(name)` for there and back, `Runtime::go` from code. `base` is the page as it is written.
- **A `transition`** says how long the change takes. Without one it happens at once.
- **What can change**: the size of any box, the margins, `halign=` and `valign=` of a box in a `Layers` or a `View`, and where a box is (`seat`). `min_width=` holds in it too.

In a widget, each one placed has its own. A tap on the left drawer opens the left one alone. From code: `Runtime::go_in`.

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
Gives the item of a `repeat` a name of its own, in place of `$item`. It stands before `by`.

```gogo
Column {
    Label text="Brushes"
    repeat brushes as $brush by $brush.id {
        empty { Label text="no brushes yet" }
        Label text=$brush.name
    }
}
```

It reads better in a long row, and is needed where the file has another `$item`.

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
The page as it is written, with no arrangement on. `go(base)` goes back to it, and so does the second press of a `toggle(name)`.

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

In a `transition`, `base -> expanded` is for the way there. The way back takes the same time, unless `expanded -> base` says another.

<!-- line behavior, state behavior -->
In a widget: what a drag, the keys and the mouse's wheel do to its value. gogo has two, `slider` and `toggle`.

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

- **`slider`**: a press or a drag on its `slot track` moves the value. The arrows, Home, End and the wheel step it.
- **`toggle`**: a tap, Enter or Space takes it to its other end, a drag to the end that is nearer. In it stand a `slot track` and a `slot thumb`.
- **`by $value in $min..$max`** says which value it moves, and from where to where. With `step=` it takes only those steps. Without it, `key_unit=` is how far a key goes: a number, or `5%` of the way.
- **The box of the widget hears it**: `on:edit=` during the drag, `on:change=` when it is let go at another value, `on:press=` and `on:release=` at the start and the end. `on:change=emit(value_changed)` tells the page.
- **States**: `held` holds during the drag. With `selected` in `state_builtin`, that holds while the value is past the middle.
- **One of your own**: a Rust type that is a `gogo_ui::Behavior`, named to the build (`CompileOptions::behaviors`) and given to the page's `Input` (`input.register`).

<!-- line by, state by -->
What tells the items of a `repeat` apart. With it, a row keeps what it has when the items are sorted, added or taken out: its pick, what is typed in it.

```gogo
Column {
    Label text="three key shapes"
    repeat tasks by $item.id { empty { } Label text=$item.title }
    repeat names by $item { empty { } Label text=$item }
    repeat rows by $item.meta.uuid { empty { } Label text=$item.name }
}
```

- The key is a text or a whole number. `by $item` takes the item itself. `$item.meta.uuid` is one field, with the name `meta.uuid`.
- Two items with the same key: nothing changes, and `set_items` returns the error.
- Without `by`, code says how many rows there are (`Runtime::set_count`) and fills them itself.

<!-- line choice, state choice -->
Radios of which one is picked. Put them into rows and columns as you like: all in the `choice` are one group.

```gogo
Column pickHost spacing=4 {
    choice size value=medium {
        Row {
            Column { Radio small text="Small"; Radio medium text="Medium" }
            Column { Radio large text="Large" }
        }
    }
}
// in code: Handler::Size(Size::Large)
```

`value=` is the one picked at first. The code hears the pick by the names of both: `Handler::Size(Size::Large)`.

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
Gone: gogo has one word, `widget`. A widget that is dragged or pressed says so with `behavior`, `state_builtin`, `state` and `keys`.

```gogo
widget Fader $value=0, $min=0, $max=100, $step=0 {
    behavior slider by $value in $min..$max, step=$step
    state_builtin hovered, focused, disabled, held   // held: during the drag
    signal value_changed(f64), drag_started, drag_ended
    transition duration=0.12, easing=cubic_out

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

A widget's own Rust can hear the mouse and the finger instead: write a `code` line, `on:pointer=` on a box in it, and `keys`.

<!-- line disabled, state disabled -->
While the box can't be used, because of `disabled=true`. It hears no press and no key. `when disabled` is how it looks then.

```gogo
style Dimmy min_width=88, min_height=36 {
    when disabled opacity=0.4
}
Row spacing=8 {
    Button okButton .Dimmy text="OK"
    Button lockedButton .Dimmy text="Locked", disabled=true
}
```

Code turns it on and off.

<!-- line each, state each -->
In an `anim`: one movement for many boxes. `each .Chip` is every box with that style, in the order of the file. `stagger_by=` is how much later each one starts than the one before it.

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

The lines in it name no box: `each` did. Write an `each` with `stagger_by=` as the last step. How long it takes depends on how many boxes there are, so nothing can follow it.

<!-- line emit, state emit -->
In a widget: raises one of its signals. `on:activate=emit(saved)` tells it to whatever the widget is in, which hears it with `on:saved=`. That is the page, or another widget that passes it on.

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
        EditBar tools on:saved=emit(saved)   // the Editor passes it on
        Label text="Draft"
    }
}

Editor editor on:saved=Save
```

- The widget names the signal on its `signal` line. A signal with a value takes it from the event.
- In a widget with a `code` line, `emit` goes past the code. A line that names a handler (`on:activate=StepUp`) goes to it.
- On a page there is no widget around the box: write the handler's name, `on:activate=Save`.

<!-- line empty, state empty -->
What shows while a `repeat` has no rows, also at the start, before the code gave any. Write it first in the `repeat`.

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

What is beside the `repeat` stays, such as a title. A `List` must have an `empty`, beside its `repeat` and not in it. `empty { }` says that nothing shows.

<!-- line focus_within, state focus_within -->
While the keyboard is on this box or on anything in it. On a page of settings the slider has the keyboard, and its whole row lights up.

```gogo
// a page of settings: Up and Down go from row to row, Left and Right move
// the slider in the row, and the whole row lights up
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

With two panes, the one the person works in can be lighter:

```gogo
style ActivePane border_thickness=1, border_color=#FFFFFF30, background=#00000000 {
    when focus_within background=#FFFFFF14
}
```

It shows after a key, not after a press. Every other state of the box counts more.

<!-- line focused, state focused -->
While the keyboard is on the box, after Tab or an arrow. A press puts it there too but shows nothing, so no ring stays behind after a click. A text field always shows it.

```gogo
// a menu: the row the keyboard is on is larger, in place of the ring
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

A Button has a ring by itself. A `when focused` of yours takes its place. To light up the row around a control, take `focus_within`.

From code, `Input::focused()` says which box has the keyboard.

<!-- line gap, state gap -->
Room at one place of a `Row` or a `Column`. A number is that much room. `fill` is all that is left: it pushes what follows to the far end.

```gogo
Column {
    Label a text="above", font_size=14
    gap 12        // this much
    Label b text="below", font_size=14
    gap fill      // all that is left: OK goes to the bottom
    Button okButton text="OK"
}
```

It draws nothing and has no name. For room with a look, take a box.

<!-- line go, state go -->
At a press, or another event: changes the page to an `arrangement`. `go(base)` goes back. A `transition` says how long it takes.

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

For there and back with one button take `toggle(name)`. From code it is `Runtime::go`. In a widget that has arrangements of its own, it changes the widget that the box is in.

<!-- line group, state group -->
In an `anim`: steps that belong together. What its line says is for each of them: `duration_each=`, `easing=`, `autoreverse=`. What a step says itself counts more. With a name, another group can start after it (`after=dim`).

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

`duration_each=` is how long each step takes, not all of them. The steps in a group need their `and` or `then` too.

What a step can move:

| Word | What moves |
|---|---|
| `translate.x`, `translate.y` | where the box is drawn, to the right and down |
| `scale`, `scale.x`, `scale.y` | how large it is drawn |
| `rotate` | how far it is turned, in degrees |
| `opacity` | how solid it is, from 0 to 1 |
| `background`, `font_color` and the other colors | the color, or how solid it is alone: `background.a` |
| `corner_radius`, `border_thickness`, `font_size`, a Gradient's `angle` and `stops` | that number, those colors |
| `width`, `height`, `min_width`, `min_height`, each side's margin and padding | the box itself |

The last row lays the page out again at every frame. Where only the look has to move, take `scale` or `translate`. For a change that stays, take an `arrangement`.

<!-- line held, state held -->
While the mouse or a finger is down on the box. `when held` is how it looks then.

```gogo
style Pressy min_width=88, min_height=36 {
    transition any -> held duration=0.05, easing=cubic_out
    transition held -> any duration=0.2,  easing=cubic_out
    when held background=white/0.13, scale=0.97
}
Button tryButton .Pressy text="Press me"
```

It is for what can be pressed: a Button and its like, a Slider and a Toggle during their drag, a row of a List, and a widget with `state_builtin held`. For a look that stays take `selected`.

<!-- line hovered, state hovered -->
While the mouse is over the box. A finger never is, so let nothing depend on it.

```gogo
style Hovery min_width=88, min_height=36 {
    transition duration=0.15, easing=cubic_out
    when hovered background=white/0.08
}
Button overButton .Hovery text="Hover me"
```

<!-- line key, state key -->
In an `anim`: the value at one moment. `t=` is the moment, in seconds from the start of the step, `v=` the value then, and `easing=` how it gets there. The last key ends the step.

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

`jump=true` gets there at once. Two keys with the same `t=` do so too.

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
How the rows of a List lie. What its line says is for the rows alone: `spacing=` is the room between them.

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

| Word | How the rows lie | The List scrolls |
|---|---|---|
| `layout Column` | one below the other, as without the block | down |
| `layout Row` | side by side | sideways |
| `layout Flow` | side by side, then on in the next row | down |
| `layout Tiles` | in `cols=` columns that are all as wide | down |

The arrow keys go the way the rows lie. In the block stands the `repeat` alone: `empty` and all else stand beside the block. With `layout Row`, `width=hug` makes the List as wide as its rows, up to `max_width=`.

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
At an event: plays an `anim`, with no code. `on:show=play(x)` plays it as the box shows, also when the page starts, and `on:hide=play(x)` before the box is gone. As a step of an anim, `play badgeIntro` plays another one in it.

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

An anim with `repeat=forever` can't be a step: it never ends.

**From code**: `Runtime::play`, `Runtime::is_playing`, `Runtime::stop`. With `restore = true`, `stop` puts everything back as it is without the anim. With `false` it stays where it was. An anim that ends by itself leaves everything where it ended.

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
// code plays `pulse`: the dot grows to 1.2 and back, again and again
// code stops it: the dot is at 1 again, or at 0.9 while it is held
```

<!-- line repeat, state repeat -->
Makes what is in it once for each item that the code gives. `$item` is the item, and `by $item.id` is what tells the items apart. The rows are boxes of what is around the `repeat`: in a `Column` they go down.

```gogo
Column spacing=8 {
    Label text="Today"
    repeat tasks by $item.id {
        empty { Label text="Nothing due today" }
        Label text=$item.title
    }
}
```

`as $brush` gives the item another name. It reads better, and is needed where `$item` is taken.

```gogo
Column spacing=4 {
    Label text="Brushes"
    repeat brushes as $brush by $brush.id {
        empty { Label text="no brushes yet" }
        Button text=$brush.name, on:activate=OnBrushActivate
    }
}
```

**In code**, give the `repeat` all of its items each time one changes, by its name (`NAMES.tasks`). An item is a record of fields. A row whose key is still there keeps its box, with the new data on it.

```rust
fn task(id: i64, title: &str, done: bool) -> Item {
    Item::Record(vec![("id".to_string(), ItemValue::Int(id)), ("title".to_string(), ItemValue::Str(title.to_string())), ("done".to_string(), ItemValue::Bool(done))])
}
```

```rust
    host.rt.set_items(&mut host.page, tasks, &[task(1, "Buy milk", false), task(2, "Call mom", true)]).expect("two rows with different keys");
```

- **An event in a row** tells which row: `on:activate=CellPicked` gives `Handler::CellPicked(row)`, and `Runtime::item_key(&page, event.node)` is its key.
- **Two items with the same key**: nothing changes, and `set_items` returns the error.
- **Without `by`**, code says how many rows there are (`Runtime::set_count`) and fills them itself.
- **For rows to pick, or that scroll**, put the `repeat` in a `List`, with a `ListItem` in it.

<!-- line row, state row -->
One row of a `Grid`. Its boxes go into the columns of `cols=`, from left to right. `height=` is how high the row is.

```gogo
Grid cols=[hug, fill] {
    row height=30 { Label k text="Name", font_size=14; Input v }
    row { skip; Label hint text="left track empty", font_size=12 }
}
```

<!-- line screen, state screen, state screen.portrait, state screen.landscape, state screen.portraitSmall, state screen.portraitMedium, state screen.portraitLarge, state screen.landscapeSmall, state screen.lotsOfSpace -->
How the page is on another screen. You can ask two things:

- **Which way it stands**: `when screen.portrait`, higher than wide, or `when screen.landscape`.
- **How much room there is**: `when screen.portraitSmall`, `portraitMedium`, `portraitLarge`, `landscapeSmall` or `lotsOfSpace`.

```gogo
when screen.landscape {
    optionsPane.halign = left    // in place of what its own line says
    optionsPane.width = 280      // all else stays as its line says
    optionsPane.margin_left = 60
    hintLabel.opacity = 0.5
}

Layers stage {
    Panel optionsPane margin_left=60, margin_right=60, valign=top, height=200
    Label hintLabel text="rotate me", halign=center, valign=bottom
}
```

- **For "is it sideways?"** ask which way it stands: `lotsOfSpace` is a large tablet held either way.
- **Both hold at once**, so one property can hang on one of them only. To ask for the two together: `when screen.landscape screen.lotsOfSpace`, which way first.
- **Together with an arrangement**: `when expanded screen.landscapeSmall`, the arrangement first.
- **Where two blocks set the same thing**, the one with more conditions counts, else the later one in the file.
- **What can change**: how a box looks, the size of any box, its `halign=` and `valign=`, the margins of a box in a `Layers` or a `View`, and where a box is (`seat`). A `min_width=` on the box holds in it too.
- **It changes at once**, as the window does. No `transition` applies.
- **In a style or a box** it works too: `when screen.landscape opacity=0.5`.

TurboDot tells gogo the screen's size. Another program does it with `Runtime::set_screen`.

<!-- line script, state script -->
Gone, with the Godot addon. `behavior` says what a drag does to a widget now.

```gogo partial
widget Knob $value=0, $min=0, $max=1 {
    behavior slider by $value in $min..$max   // or one of your own
    ...
}
```

A widget that hears the mouse in its own Rust has a `code` line, and `on:pointer=` on a box in it.

<!-- line seat, state seat -->
A place that another box can move to: a bar that is below on a phone and beside on a tablet. `seat sideSeat` keeps the place. `savedStack.seat = sideSeat` in a `when` moves the box there. When the `when` ends, the box goes back.

```gogo
Row {
    Column mainColumn {
        Rectangle recents color=#444444FF, 36x180
        // savedStack is here most of the time
        Column savedStack {
            Rectangle saved color=#888888FF, 36x36
        }
    }
    seat sideSeat                    // its place on a wide screen
}

when screen.landscapeSmall {
    savedStack.seat = sideSeat
}
```

- Leave the seat empty, and write the box where it is most of the time.
- An empty seat takes no room, but in a `Row` with `spacing=` it counts as one box more. A size on its line (`seat socket width=200`) keeps that room.
- One box at a time can be in it.
- The `when` is one at the top of the file: a screen's size, an arrangement, or both. Of two that hold, the one with more conditions counts, else the later line.
- The box moves at once. With a `transition` for the arrangement it glides.

```gogo
arrangement previewAbove

when previewAbove {
    ball.seat = aboveSeat
}

Row strip {
    Column ballHome {
        Rectangle ball color=#888888FF, 40x40
    }
    seat aboveSeat
}
```

`home` is the box's own place. Write it in a `when` with more conditions than the one that moved the box away:

```gogo
arrangement open

when screen.landscapeSmall {
    band.seat = barSlot        // closed: the band is in the bar
}
when open screen.landscapeSmall {
    band.seat = home           // open: the band is at its own place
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

A `slot` is something else: there a page puts its boxes into a widget.

<!-- line selected, state selected -->
While the box is on, or picked: a Button with `toggle=true`, a Check, a Toggle, the picked Radio, a picked row or tab. It stays until the next press, where `held` ends with the press.

```gogo
style Chosen min_width=88, min_height=36 {
    transition any -> selected duration=0.1, easing=cubic_out
    when selected background=accent
}
Button muteButton .Chosen text="Mute", toggle=true
```

In a List it is about the row. Write `when selected` on the `ListItem`, not on a box in it.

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
In an `anim`: the box that the anim plays for. A style can't know the names of the boxes that take it, so an anim that it plays says `self`.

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

In an anim of the page, write the box's name.

<!-- line signal, state signal -->
What a widget tells the page that uses it. A box in the widget raises it with `emit(saved)`, and the page hears it with `on:saved=`.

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

- **It can carry one value**, with its type: `signal value_changed(f64)`. The value comes from what raises it: a number from a Slider, `bool` from a Check or a Toggle, none from a Button. A value of another type comes from the widget's code (`cx.emit`).
- **In code** it is `Handler::VolumeChanged(0.5)`. `on:saved=go(…)`, `toggle(…)` and `play(…)` need no code.
- **A widget in a widget** passes it on: `on:changed=emit(stepped)`.
- **Its name** says what happened, in the widget's words: `value_changed`, `undo_pressed`. gogo's own events, such as `change`, are taken.

<!-- line signals, state signals -->
Gone. A widget names what it tells the page on a `signal` line now. A box in it raises that with `emit`, and the page hears it with `on:<signal>=`.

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
A cell of a `Grid` with nothing in it. Write it for a hole, and where a box of the row above reaches down with `row_span=`.

```gogo
Grid cols=[60, 60] {
    row {
        Rectangle a color=red, height=24
        Rectangle tall color=blue, row_span=2
    }
    row {
        Rectangle b color=green, height=24
        skip                    // `tall` reaches down to here
    }
}
```

<!-- line slot, state slot -->
Where the boxes go that a page puts into a widget.

```gogo
widget Card {
    Panel background=panel, corner_radius=6, padding=12 {
        slot
    }
}

Card { Label text="I fill the slot", font_size=14 }
```

A widget can have more than one, with names: `slot header { Label text="untitled" }`. What is in the braces shows when the page puts nothing there. The page fills it with a `slot header { … }` of its own, and its other boxes go into the `slot` with no name.

<!-- line state, state state -->
In a widget: a state of its own, such as `clipping`. Code turns it on and off (`Runtime::set_custom`), and `when clipping` is how the widget looks then.

```gogo partial
widget Fader $value=0, $min=0, $max=100 {
    behavior slider by $value in $min..$max
    state clipping   // code: rt.set_custom(&page, fader, "clipping", true)
    ...
}

Fader vol { when clipping opacity=0.85 }
```

The states that gogo keeps itself, such as `hovered`, are on the `state_builtin` line. A state of your own counts more than `held` and less than `disabled`.

<!-- line state_builtin, state state_builtin -->
In a widget: which states gogo keeps for it. They are `hovered`, `focused`, `focus_within`, `disabled`, `held` and `selected`. A `when` on the widget can ask only for those that this line lists.

```gogo partial
widget Knob $value=0, $min=0, $max=1 {
    behavior slider by $value in $min..$max
    state_builtin hovered, focused, disabled
    ...
}
```

- `focused` also lets Tab and the arrow keys reach the widget.
- `held` holds while it is pressed or dragged.
- `selected`, in a widget with a `behavior`, holds while its value is past the middle.

<!-- line style, state style -->
A look with a name. A box takes it with `.Name`, and what the box says itself counts more.

```gogo
style ToolButton min_height=36 {
    transition any -> held duration=0.05, easing=cubic_out
    transition held -> any duration=0.2,  easing=cubic_out
    when held background=white/0.13
}

Button paintButton .ToolButton text="Paint"
```

It can hold `when`, how the box looks while it is pressed or picked, and `transition`, how long that change takes. With `extends=` it starts from another style.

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
How the parts of a Markdown text look, written once: the headings (`h1` to `h6`), `code`, `link`, `quote`, the items of a `list`, each `task`. A Document also has `code_block`, `quote_bar`, `rule`, `picture` and `table`. A part it does not name keeps gogo's look.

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

- **To use it**: `text_theme=Reader` on a Label or a Document, `theme text_theme=Reader` in a box for all texts in it, or `theme { text_theme = Reader }` for the page. The nearest one counts.
- **`extends=`** starts from another one.
- **For a dark page**: `theme dark { text_theme = Night }`. Give it another name than the variant's.

<!-- line theme, state theme -->
What the boxes of a page share. It has three forms:

- **`theme { … }`** at the top of a file: `$values`, colors, and how each kind of box looks. A `$value` can stand outside of it too.
- **`theme dark { … }`**: other values, for as long as the code picks `dark` (`Runtime::set_theme_variant`).
- **`theme font_size=15`** in a box: the size of every text in it that has none of its own.

```gogo
$accent = #E51400
theme dark {
    $accent = #FF6B4A     // while the page is dark
    red = #FF5C49         // gogo's own color names too
}

View root {
    theme font_size=15    // each Label in the page with no size of its own
    Column spacing=6 {
        Label themed text="reads the subtree default"
        Rectangle stripe color=$accent, size=140x10
    }
}
```

<!-- line then, state then -->
In an `anim`: starts this step when the one before it is over, and all that runs together with that one. `and` starts it at the same time instead.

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

- `offset=0.1` starts it that much later, `offset=-0.1` that much sooner.
- `then delay=2` waits.
- A group with `after=` is not in this order: a `then` that follows it waits for the step before the group.

<!-- line toggle, state toggle -->
At a press, or another event: changes the page to an `arrangement`, and back at the next press.

```gogo
arrangement expanded
transition duration=0.2, easing=cubic_out
when expanded {
    bar.height = 120
    moreButton.rotate = 180   // the arrow points up
}
Layers stage width=240, height=200 {
    Rectangle bar color=accent, width=200, height=50, halign=center,
        valign=top
    Button moreButton text="v", min_width=88, halign=center,
        valign=bottom, on:activate=toggle(expanded)
}
```

Let the arrangement's `when` say how the button looks. A `toggle=true` on the button is a second thing that is on or off, and the two could come to differ.

<!-- line transition, state transition -->
How long a change takes, and how it moves. `any -> held` is for the way there, `held -> any` for the way back. In a style or a box it is about that box's states, at the top of a file about an `arrangement`.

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

`anim=` plays an anim at that change. It needs no `when`:

```gogo
anim nudge { self.scale to=0.95, duration=0.1, autoreverse=true }
Button saveButton text="Save" {
    transition any -> held anim=nudge
}
```

<!-- line uses, state uses -->
Takes the values, styles, widgets and anims of another file. The path starts at this file's folder.

```gogo partial
uses "styles/theme.gogo"
uses "widgets.gogo"
```

A style or a widget written again later takes the place of the first one. A `$value`, an anim or an arrangement can be written once only.

<!-- line when, state when -->
What is different while something is so. It ends by itself.

```gogo
style ToolButton {
    when held background=white/0.13, scale=0.97
}
arrangement expanded
when expanded {
    bar.height = 90     // the box's name, then what changes
}
Layers stage width=220, height=160 {
    Rectangle bar color=teal, width=200, height=50, halign=center,
        valign=top
    Button goButton .ToolButton text="expand", min_height=36,
        halign=center, valign=bottom, on:activate=go(expanded)
}
```

- **In a style or a box**, it is about that box: `held`, `hovered`, `focused`, `disabled`, `selected`.
- **At the top of a file** you write the box's name too (`bar.height = 90`), and it is about an `arrangement` (`when expanded`), or the screen (`when screen.landscape`, `when screen.landscapeSmall`).
- **Two at once**: `when expanded screen.landscapeSmall`, the arrangement first, or `when screen.landscape screen.lotsOfSpace`, the orientation first.

`transition` says how long the change takes.

<!-- line widget, state widget -->
A part to use again. A `$value` on its line is what each use can set, with what it is when nobody sets it. All that it shows is in one box.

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

- **`slot`** is where the boxes go that a page puts into it.
- **`signal`** is what it tells the page. A box in it raises the signal with `emit(…)`, the page hears it with `on:<signal>=`. One that the page does not name goes nowhere.
- **When a `$value` changes**, all that reads it follows. A `behavior`, the widget's code or the page's code changes it.
- **Lines beside the box** say what else it has: `behavior` (what a drag does), `state_builtin` and `state` (its states), `keys` (the keys it hears), `code` (a Rust struct of its own), `anim` and `style`.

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
In an `anim`, on a `group`: starts it when the group it names is over, whatever else plays meanwhile. It is for what does not fit into the order of `and` and `then`.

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

- Such a group has no `and` or `then`: the name says when it starts.
- Only a `group` with a name can be waited for. It may stand later in the anim.
- With `offset=-0.05` it starts a little before the other is over.

<!-- property align, step align -->
Where a `Popup` is along the side it opens on: `start`, `center` or `end`. Without it: `center`.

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

- On `side=top` and `side=bottom`, `start` puts the left edges in line, `end` the right ones.
- On `side=left` and `side=right`, `start` puts the top edges in line, `end` the bottom ones.

<!-- property allow, step allow -->
Which ways a `Scroll` goes: `vertical`, `horizontal` or `both`. Without it, down.

```gogo
Scroll page height=120, allow=vertical, bars=never {
    Column spacing=8 {
        Label text="row one"
        Label text="row two"
    }
}
```

- The way it does not go, what is in it is as wide as the `Scroll`: a text with `wrap=true` goes on in the next line there.
- A way that it goes needs a size: a number, `fill`, or `hug` with a limit (`width=hug, max_width=300`). With `hug` alone all of it shows, and nothing is left to scroll.
- A `List` goes the way its `layout` says: `layout Row` sideways.

<!-- property angle, step angle -->
Which way the colors of a linear Gradient run, in degrees, clockwise: 0 is up, 90 to the right.

```gogo
Row spacing=8 {
    Gradient up    angle=0,  stops=[charcoal, accent], width=70, height=40
    Gradient right angle=90, stops=[charcoal, accent], width=70, height=40
}
```

It is for `fill=linear` alone. Write it, or `from=` and `to=`, not both.

<!-- property anim, step anim -->
In a `transition`: an `anim` that plays with the change. When the state ends, it stops, and what it moved goes back at once.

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

What the anim moves can't be what the `when` sets too: leave it to one of them.

<!-- property areas, step areas -->
The cells of a `Grid` by name, one text for each row: the names from left to right, then `:` and the row's height. A box goes where its name is.

```gogo
Grid cols=[90, fill], height=200,
    areas=["header header : 40",
           "nav    body   : fill"] {
    Rectangle header color=charcoal
    Rectangle nav    color=teal
    Rectangle body   color=purple
}
```

- A name in cells side by side, or in rows below each other, makes the box that large. Its cells must make a rectangle.
- `.` is a cell with nothing in it.
- Every row needs its height here: `row_height=` is for a Grid with `row` blocks.

<!-- property aspect, step aspect -->
The shape of a box: its width divided by its height. 1 is a square, 1.78 a wide screen. You write one side, and the other follows.

```gogo
Layers {
    Rectangle wide color=#4488CCFF, width=fill, aspect=1.78,
        margin_left=12, margin_right=12
    Rectangle square color=#CC8844FF, width=fill, height=fill, aspect=1
}
```

- With `fill` on both sides the box is the largest of that shape that fits, in the middle.
- With both sides written as numbers there is nothing left to follow: leave one out.
- **`aspect=natural`** is the shape of an `Image`'s own picture. A picture with `loading=lazy` has no shape until its size is known.

```gogo
Tiles cols=2 {
    Panel a background=#222222FF { Image source="res://icon.svg", aspect=natural }
    Panel b background=#444444FF { Image source="res://icon.svg", aspect=natural }
}
```

A number works in a `Layers`, a `View` or a `slot`, `natural` everywhere.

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
In an `anim`: `autoreverse=true` plays a step there and back again. On a `group` or on the `anim` line it is for every step in it.

```gogo
anim pulse repeat=forever {
    dot.scale to=1.25, duration=0.5, autoreverse=true
}
Circle dot width=24, height=24, color=accent, on:show=play(pulse)
```

What waits for the step waits for the way back too. With `repeat=forever` on the `anim` line it goes on and on.

<!-- property background, step background -->
The color behind what is in a box. It changes the color and nothing else.

```gogo
Panel plate background=charcoal, corner_radius=6, padding=10 {
    Button okButton text="OK" {
        when held background=white/0.13
    }
}
```

- A Panel and a View have none until you write one. A Button starts with a dark plate.
- A Button does not change by itself while it is pressed: write `when held background=…`.
- For the color of words take `font_color=`, for a Rectangle or a Circle `color=`.

<!-- property bars, step bars -->
When the scroll bar of a `Scroll`, a `List` or a `Document` shows. It scrolls with each of them.

```gogo
Scroll page height=120, bars=never {
    Column spacing=8 {
        Label text="glides with no bar"
    }
}
```

- **`auto`**, the default: over the content, while the mouse is on the box or it scrolls.
- **`reserve`**: comes and goes in the same way, beside the content, in room that is always kept for it.
- **`always`**: always there, in that room.
- **`never`**: not at all, as on a phone.

`bars=` is for both ways at once. Which way a box scrolls, `allow=` says.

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
The color of a box's border. It needs `border_thickness=` too: one alone draws nothing.

```gogo
Row spacing=10 {
    Panel framed background=panel, border_color=accent, border_thickness=2,
        padding=10 {
        Label framedText text="framed", font_size=14
    }
    Circle ring width=44, height=44, border_color=accent, border_thickness=2
}
```

A `Circle` with the two is a ring.

<!-- property border_dash, step border_dash -->
Makes a box's border dashes: the first number is how long a dash is, the second the room after it, and so on round the box. They count in thicknesses: `[4, 2]` on a border 2 thick is a dash of 8, then 4 of room. `[3]` is a dash and a gap alike.

```gogo
Panel drop 200x80, border_color=accent, border_thickness=2,
    border_dash=[4, 2]
```

It needs `border_thickness=` and `border_color=`: with no border there is nothing to cut.

<!-- property border_thickness, step border_thickness -->
How thick a box's border is. It needs `border_color=` too: one alone draws nothing.

```gogo
Panel outlined background=panel, border_color=border, border_thickness=1.5,
    padding=10 {
    Label outlinedText text="outlined", font_size=14
}
```

The border lies inside the box. What is in the box starts after the border and its `padding=`. A number such as 1.5 is fine.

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
Gives a `Surface` the mouse for itself: the cursor is gone, and a move does not end at the edge of the screen. A game turns its camera that way.

```gogo
Surface world draw=gpu, depth=true, width=fill, height=fill,
    interactive=true, on:pointer=turn, on:hover=turn, on:wheel=zoom,
    capture_mouse=true
```

- Write true or false in the file, in a `when` or from code: true as play starts, false at a pause.
- It counts while the Surface's page is on top and the window has the keyboard. A page that opens over it has the cursor back by itself.
- The Surface then hears all that the mouse does: moves with `on:hover=`, moves with a button down and every button with `on:pointer=`, the wheel with `on:wheel=`.
- `dx` and `dy` of a move are the mouse's own steps, not sped up by the system. Multiply them by a number of your own.
- Nobody can press a button without a cursor: give them a key that ends it, such as Esc.
- One Surface of a page has it at a time, the first in the file that asks.

<!-- property caret_line_color, step caret_line_color -->
The color behind the line the caret is on, in a `Document` with `editable=true`. Take a faint one: the words lie over it.

```gogo
Document code width=fill, height=fill, editable=true, line_numbers=true,
    caret_line_color=#FFFFFF0D
```

With words selected, it is the line where the selection ends.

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
How many columns a box in a `Grid` takes, from its own to the right.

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

Boxes in a Grid never lie over each other. For one over the whole Grid, put both into a `Layers`.

<!-- property color, step color, property color.a -->
The color of what is one color: a `Rectangle`, a `Circle`, the line of an `Arc`, the filled part of a `Slider`.

```gogo
Row spacing=10 {
    Rectangle swatch color=teal, size=60x28
    Circle    dot    color=accent, width=28, height=28
}
```

Other boxes have other words: `font_color=` for text, `background=` for what is behind a box, `stops=` for a Gradient. `opacity=` makes a whole box faint.

<!-- property cols, step cols -->
How wide the columns of a `Grid` are, from left to right.

```gogo
Grid cols=[hug, fill, 60] {
    row height=30 {
        Label nameLabel text="Size", font_size=14
        Rectangle bar color=accent
        Label valLabel text="80", font_size=14
    }
}
```

- A number is that wide.
- `hug` is as wide as the widest cell in it.
- `fill` takes the room that is left. `fill(2)` takes twice as much of it as `fill`.

Each `row` says how high it is. In a `Tiles`, `cols=` is how many columns there are.

<!-- property commit_on_enter, step commit_on_enter -->
In an `Input` with `multiline=true`: Enter is done with the text (`on:change=` hears it), and Shift+Enter starts a line, as in a chat. Without it, Enter starts a line and Ctrl+Enter is done.

```gogo
Input message width=240, multiline=true, commit_on_enter=true
```

<!-- property corner_radius, step corner_radius, property corner_radius_top_left, property corner_radius_top_right, property corner_radius_bottom_right, property corner_radius_bottom_left -->
How round the corners of a box are.

```gogo
Panel card background=panel, corner_radius=10, padding=12 {
    Label cardText text="rounded card", font_size=15
}
```

Each corner has a word of its own: `corner_radius_top_left`, `corner_radius_top_right`, `corner_radius_bottom_right`, `corner_radius_bottom_left`. The later one on the line counts. A sheet at the bottom of the screen is round at the top only:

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
In an `anim`: a step that waits. `then delay=0.5` waits half a second more.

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

To start a step a little later or sooner, write `offset=` on that step.

<!-- property depth, step depth -->
For a 3D world in a `Surface draw=gpu`: what your code draws nearer hides what is farther, in whatever order it draws.

```gogo
Layers width=fill, height=fill {
    Surface world draw=gpu, depth=true, width=fill, height=fill
    Label score text="0", halign=right, valign=top
}
```

- gogo's own boxes know no depth. The Label above is over the world, however near that is.
- One Surface with `depth=true`, on any page, gives every frame of the program a depth buffer. A program with none pays nothing. So write it on the Surface's line, not in a `when`.
- Your code starts with a depth of 1.0, the far end. Two such Surfaces don't see each other's depth.
- In such a program, every pipeline you draw with in a `draw=gpu` Surface names the depth buffer's format, with `depth=true` or without. Your code is given the format.

<!-- property disabled, step disabled -->
`disabled=true`: the box can't be used, and looks faint. On a box with controls in it, none of them can be used.

```gogo
style ToolButton {
    when disabled opacity=0.3
}
Button saveButton .ToolButton text="Save", disabled=true
```

How faint, the theme's `disabled_opacity` says: 0.3 when it is not written. A `when disabled opacity=` on the box takes its place.

Code turns it on with `rt.set_state(node, DISABLED, true)`. For a control that takes no press but looks as ever, write `interactive=false`.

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
How your code fills a `Surface`. Each Surface needs it.

- **`draw=picture`**: your code gives one picture. It is drawn as an Image is, with `fit=`, `window=` and `sampling=`.
- **`draw=commands`**: your code gives gogo's own draw commands. gogo keeps them from frame to frame.
- **`draw=gpu`**: your code draws with the graphics card itself.

```gogo
Surface preview 240x80, draw=picture, fit=distort
Surface chart draw=commands, width=200, height=120
```

A `when` can't change it.

<!-- property duration, step duration -->
How many seconds a step of an `anim` takes. In a `transition`, how long the change takes.

```gogo
anim disappear duration_each=0.25, easing=cubic_in {
    card.translate.x to=-60
    and card.opacity to=0, duration=0.4
}
Panel card background=panel, padding=10, on:hide=play(disappear) {
    Label cardText text="fades out", font_size=15
}
```

On the `anim` line or a `group` write `duration_each=`, for each step in it. A step with `key` lines has none: its last key's `t=` ends it.

<!-- property duration_each, step duration_each -->
How many seconds each step of an `anim` or a `group` takes. A step's own `duration=` counts more.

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

It is not the time of the whole: with 0.2, three steps one after the other take 0.6 seconds.

<!-- property easing, step easing, step exponent, step power, step amplitude, step bounces, step bounciness, step oscillations, step springiness -->
How a movement speeds up and slows down. Write it on a step, on a `key`, on a `group` or an `anim` for all steps in it, or on a `transition`.

```gogo
anim drop {
    badge.translate.y from=-30, to=0, duration=0.3, easing=back_out
}
Circle badge width=24, height=24, color=danger, on:show=play(drop)
```

| Name | How it moves |
|---|---|
| `linear` | always as fast |
| `sine` | very softly |
| `quad`, `cubic`, `quart`, `quint` | softly to sharply, in this order |
| `circle` | turns late and hard |
| `expo` | the sharpest; `exponent=` says how sharp |
| `power` | as `quad` to `quint`, with any number: `power=2.5` |
| `back` | goes past its end and comes back; `amplitude=` says how far |
| `bounce` | bounces at its end; `bounces=` says how often, `bounciness=` how they get smaller |
| `elastic` | swings around its end, as a spring; `oscillations=` says how often, `springiness=` how that fades |

`_out` after the name slows down at the end: good for what comes in. `_in` starts slowly: good for what leaves. `_in_out` does both. Without one it is `_out`.

Write the numbers beside it: `easing=bounce, bounces=2, bounciness=3`.

<!-- property editable, step editable -->
With `editable=true` a `Document`'s text can be typed in, with the keys of a code editor: many carets, undo, lines moved with Alt and the arrows. Without it, the text can be read, selected and copied.

```gogo
Document code width=fill, height=fill, editable=true, line_numbers=true,
    on:edit=TextTyped, on:change=TextLeft
```

`on:edit=` hears each change, `on:change=` that the keyboard left a text that changed. The code reads the text with `source_of`. For a name or a message, take an `Input`.

<!-- property extends, step extends -->
What a `style` starts from: all of that style, with its `when` and `transition`. What the new one says itself counts more.

```gogo
style Base min_height=36, corner_radius=6
style Warn extends=Base, background=danger {
    when held background=danger/0.7
}
Button deleteButton .Warn text="Delete"
```

The other style can be in a file that this one `uses`, and can start from another one itself.

<!-- property fill, step fill -->
How the colors of a Gradient run: `linear` along a line, `radial` from the middle out, `conic` around the middle. Without it: `linear`.

```gogo
Row spacing=8 {
    Gradient lin fill=linear, stops=[teal, purple], width=70, height=40
    Gradient rad fill=radial, stops=[accent, accent/0], width=70, height=40
    Gradient con fill=conic,  stops=[red, yellow, green, blue, red],
        width=70, height=40
}
```

Which way a linear one runs, `angle=` says, or `from=` and `to=`.

The `fill` in `width=fill` is another word: it takes the room that is left.

<!-- property fit, step fit -->
How an `Image` puts its picture into a box of another shape.

```gogo
Row spacing=8 {
    Image a source="res://icon.svg", width=96, height=48
    Image b source="res://icon.svg", width=96, height=48, fit=cover
    Image c source="res://icon.svg", width=96, height=48, fit=distort
}
```

- **`contain`**, the default: all of the picture shows, in the middle, with room at two sides.
- **`cover`**: the box is full, and what is over the edge is cut.
- **`distort`**: the picture is pulled to the box's shape.

The box is the Image's own, not the Panel around it. When both have the same shape the three look alike. To give the box the picture's shape, write `aspect=natural`.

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
The color of a box's words. Without it, they take that of the box around them, else the theme's, else white.

```gogo
Column spacing=6 {
    Label title text="Brush size", font_size=18, font_color=text
    Label hint  text="drag to adjust", font_size=13, font_color=text_muted
}
```

<!-- property font_size, step font_size -->
How big the letters are. All words in the box follow it: a Label in a `Button font_size=18` is 18 too.

```gogo
theme { font_size = 14 }
Column spacing=6 {
    Label title text="Brush size", font_size=18
    Label body  text="themed default size"
}
```

For a whole page write it in the `theme`. Without any it is 15.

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
Where something starts.

**In an `anim`**: the value at the start of the step. The first step that moves something shows it from the start of the anim, so nothing blinks while it waits. Without `from=` a step starts at the value of that moment.

```gogo
anim slideIn { card.translate.x from=-40, to=0, duration=0.25 }
Panel card background=panel, padding=10, on:show=play(slideIn) {
    Label cardText text="slides in", font_size=15
}
```

**On a `Gradient`**: the point where its colors start, from `0x0`, the top left corner, to `1x1`, the bottom right. `to=` is where they end.

```gogo
Gradient beam fill=linear, from=0x0.5, to=1x0.5,
    stops=[accent@0, accent/0@1], width=120, height=40
```

**On an `Arc`**: the degrees where it starts, clockwise from the top. `sweep=` says how far it goes. In `automatic=arc(…)` it is the same.

<!-- property full_row, step full_row -->
`full_row=true`: the tile is as wide as the whole row of its `Tiles`, however many columns there are. For a title or a banner among tiles.

```gogo
Tiles cols=2 {
    Label text="section", full_row=true, font_size=20
    Panel a background=teal, height=50
    Panel b background=purple, height=50
    Panel banner full_row=true, background=orange, height=32
}
```

It takes the place of `span=`.

<!-- property halign, step halign -->
Where a box is from left to right: `left`, `center` or `right`. How wide it is, `width=` says.

```gogo
Column spacing=8, width=220 {
    Button leftButton   text="left",   halign=left
    Button centerButton text="center", halign=center
    Button rightButton  text="right",  halign=right
}
```

A box with `width=fill` has no room to move in, unless it has a `max_width=`: then `halign=` says where it is in the room that is left.

For the words in a Label's box take `horizontal_alignment=`.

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
How high a box is.

```gogo
Column spacing=8, width=120, height=200 {
    Rectangle top    color=teal,   height=40
    Rectangle spring color=purple, height=fill
    Label     tag text="hugged", font_size=14, height=hug
}
```

- **A number**: exactly that high. What is in it and higher is cut.
- **`hug`**: as high as what is in it.
- **`fill`**: takes the room that is left. `fill(2)` takes twice as much of it as `fill`.
- **Without it** the box takes what the box around it gives.

For "at least" and "at most" take `min_height=` and `max_height=`. A `Scroll` with `height=hug` shows all and scrolls only past its `max_height=`.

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
`interactive=true`: the box takes the mouse and the finger, so nothing under it does. `false`: they go through it.

```gogo
Panel card interactive=true, background=#1F1F1FFF {
    Label text="taps stop here"
}
Rectangle shield interactive=true, color=#00000000   // not seen, and takes every press
Button ghost text="soon", interactive=false          // looks as ever, takes none
```

A control takes them without the word, any other box lets them through. A control with `interactive=false` looks as ever, where `disabled=true` makes it faint. A `when` can write it.

<!-- property jump, step jump -->
On a `key` of an `anim`: `jump=true` goes to its value at once.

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
`keyboard_target=off`: Tab and the arrow keys pass the control by, and it never shows a focus ring. It still takes a press.

```gogo
Button dotsButton 50x90, keyboard_target=off, text="…"
```

Code can write it too, and `clear_prop` gives back what the file says. A control that has the keyboard at that moment keeps its place for the next Tab, and hears no key until then.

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
When an `Image`'s picture is made ready. `eager`, the default: before the first frame that shows it. `lazy`: the page shows first, and each picture comes once it is ready, those written first before the others.

```gogo
Tiles cols=2 {
    Image a source="res://icon.svg", loading=lazy
    Image b source="res://icon.svg", loading=lazy
}
```

Take `lazy` on a page of many pictures.

<!-- property margin, step margin, property margin_left, property margin_top, property margin_right, property margin_bottom -->
The room around a box in a `Layers` or a `View`, measured from the edges of what it is in. `margin=12` is for all four sides. `margin_left=`, `margin_top=`, `margin_right=` and `margin_bottom=` are for one.

```gogo
Layers screen width=240, height=160 {
    Rectangle bg color=charcoal, width=fill, height=fill
    Panel toast background=panel, padding=8, halign=center, valign=top,
        margin_top=16 {
        Label toastText text="Saved", font_size=14
    }
}
```

- A number below 0 lets the box hang over the edge.
- In the middle, a margin on one side moves the box by half: `halign=center, margin_left=20` is 10 right of the middle.
- `margin=safe` keeps the box clear of a phone's camera and rounded corners.
- In a `Column`, a `Row`, a `Grid`, a `Tiles` or a List, boxes have no margins: take `spacing=`, `gap` or `padding=`. The one box in a `Scroll` can have them.

<!-- property max, step max -->
The largest number of a `Slider`, or of a widget's value.

```gogo
Slider opacitySlider min=0, max=1, value=0.5, step=0.01, width=220
```

<!-- property max_height, step max_height -->
How high a box is at most. With `height=hug` it is as high as what is in it, up to there. With `height=fill` it takes the room there is, up to there.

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

- **What is higher is cut**, but a `Scroll`, a `List` and a `Document` scroll then. That makes a menu that grows with its rows and scrolls only when it must.
- **`max_height=fill`** is as much as `fill` would take.
- **A `min_height=`** that is more counts more.
- **In a `Column`** a box can't have `height=fill` with a limit, nor `max_height=fill`: write the limit on the Column.

A List takes it with `height=hug` alone: without that it has the room it is given.

<!-- property max_length, step max_length -->
How many letters fit in an `Input`. At the last one, typing, a paste and a phone's keyboard add no more. A line break counts as a letter.

```gogo
Input name width=200, placeholder_text="Your name", max_length=20
```

The code may change it while the page shows. A text that is longer already stays as it is.

<!-- property max_width, step max_width -->
How wide a box is at most.

**With `width=hug`** it is as wide as what is in it, up to there. A Label with `wrap=true` then goes on in the next line only when it must.

```gogo
Layers {
    Panel toast width=hug, max_width=fill, halign=center,
            margin_left=12, margin_right=12, padding=12 {
        Label tipText text="Saved!", wrap=true
    }
}
```

**With `width=fill`** it takes the room there is, up to there: a phone is filled from edge to edge, and on a tablet the box stays in the middle. `halign=` says where instead.

```gogo
Layers {
    Tiles catalog width=fill, max_width=380, halign=center, cols=2 {
        // all of a phone, 380 in the middle of a tablet
    }
}
```

- **What is wider is cut**, but a `Scroll` or a `List` that goes sideways scrolls then.
- **`max_width=fill`** is as much as `fill` would take.
- **A `min_width=`** that is more counts more.
- **In a `Row`** a box can't have `width=fill` with a limit, nor `max_width=fill`: write the limit on the Row, or put the box into a `Layers`.
- With a number as `width=` it says nothing, and does not build.

<!-- property min, step min -->
The smallest number of a `Slider`, or of a widget's value. How small a box can be, `min_width=` and `min_height=` say.

```gogo
Slider brushSlider min=1, max=300, value=80, width=220
```

<!-- property min_height, step min_height -->
How high a box is at least. It can still grow, with what is in it or with the room there is.

```gogo
style ToolButton min_height=36
Row spacing=10 {
    Button paintButton .ToolButton text="Paint"
    Button undoButton  .ToolButton text="Undo"
}
```

A finger needs about 44 to hit a button. `min_height=` counts more than a `height=` that comes from a `when` or a style, and more than `max_height=`. On one line with a number as `height=` it does not build.

<!-- property min_size, step min_size -->
How wide and how high a box is at least: `min_size=44x36`. One number is both sides, `44x` and `x36` are one of them. The box can still grow.

```gogo
Row spacing=8 {
    Button aButton text="A", min_size=44x44
    Button bButton text="B", min_size=44x44
}
```

`Button b 44x36`, with no word, is exactly that size. See `min_width=` for what counts more.

<!-- property min_width, step min_width -->
How wide a box is at least. It can still grow, with what is in it or with the room there is.

```gogo
Column spacing=8 {
    Button okButton     text="OK",     min_width=120
    Button cancelButton text="Cancel", min_width=120
}
```

`min_width=` counts more than a `width=` that comes from a `when` or a style, and more than `max_width=`. On one line with a number as `width=` it does not build. `width=hug, min_width=100, max_width=300` is as wide as what is in it, from 100 to 300.

<!-- property mouse_buttons, step mouse_buttons -->
`mouse_buttons=any`: the box's `on:pointer=` or `on:pointer_multi=` hears every button of the mouse. A painting pans with the middle one.

```gogo
Layers painting width=fill, height=fill, interactive=true,
    on:pointer_multi=paint, on:wheel=zoom, mouse_buttons=any
```

- `buttons` of each move says which are down. A second button that goes down or up during a press comes as a move.
- `primary`, or no word: the first button alone. A press of another one is heard by nobody.
- A Surface with `capture_mouse=true` hears every button anyway.

<!-- property multiline, step multiline -->
With `multiline=true` an `Input` takes many lines: a message, a note. It is as high as its text, or as `height=` says, and scrolls when there is more.

```gogo
Input message width=240, multiline=true, max_height=120,
    placeholder_text="Write a message", commit_on_enter=true
```

Enter starts a line, Ctrl+Enter raises `change`. With `commit_on_enter=true` it is Shift+Enter and Enter.

<!-- property offset, step offset -->
In an `anim`: starts a step later (`offset=0.1`) or sooner (`offset=-0.05`) than its `and`, `then` or `after=` says, in seconds.

```gogo
anim landing {
    card.translate.y from=30, to=0, duration=0.3, easing=back_out
    then card.scale to=1.03, duration=0.08, autoreverse=true, offset=-0.05
}
Panel card background=panel, padding=10, on:show=play(landing) {
    Label cardText text="lands, pops early", font_size=14
}
```

A step never starts before its anim does. To wait between two steps, write `then delay=0.5`.

<!-- property on, step on -->
What happens at an event: `on:activate=SaveBrush` has your code hear a press, by the name `Handler::SaveBrush`.

```gogo
anim appear {
    panel.opacity from=0, to=1, duration=0.3, easing=cubic_out
}
Panel panel background=panel, padding=10, on:show=play(appear) {
    Button okButton text="OK", on:activate=OnConfirm
    Slider brushSize min=1, max=300, value=80, width=fill
    // no `on:` needed: Handler::BrushSize
}
```

**Without code**, in place of a name:

- `play(appear)` plays an anim. It is all that `on:show=`, `on:hide=` and `on:uncover=` take.
- `go(expanded)` changes the page to an arrangement, `toggle(expanded)` there and back.
- `emit(saved)`, in a widget, raises one of its signals.

**A name is enough** for what is on a page: `Button okButton` gives `Handler::OkButton`, `Toggle mute` gives `Handler::Mute(bool)`. Write `on:` for another name, or for one of the four above.

**In a widget** nothing is heard without an `on:` line. Where the widget is used, `on:value_changed=VolumeChanged` hears its signal.

Each event has its own page: `activate`, `change`, `edit`, `press`, `show`, `pointer` and the others.

<!-- property opacity, step opacity -->
How solid a box is, with all in it: 1 as it is, 0 not to be seen.

```gogo
Row spacing=10 {
    Rectangle solid color=accent, size=60x28
    Rectangle faded color=accent, size=60x28, opacity=0.35
}
```

An `anim`, a `when` and a `transition` can change it. For one color alone, write it after the color: `black/0.5`.

<!-- property open_pages_inside, step open_pages_inside -->
With `open_pages_inside=true` a page that is opened from the page in a `ChildPage` opens in that box too. What is beside the box stays: the tabs over it, a side pane.

```gogo
ChildPage content width=fill, height=fill, open_pages_inside=true
```

Without it, the new page covers the whole window.

<!-- property orientation, step orientation -->
Which way a `Flow` goes. `horizontal`, the default: side by side, then on in the next row. `vertical`: down, then on in the next column.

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
`overlay=true`: the box asks for no room, so what it lies on does not grow for it. For a badge at a corner, a mark under a finger.

```gogo
Panel chip width=120, height=48, background=#1F1F1FFF {
    Layers {
        Label text="inbox", halign=center, valign=center
        Circle badge overlay=true, 16x16, color=#E51400FF,
            halign=right, valign=top, margin_right=-6, margin_top=-6
    }
}
```

- It is placed as ever, with `halign=`, `valign=` and margins, and may hang over the edge. It is not cut there, except by a `Scroll`.
- It is drawn, pressed and reached by Tab as any other box.
- It works in a `Layers`, a `View` or a `slot`. In a `Column`, a `Row` or a `Grid`, put the box and the overlay into a `Layers`.
- To hide it, take `visibility=gone`.

<!-- property padding, step padding, property padding_left, property padding_top, property padding_right, property padding_bottom -->
The room between the edge of a box and what is in it. `padding=12` is for all four sides. `padding_left=`, `padding_top=`, `padding_right=` and `padding_bottom=` are for one.

```gogo
Panel plate background=panel, corner_radius=6, padding=12 {
    Label plateText text="padded content", font_size=15
}
Label chip text="padded text", font_size=15, padding=8
```

- It comes after the border: with a border of 2 and a padding of 10, what is in the box starts at 12.
- A Label and an Input have it around their words, a Column, a Row and a Grid around their boxes, a Layers and a View around each box in them.
- `padding=safe` keeps clear of a phone's camera and rounded corners. In a `Scroll`, write it on what is in it, so that this goes under the camera as it scrolls.
- For the room between boxes take `spacing=` or `gap`, for the room around one `margin=`.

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
The words in an `Input` while it is empty. What is typed is `text=`.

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
**On a `Gradient`**: what comes after its last color. `repeat` starts again, `mirror` goes back the way it came, `none` stays with the last color. With `mirror`, the places of the colors go up to 0.5.

```gogo
Gradient stripes fill=linear, angle=90, repeat=mirror,
    stops=[charcoal@0, silver@0.5], width=120, height=40
```

**On an `anim`**: `repeat=forever` plays it again and again.

```gogo
anim breathe repeat=forever {
    dot.opacity to=0.3, duration=0.8, autoreverse=true
}
Circle dot width=28, height=28, color=accent, on:show=play(breathe)
```

<!-- property reveal, step reveal, property reveal_x, property reveal_y -->
How much of a box shows, from 0 to 1, for one that slides open. `reveal_y=0` takes no height, `1` all of it, and `reveal_x=` is for its width. What is beside the box moves with it.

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

- With a `transition` it slides. `opacity=` beside it fades it too.
- The box keeps its size: only a part of it shows. What does not show takes no press.
- In a `Layers` it opens from the side that `halign=` or `valign=` names: with `valign=bottom` a sheet comes in from the bottom.
- `visibility=gone` hides a box at once.

<!-- property rotate, step rotate -->
How far a box is turned, in degrees, clockwise, around its middle. The boxes beside it stay.

```gogo
anim spin repeat=forever {
    dial.rotate from=0, to=360, duration=1, easing=linear
}
Circle dial width=40, height=40, color=accent, on:show=play(spin)
```

`pivot=` names another point to turn around.

<!-- property row_height, step row_height -->
How high each `row` of a `Grid` is: a number, `hug` for as high as its cells, `fill` for an equal part of the room.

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

A `row height=` counts more, for that row. With `areas=` each row says its own height.

<!-- property row_span, step row_span -->
How many rows a box in a `Grid` takes, from its own down. In the rows below, write `skip` for the cells it covers.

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
How large a box is drawn, from its middle: 1 is its own size. `scale.x` and `scale.y` are for one way. The boxes beside it stay where they are.

```gogo
style Pressy {
    transition any -> held duration=0.05
    transition held -> any duration=0.2
    when held scale=0.97
}
Button okButton .Pressy text="OK"
```

`zoom=` makes a box larger and makes room for it. `pivot=` names another point to grow from.

<!-- property scroll_past_end, step scroll_past_end -->
With `scroll_past_end=true` a `Document` scrolls on until its last line is at the top of the view, as a code editor's text does: the last lines can stand where they are easy to read.

```gogo
Document code width=fill, height=fill, scroll_past_end=true
```

<!-- property scrollbar_side, step scrollbar_side -->
The side of a box where its scroll bar is: `top` or `bottom` for the one that goes sideways, `left` or `right` for the one that goes down. Without it: at the bottom and at the right, and at the top of a `Tabs`.

```gogo
Scroll strip width=200, height=60, allow=horizontal, scrollbar_side=top {
    Row spacing=8 {
        Label text="a strip that is wider than its box"
    }
}
```

`bars=` says when the bar shows.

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
How many rows of a `List` can be picked.

```gogo
List picker select=many {
    empty { Label text="no tags" }
    repeat tags by $item {
        ListItem { Label text=$item }
    }
}
```

- **`one`**, the default: a press picks the row and lets go of the other. A press on the picked row leaves it picked.
- **`many`**: a press picks the row or lets go of it.
- **`off`**: none. A press is still heard, as in a menu.

`Runtime::selected_keys` and `Runtime::set_selected` read and write the pick from code. `on:change=` comes when the pick is another, then `on:activate=` at every press.

<!-- property selected, step selected -->
What is on, or picked, as the page starts: a `Check`, a `Toggle`, a Button with `toggle=true`, a row of a List, a tab, an item of a Menu.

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
The side of its box where a `Popup` opens: `top`, `bottom`, `left` or `right`. Each Popup needs it.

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

- It touches that side from outside: with `side=top` it stands on the box.
- One that would reach over the page's edge is moved back in, and may then cover a part of its box. It does not change sides.
- A `when` can write it: `when screen.landscape hint.side = left`.

<!-- property size, step size -->
How wide and how high a box is, both at once: `size=220x110`. Without the word it is the same: `Button b 44x36`. `220x` and `x110` are one of the two.

```gogo
Column spacing=8 {
    Rectangle chip color=teal, size=120x28
    Rectangle tall color=purple, size=60x44
}
```

The box is exactly that size. For one that can grow, take `min_size=`.

<!-- property source, step source -->
The file of an `Image`'s picture.

```gogo
Image logo source="res://icon.svg", width=48, height=48
```

- **`res://path`** is a file of the program. The build looks whether it is there, and puts it into the program.
- **`animals[12]`** or **`toolbar.play`** is one picture of an `atlas`.
- **`""`** is no picture.
- An **`.svg`** is sharp at every size. Its own size is the one in the file. One with a filter, words or a picture in it does not build. It needs TurboDot's `import` feature under `[build-dependencies]`.
- For a picture that your code makes, take a `Surface draw=picture`.

<!-- property spacing, step spacing -->
The room between each two boxes of a `Column`, a `Row`, a `Flow`, a `Grid` or a `Tiles`.

```gogo
Column spacing=8 {
    Label first  text="one",   font_size=15
    Label second text="two",   font_size=15
    Label third  text="three", font_size=15
}
```

For more room at one place take `gap`, for the room at the edges `padding=`.

<!-- property span, step span -->
How many columns of a `Tiles` a tile takes. Without it: 1.

```gogo
Tiles cols=3 {
    Panel a background=teal, height=40
    Panel b background=purple, height=40
    Panel wide span=2, background=orange, height=40
    Panel c background=yellow, height=40
}
```

A tile that does not fit into the row goes on in the next one, and the room it left stays empty. For a whole row take `full_row=true`.

<!-- property speed, step speed -->
On an `anim`: how fast all of it plays. 2 is twice as fast, 0.5 half as fast. To change one step, change its `duration=`.

```gogo
anim zip speed=2 {
    chip.translate.x from=-40, to=0, duration=0.4
}
Rectangle chip color=teal, size=80x28, on:show=play(zip)
```

<!-- property stagger_by, step stagger_by -->
On an `each` of an `anim`: how many seconds later each box starts than the one before it.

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

Give the steps a `from=`: the boxes that wait then show it, and not how they look at rest.

<!-- property step, step step -->
The numbers a `Slider` stops at, counted from `min=`. With `min=0, max=100, step=5` those are 0, 5, 10 and so on. An arrow key goes one step. Without it: 1. With `step=0` it takes every number.

```gogo
Slider volume value=30, min=0, max=100, step=5
```

In `round($value, step)` it is another thing: what a number is rounded to as it shows.

<!-- property stops, step stops -->
The colors of a `Gradient`, one after the other, at least two.

```gogo
Gradient fade fill=linear, angle=90,
    stops=[white@0, blue/0.5@0.24, accent@1], height=40, width=100
```

- **`@0.24`** after a color says where it is, from 0 to 1. Write it for all of them, or for none: then they are as far from each other. Two at one place make a hard edge.
- **`/0.5`** says how solid it is. It comes before the `@`. To let a color fade out, end with `white/0`.
- **To change one** in a `when` or an `anim`: `stop_1_color` and `stop_1_offset` are those of the first one, `stop_2_color` of the second.

<!-- property sweep, step sweep -->
How far round something goes, in degrees, clockwise.

```gogo
Arc gauge 48x48, from=-90, sweep=180, thickness=3, color=red
```

- On an `Arc`: how much of the ring is drawn, from `from=` on. 360 is all of it.
- In `automatic=arc(from=-135, sweep=270)` of a knob: how far it turns from its smallest value to its largest.

<!-- property t, step t -->
On a `key` of an `anim`: the moment of its value, in seconds from the start of the step, not from the key before.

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

The last key ends the step, so the step has no `duration=`. Two keys with the same `t=` jump.

<!-- property tap_pulse, step tap_pulse -->
With `tap_pulse=true` a Button swings a little each time it is tapped, so the person sees that the tap was heard. It plays by itself and moves nothing else on the page.

```gogo
style ToolButton min_height=36, tap_pulse=true

Button save .ToolButton text="Save"
```

<!-- property text, step text -->
The words that a box shows.

```gogo
Column spacing=6 {
    Label greeting text="Hello, Gogo", font_size=16
    Button okButton text="OK", min_width=100
}
```

- `/newStroke` after the words is their name in the files of other languages: `text="new stroke"/newStroke`.
- `\n` starts a line, `\t` is a tab, `\"` and `\\` are the signs themselves.
- `text=rich"…"` reads Markdown's marks: see `Label`.
- Where they are in the box, `horizontal_alignment=` and `vertical_alignment=` say.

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
How thick a line is: that of an `Arc`, a `Divider` or a `Splitter`. An Arc's goes inward from the edge of its box.

```gogo
Arc gauge 48x48, from=-90, sweep=180, thickness=3, color=red
```

<!-- property to, step to -->
Where something ends.

**In an `anim`**: the value at the end of the step. Without `from=` the step starts at the value of that moment, so an anim that breaks into another one does not jump.

```gogo
anim fadeOut { veil.opacity to=0, duration=0.4 }
Rectangle veil color=charcoal, size=120x40, on:show=play(fadeOut)
```

**On a `Gradient`**: the point where its colors end, from `0x0`, the top left corner, to `1x1`, the bottom right. `from=` is where they start.

<!-- property toggle, step toggle -->
`toggle=true`: a press turns the Button on, the next one off. `when selected` is how it looks while on, and `on:change=` hears each turn.

```gogo
Button paintButton text="Paint", toggle=true, min_height=36 {
    when selected background=accent
}
```

For one button of several that is on, take Radios in a `choice`.

<!-- property touch_margin, step touch_margin, property touch_margin_left, property touch_margin_top, property touch_margin_right, property touch_margin_bottom -->
How far around a control a press still hits it. Give it to two buttons with room between them, and the mouse is over one or the other all the way.

```gogo
Button newGame text="New Game", height=52, touch_margin=7
```

- `touch_margin=7` is for all sides, `touch_margin_left=` and its three sisters are for one.
- What the control looks like and where it is stay as they are.
- Where two of them meet, the control that is nearer takes the press.
- It never takes a press from another control, only from what the control lies on.
- What a `Scroll`, a `List` or `clip_contents=true` cuts is cut from it too.
- A `when` can write it: `when hovered touch_margin=20` makes a button hard to leave.

<!-- property touch_target, step touch_target -->
`touch_target=off` says that a control is small on purpose, as in the toolbar of a program for the PC. gogo doesn't warn of small controls yet. A finger needs about 44 by 44.

```gogo
Button tinyButton text="×", size=20x20, touch_target=off
```

<!-- property translate, step translate, property translate.x, property translate.y -->
How far from its place a box is drawn: `translate.x` to the right, `translate.y` down. The boxes beside it stay.

```gogo
anim slidein {
    card.translate.x from=-60, to=0, duration=0.3, easing=cubic_out
}
Panel card background=panel, padding=10, on:show=play(slidein) {
    Label cardText text="hi", font_size=15
}
```

An `anim` moves it, a `when` keeps it moved for as long as it holds.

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
On a `key` of an `anim`: the value at that moment. `easing=` says how it gets there.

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

It is a number. For colors take steps, one after the other: `then box.background to=red, duration=0.2`.

<!-- property valign, step valign -->
Where a box is from top to bottom: `top`, `center` or `bottom`. How high it is, `height=` says.

```gogo
Row spacing=8, height=44 {
    Label sizeLabel text="Size", font_size=15, valign=center
    Slider sizeSlider min=1, max=100, value=40, width=fill, valign=center
}
```

**`baseline`**, in a Row or a Toolbar, puts the letters of several boxes on one line, whatever their size. Write it on each of them. A picture stands on that line with its bottom.

```gogo
Row spacing=8 {
    Label title text="Boss fight", font_size=20, valign=baseline
    Label status text="busy", font_size=12, valign=baseline
}
```

A box with `height=fill` has no room to move in, unless it has a `max_height=`. For the words in a Label's box take `vertical_alignment=`.

<!-- property value, step value -->
**On a `Slider`**: the number it starts with. On a `Toggle`, 1 starts it on.

```gogo
Slider sizeSlider min=1, max=100, value=40, width=200
```

**On a `choice`** or a `DropDown`: the name of the Radio that is picked at first. Without it none is.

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
Whether a box shows.

```gogo
Layers strip width=hug, height=hug, halign=left, valign=top {
    Rectangle a color=#4488CCFF, width=120, height=24
    // not seen, and the strip is still 200x48
    Rectangle seat color=#CC8844FF, width=200, height=48, visibility=space_only
}
```

- **`visible`**: it does.
- **`gone`**: it does not, and takes no room. The others close up.
- **`space_only`**: it does not, and its room stays empty. Nothing moves when it comes and goes.

A box that does not show takes no press and no key. As it comes, `on:show=` plays, also at the first time. `Runtime::set_visible` turns it from `visible` to `gone` and back.

<!-- property width, step width -->
How wide a box is.

```gogo
Row spacing=8, height=40 {
    Rectangle fixed color=teal,   width=90
    Rectangle rest  color=purple, width=fill
    Rectangle twice color=orange, width=fill(2)
}
```

- **A number**: exactly that wide. What is in it and wider is cut.
- **`hug`**: as wide as what is in it.
- **`fill`**: takes the room that is left by the others. `fill(2)` takes twice as much of it as `fill`.
- **Without it** the box takes what the box around it gives.

For "at least" and "at most" take `min_width=` and `max_width=`: `width=fill, max_width=380, halign=center` fills a phone and stays in the middle of a tablet.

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
Makes a box and all in it larger, and lays it out again: letters, room, rows. 1 is the size as written, 0.1 the least, 10 the most. In a box that is zoomed too, the two multiply.

```gogo
Column zoom=1.5, padding=8, spacing=4, background=#202830 {
    Label text="Half as large again", font_size=14
    Button text="OK"
}
```

With `on:zoom=<name>` Ctrl and the mouse's wheel zoom it: your code hears the zoom to take, and writes it (`prop::ZOOM`). To make a box larger and leave the others where they are, take `scale=`.
