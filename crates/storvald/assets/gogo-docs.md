<!-- Made of docs/cards and docs/COOKBOOK.md by tests/gogo_docs_copy.rs: change those, then run it with STORVALD_WRITE_DOCS=1. -->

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
    when held background=alpha(white, 0.13)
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
- **What it holds is in its middle**, as its `text=` is: a picture with a size, a Label, a Row of both. `halign=left` puts it at the left, as in a row of a list that is a button. What fills (`width=fill`, a `Rectangle` or a picture with no size) takes the whole button.
- **The mouse shows a hand** over it, and the arrow while it is disabled.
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
- **`clip_contents=true`** cuts what the box's pages draw at the box's
  sides. Write it where a `page_transition` turns the pages in 3D beside
  a bar: a box that turns is drawn past the sides of its page.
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

<!-- line CodeLines -->
Where the lines of a block of code go. A line in a Document's `template CodeBlock`.

```gogo
Document talk width=fill, height=fill, text=rich"""
        Run the tests:

        ```sh
        cargo test
        ```
    """ {
    template CodeBlock for_type=sh {
        Row spacing=6 {
            CodeLines
            Button copy valign=top, text="Copy", on:activate=CopyCode
        }
    }
}
```

- Its width is the room that the boxes beside it leave, and a longer line folds there. Its height is that of its lines.
- `padding=` is the room around them: `padding=3` has the first line in the middle of a button beside it that is 6 taller than a line.
- The Document draws the lines: the text theme says their font and their plate, and the person selects them as any words.
- A box over it or under it, in a `Column`, makes its block taller: what the code draws, a note.
- A template with no `CodeLines` shows its boxes in place of the code, such as a chart of its numbers.
- It holds nothing. A template has one at most, and the line builds in a `template CodeBlock` alone (G9023).
- Code hides the lines of one block by the line's name: `CodeLines lines`, then `NAMES.talk_sh_code.at(code.row).lines`.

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
- As a pane closes, or is dragged away, ONE other pane takes its room: the
  one that gave up that room, else the neighbor, the left or upper one
  first. All others keep their sizes. A pane whose line has a size keeps
  it, and its neighbor takes the room in its place.
- The bars are there by themselves. `template Splitter color=…` and
  `template TabBar height=…` say how the bars and the strips of tabs look.
- `template TabBar height=34 { Button newFile text="+", on:activate=NewFile }`
  puts a button after the last tab of each strip, and at its right end when
  the tabs do not fit. `gap fill` before the button puts it at the right end
  at all times. `when selected` in that block is for the strip of the
  group in use.
- A pane dropped on a strip goes between two tabs, in the middle of a
  place behind a tab there, near its side into half of it, at the Dock's
  edge beside everything. Escape puts it back.
- `can_drag_pane_to_new_window=true` on the Dock's line lets a pane leave the window:
  drag its tab out of its strip, and the pane opens in a window of its
  own that follows the pointer (Windows; elsewhere 24 epx out of the
  Dock, and the window opens where the system puts it). The window's close button
  puts its panes back, and its title bar dragged over the Dock lands them
  where the mark shows (Windows).
- `can_drag=false` on a Pane's line keeps that pane in its place, before the
  tabs dropped beside it.
- `template TitleBar height=34, show_under_system_title_bar_macos_linux=false { … }`
  writes the title bar of those windows: its block is what the bar holds.
  A `PaneTabs` line there is where the window's tabs sit, so the window
  has one row on top. A `$title` on its line is the `title=` of the pane
  the window shows. Left out, the Dock draws a plain bar with the window's
  tabs and three buttons.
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
Shows a long text: a help page, a Markdown file, a log, an AI's reply that grows. Only what is in view is laid out, so a file of megabytes shows at once.

```gogo
Document notes width=fill, height=fill, padding=12, text=rich"""
        # Changes

        - **Faster**: a large file opens at once.
        - Words can be [a link](https://example.com).

        ```sh
        cargo run --release
        ```
    """
```

- **It scrolls itself**: never put it in a `Scroll`. With `height=hug` and `max_height=` it is as high as its words up to there, then scrolls. Boxes written in its `{ }` stand above its text and scroll with it.
- **Its text** stands on its line: `text=rich"""…"""` is Markdown, `text="…"` plain text. A text of many pages is easier to edit in a `.md` file.
- **Text from code** takes its place: `set_markdown`, `set_text` for plain text, `append_markdown` for words at the end. `text_reader` and `set_read_text` read a long file on another thread.
- **The person** selects its words with the mouse or a held finger, and copies them. The arrows, Page Up, Page Down, Home and End scroll it. A press on a link of its own text goes to `on:run_activate=`, then a web address opens in the browser. A link on the line that opens a block of code, after its language, makes the whole block that link. A link in a Label that stands in it is the Label's: its `Run` hears the press, `on:activate=`. With `on:task_toggle=` a task (`- [ ] buy milk`) can be ticked, and `TaskToggle::write_into` writes the tick into the text.
- **Code** reads what is selected with `selected_source` or `selected_words`, and hears of it with `on:select=`. `select_places` selects a place and scrolls to it, `highlight_places` marks many. `find_words` gives them every place that shows some words: a find bar.
- **A long line** of plain text or code goes on past the edge, and the text scrolls sideways. `wrap=true` folds it. Markdown always folds.
- **Buttons beside code**: `template CodeBlock for_type=sh { … }` holds the boxes that each block of shell commands shows, and one with no `for_type=` those of every other block. `CodeLines` in it is where the code's lines go. A handler in it gets the block: `Handler::CopyCode(code)` has `code.text` and `code.language`.
- **Your own bullet**: `template Bullet for_type=worked { … }` shows its boxes, such as a green dot, in place of the bullet of each item that starts `- [worked]`. Code writes that name as `Bullet::Worked`. `width=72` on its line makes room for a wide one.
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

<!-- line FindBar -->
A find bar over a `Document`: a field for the words, how many places have them, and buttons to the next one. TurboDot's `FindBar` does the work.

```gogo
Column width=fill, height=fill {
    FindBar find visibility=gone, on:asked=Find
    Document notes width=fill, height=fill, text=rich"""
            # The moon
            The moon is 384,400 km away. By car, that takes five months.
        """
}
```

- **Ctrl+F opens it**, F3 and Enter go to the next place, Shift with them to the one before, Esc closes it. The page hands four calls on: see [How does a person find words in a text?](docs:questions).
- `placeholder=` is what the empty field says.
- `field=` is how wide the field is. `field=fill, room=hug` for a narrow page.
- `background=` is the bar's. Its other colors are the page's `surface`, `border`, `text` and `text_muted`.

It is written in gogo, and needs no `uses`. A widget of your own called `FindBar` is used in its place.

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
Gradient fade fill=linear, angle=90, stops=[white@0, alpha(blue, 0.5)@0.24, accent@1],
    height=40, width=100
```

- **`fill=`** says how they run: `linear` along a line, `radial` from the middle out, `conic` around the middle.
- **`angle=`** turns a linear one: at 0 it runs up, at 90 to the right.
- Give it a size: it has none of its own.

```gogo
Gradient flash fill=radial, stops=[#FFFFFF6B@0, #FFFFFF6B@0.94, alpha(#FFFFFF6B, 0)@1],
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
- **`color=`** is what an SVG's `currentColor` shapes show: one icon file in any color.
- **An SVG that moves** plays while the Image shows with `is_playing=true`. Once, or from code: `anim think for=spark`, then `on:show=play(think)` on the Image.
- **An element of an SVG with an `id`** is a part your page places: `part.core.opacity=0.5` on the Image, `spark.part.rays.rotate` in an anim.
- **A screen reader** says the Image's `accessibility_name=`, or with none the `aria-label` of its SVG.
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
- `font_weight=bold` and `italic=true` are for all of its words. A Label that a `when` turns bold has the room of its bold words from the start, so nothing moves.

```gogo
Label picked text="Files", font_weight=bold
Label tab text="Notes" {
    when selected font_weight=bold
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
- **A row dragged away**: `on:drag_out=` hears it, with the row's key and where the pointer is. With TurboDot a `Dock` can open the row where it is let go.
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

<!-- line OnOffSwitch -->
A switch with its two words in it, for a page of settings: the page's `accent` color stands under "On" only, so a glance tells which are on.

```gogo
Row spacing=12 {
    Label text="Music", valign=center
    OnOffSwitch music value=1, on:changed=MusicChanged
}
// in code: Handler::MusicChanged(true)
```

- **`value=1`** starts it on.
- **`on:changed=`** comes once it rests on its other side.
- **Code** turns it with `host.ui.set_checked(NAMES.music.root, true)`, and reads it with `is_checked`.
- A tap flips it, a drag settles on the nearer side. Enter and Space flip it too.
- `slot.thumb.background=` and `slot.track.background=` are its colors, `when selected` how it looks on.
- In another language "On" and "Off" are the keys `switchOn` and `switchOff`.

For a plain switch with your own words beside it: `Toggle`. OnOffSwitch is written in gogo, and needs no `uses`. A widget of your own called `OnOffSwitch` is used in its place.

<!-- line PaneTabs -->
Where the tabs of a pane's window sit in that window's title bar. A line in a Dock's `template TitleBar`.

```gogo
View page {
    Dock work can_drag_pane_to_new_window=true, width=fill, height=fill {
        template Tab $title="" {
            Label title text=$title, padding=8
            when selected background=#2C2F38
        }
        template TabBar height=34
        template TitleBar height=34, background=#20232B, show_under_system_title_bar_macos_linux=false {
            PaneTabs
            WindowButton close action=close, text="×", width=46, height=fill
        }
        layout Row {
            Pane files title="Files", width=260 { Label one text="The files" }
            Tabs editors {
                Pane readme title="readme.md" { Label two text="Read me" }
                Pane plan title="plan.md" { Label three text="The plan" }
            }
        }
    }
}
```

- A window with one group of tabs has one row on top: its tabs, then what else the bar holds. The tabs stand on the bar's lower edge, on the pane they pick.
- The free room beside the tabs moves the window, as the bar's own free room does (Windows).
- A window split into several groups keeps each group's tabs over its panes. The room in the bar is empty then, and moves the window.
- Without the line the tabs stay under the bar, and the bar names the pane as its block writes it (`Label text=$title`).
- It fills what the bar's other boxes leave. `width=` and `height=` on its line say otherwise.
- It takes no name and no block: the Dock's `template Tab` and `template TabBar` write the tabs. A bar has one `PaneTabs`, and the line builds in a Dock's `template TitleBar` alone (G7028).
- The plain bar a Dock draws with no `template TitleBar` holds the tabs the same way.
- Where the system draws the window's title bar and the Dock's bar is gone (`show_under_system_title_bar_macos_linux=false`), the tabs are over their panes.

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

<!-- line ProgressBar -->
How much of something is done, as a thin bar. A new `value=` glides there.

```gogo
ProgressBar download value=57, width=200
// in code: host.ui.set_value(NAMES.download.root, 80.0)
```

- `min=` and `max=` are its ends, 0 and 100 unless written. In a row of a List: `value=$item.percent`.
- `height=8` makes it thicker.
- **Its colors** are the page's `accent` on `border`. For one bar, write `slot.done.background=green` or `slot.track.background=black`. For every bar:

```gogo
style ThinBar for=ProgressBar, height=2, slot.done.background=green
theme { ProgressBar .ThinBar }
ProgressBar download value=57, width=200
```

It is written in gogo, and needs no `uses`. A widget of your own called `ProgressBar` is used in its place.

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
  that slides and is cut where the Surface is cut. It turns, fades and
  darkens as any box: gogo then has the code draw into a texture and
  shows that. The page's code says when its drawing changed
  (`ui::<file>::SurfaceChanges`, without which the page does not build):
  gogo repaints the Surface only then.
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

What belongs to a tab is written beside the Tabs, not in it. The code hears which tab is picked: `Handler::SidePicked(SideTab::Files)`. The mouse picks a tab as its button goes down, a finger as it lifts.

- `on:close=` hears Ctrl+W and the mouse's middle button. No tab closes by itself: the code takes it out of its list.
- `on:reorder=` lets the person drag a tab to another place.
- `on:drag_out=` hears a tab dragged out of the strip, with where the pointer is: the code takes it out of its list, for a window of its own.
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

<!-- line TitleBar -->
The row of a page that is its window's title bar: a title, tabs or tools, and the window's buttons, in one row at the window's top.

```gogo
View page {
    Column width=fill, height=fill {
        TitleBar bar width=fill, height=36, background=#20232B, show_under_system_title_bar_macos_linux=true {
            Label title text="Notes", width=fill, padding_left=12, valign=center
            WindowButton minimize action=minimize, text="–", width=46
            WindowButton maximize action=maximize, width=46 {
                Label sign text="□", halign=center, valign=center
                when maximized sign.text="❐"
            }
            WindowButton close action=close, text="×", width=46
        }
        Label body text="The page."
    }
}
```

- It lays what it holds out side by side, as a `Row` does, and takes a Row's words.
- Its free room moves the window: a press where nothing in the bar takes one. A double click there makes the window as large as its screen. A `Label` takes no press, so a title moves the window too.
- A page has one at most.
- `show_under_system_title_bar_macos_linux=` says whether the bar shows on macOS and Linux, where the system draws the window's title bar. Every TitleBar writes it. `true`: the bar is a row under the system's, for tabs or tools. `false`: it takes no room, for a bar that holds a title and buttons alone. Its `WindowButton`s are gone there either way. On Windows the word does nothing.
- gogo knows no window. The program that shows the page moves the window and takes the system's title bar away (TurboDot, on Windows).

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
  The list lies on the Toolbar's own plate (`background=`, border,
  corners, paddings, `spacing=`), from its line, a style, a `when` or
  code. With no `background=` the page shows between the list's tools.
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

A press on a row picks it, opens or closes it, and then raises `activate`. The events carry the row's key, not its number, which changes as a row above it opens. `on:drag_out=` hears a row that the person drags away, as in a `List`. A Tree scrolls by itself: never put it in a `Scroll`.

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

<!-- line WindowButton -->
A button of a `TitleBar` that minimizes, maximizes or closes the window, with no code.

```gogo
View page {
    Column width=fill, height=fill {
        TitleBar bar width=fill, height=36, background=#20232B, show_under_system_title_bar_macos_linux=true {
            Label title text="Notes", width=fill, padding_left=12, valign=center
            WindowButton minimize action=minimize, text="–", width=46
            WindowButton maximize action=maximize, width=46 {
                Label sign text="□", halign=center, valign=center
                when maximized sign.text="❐"
            }
            WindowButton close action=close, text="×", width=46
        }
        Label body text="The page."
    }
}
```

- `action=` says what a press does: `minimize`, `maximize` (a window that is as large as its screen goes back to its size) or `close`. Every WindowButton writes it.
- It is a `Button` in all else: its words, its styles, its `when hovered`. It is no switch (`toggle=`) and does not repeat while held.
- `close` asks first, as the system's own close button does: a page can say no (unsaved work).
- `when maximized` in its block holds while the window is as large as its screen: the place for the button's other sign.
- With `on:activate=` the page's handler runs first, then the action. The handler keeps the window as it is with `event.prevent_default()`. A WindowButton's name alone is no handler.
- It stands in a `TitleBar`, and is gone where the system draws the window's buttons.

<!-- chapter _accessibility -->
# Accessibility

What gogo does today for a person who uses the keyboard or a screen reader,
what it does not do yet, and the two things an author adds.

## What works today

- **Visible focus** — every button shows a focus ring for key-driven
  focus, and ONLY then: a tap moves focus without showing it, so no ring is
  left standing after every touch. `when focused` replaces the ring with
  your own look; `when focus_within` lights the container while a
  descendant holds focus (the settings-row pattern). Text fields indicate
  on any focus — the caret is coming.
- **The keyboard reaches everything a tap reaches** — Tab and Shift-Tab
  walk the page in file order (a control inside a Panel before the
  control written after that Panel; a list's rows where the list is
  written), the arrows move to the nearest control in
  their direction, Enter/Space activate. A focused Slider steps with the
  arrows and Home/End; a focused Toggle takes them as its two sides.
  `keyboard_target=off` takes a control out of that walk (a touch-only
  app bar).
- **Lists have a keyboard cursor** — the arrows walk the rows, Enter
  selects and activates, and a List scrolls just enough to keep the
  focused row in view.
- **A screen reader reads the page and uses it**, on Windows and macOS, in a
  program on TurboDot: each control with its name, its state and its value,
  each row with its place in the list, a Document's headings and links, a
  field's lines and caret. What it presses, your handlers hear as a tap.

## What is not there yet

- **No screen reader on Linux and Android.**
- **A long text is read as far as it shows.** Of a Document and a List a
  reader gets what is in view and a little around it; it reads on after a
  scroll.
- **What comes by itself is not said** unless your code says it: a toast, a
  reply that grows. In a program on TurboDot, `host.platform.announce("Saved")`.
- **No reduce-motion switch** and no speed setting for animations.
- **No lint for small touch targets.** `touch_target=off` is accepted and
  nothing warns. A small control gets a finger's room with
  `touch_margin=`: `Button close 20x20, touch_margin=12` draws 20 wide
  and takes a finger 44 wide.

## What you add

**1. A name where there are no words.** A reader calls a control by the first
of these it finds:

1. its `accessibility_name=`;
2. its `text=`;
3. the words of the Labels in it: a row of a list, a button with a picture
   and a Label;
4. for a Slider, a Toggle, a Check, a DropDown and an Input, the words right
   before it in its Row or Column; for a Toggle and a Check with none there,
   the Label right after it;
5. an Input's `placeholder_text=`.

For a widget with a `behavior`, 4 comes before 3: the words in it say where it
stands. One with two words in it, `On | Off`, is read by the word it stands
on.

So a button with a picture alone needs a name:

```gogo
Row spacing=8 {
    Button undoButton 44x44, text="↶", accessibility_name="Undo"
    Button redoButton 44x44, text="↷", accessibility_name="Redo"
}
```

The name takes a translation key like any displayed string
(`accessibility_name="Undo"/undoKey`). A picture is read only when it has a
name.

To see what a reader gets, print `program.access_outline()`: a button
without a name is a line `Button`.

**2. Keep an indicator when you restyle focus.** Replacing the default
ring is fine — replacing it with nothing strands keyboard users. Make
the `when focused` look clearly distinct from resting (a shade plus motion
reads better than a faint tint):

```gogo
style MenuEntry min_height=44 {
    transition duration=0.1, easing=cubic_out
    when focused background=alpha(accent, 0.3), scale=1.05
    when disabled opacity=0.4
}
Button startButton .MenuEntry text="Start"
```

## Worked example — a game settings menu

Rows highlight while a control inside them has key focus (`focus_within`). A
reader calls the slider "Music volume" and the toggle "Mute effects", by the
Labels before them:

```gogo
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
    Panel muteRow .SettingsRow {
        Row spacing=12 {
            Label text="Mute effects", width=fill
            Toggle muteToggle
        }
    }
}
```

See also: the `focused` and `focus_within` cards (the visible-focus rules
in full), `keyboard_target`, `touch_target` and `touch_margin`.

<!-- chapter _events -->
## States and events

`when <state>` changes how a box looks while something is so, and changes it
back when that ends. `on:<event>=` says what is done at the moment something
happens. A state is named as what is so (`held`, `selected`), an event as what
happens (`activate`, `change`).

**States (`when`)**

| state | meaning | provided by |
|---|---|---|
| `hovered` | the pointer is over the node; a press CAPTURES it (slipping off mid-press keeps the look until release) | universal, dormant |
| `held` | input is down on this node; IS the drag state on Slider and Toggle | press surfaces only: Button family, `ListItem` row, Slider, `state_builtin held` widgets |
| `focused` | VISIBLE focus — the indicator is warranted (key-driven; a text field always indicates) | universal, dormant |
| `focus_within` | the focus is on this node or any descendant | universal, dormant |
| `selected` | "this one is chosen" — persists until the next flip | toggle-mode Button, Radio, Check, Toggle, List row root |
| `disabled` | unavailable; CASCADES down the tree, a child can't re-enable | `disabled=` |

Priority when several hold (higher wins per property): arrangements <
`focus_within` < `focused` < `hovered` < `selected` < `held` < `disabled`.

**Events (`on:`)**

| event | fires | payload |
|---|---|---|
| `activate` | the node's own trigger gesture completed — a Button's tap or Enter/Space, a List row's tap | — (List: the event's node is the row; `Runtime::item_key` gives its key) |
| `double_click` | a second tap or click in a row on the same node, right after its `activate`; on whatever raises `activate`. The first `activate` is not held back. No key raises it | as `activate` |
| `press` / `release` | a finger landed on a press surface, a Slider or the root of a widget with a `behavior` line, and that gesture ended (exactly one `release` per `press`, a cancelled drag included; it is the press's last event, after its `change`, `activate` and `double_click`) | — |
| `change` | the COMMITTED value is now different — once per genuine transition a tap, a drag or a key makes; a write from code reports nothing | the new value |
| `edit` | a live, uncommitted value moved — per drag tick, per keystroke that changes the text | the live value |
| `show` / `hide` | visibility choreography — takes `play(anim)` | — |
| `pointer` | a press on a box the program's code handles itself, every sample from landing to lift (needs `interactive=true`). One finger at a time. The mouse's primary button alone, unless the box says `mouse_buttons=any` | the sample: phase, place inside the box, place in the window, move since the last sample, finger, tool, buttons, pressure, a pen's lean, time, keys held |
| `pointer_multi` | the same, for every finger that touches the box, each with a press of its own (a pinch). Two fingers down on the box or on nodes inside it are both the box's: a Button or Slider inside lets go of its finger. A node writes `pointer` or `pointer_multi`, never both | the same sample; its finger's id says which finger, `started_on_descendant` whether it started on a node inside |
| `hover` | a pointer over such a box with nothing pressed, and once more when it is gone (needs `interactive=true`) | the same sample, and whether the pointer is over the box or left it |
| `wheel` | the mouse wheel turned over such a box (needs `interactive=true`) | place inside the box, notches, keys held |
| `run_activate` | a press lifted on the words of a link in the text of a Label or a Document (`RichText::push_link`, a Markdown link), on the Label or the Document | the link's id (`LinkId`) |
| `task_toggle` | a tap ticked the `Check` of a task in the Markdown on a Label or a Document (`- [ ] buy milk`), or the task's words, on the Label or the Document | the task (`TaskToggle`): its place among the text's tasks, its new side, the byte of its mark; `write_into` writes the new side into the text |
| `arrangement_settled` | a flip of an arrangement has landed: every box that moved for it is at rest. On the root line of a widget's body it is the widget's own arrangement, on a page's root line the page's. Comes in the frame the flip lands | the arrangement landed in, as the widget's or the page's enum |

**Value-bearing kinds**

| kind | value state (`when`) | live (`on:`) | commit (`on:`) | notes |
|---|---|---|---|---|
| `Check` | `selected` | — | `change` | `bool`; every flip commits |
| `Toggle` | `selected` (flips live mid-drag) | — | `change` | `bool`; on settle, only if the side differs from before the gesture |
| `choice` | `selected` per Radio | — | `change` on the GROUP line | the picked Radio's name; items style `when selected`, never wire `change` |
| `Slider` | — (`held` is the drag) | `edit` | `change` | `float`; release commits; a keyboard step commits directly |
| `Input` | — | `edit` | `change` | `String`; Enter or focus loss commits; a text written from code reports nothing |
| `List` | `selected` on the row's `ListItem` root | — | `change` | read the keys with `Runtime::selected_keys`; `activate` fires on every row tap |

Values on an `on:` key: a handler name (`on:activate=SaveBrush`), or a
call — `play(anim)`, `go(pose)`, `toggle(pose)`, and inside a widget
`emit(<signal>)`; `on:show` and `on:hide` take `play(anim)` only
(G0084). On a page, a named node needs no `on:` line
to be heard: the handler an event names is then the node's own name
(`saveButton`, `brushSize`). A Button's name hears its press, a
Check's or a Toggle's its change with its new side (`Toggle mute`
gives `Handler::Mute(bool)`), a Slider's its `change` and its `edit`:
one tap calls a name once. Inside a widget, only a node's `on:` line
is heard. Any word after `on:` that is not one of the events above is
build error G0049; on the line that places a widget, `on:` names one of
the widget's signals instead (G5005).

```gogo
Column spacing=8 {
    Slider brushSize min=1, max=300, value=80, width=fill,
        on:edit=PreviewBrush,      // live stream while held
        on:change=CommitBrush      // once, on release — the undo boundary
    Button saveButton text="Save"  // its tap names the handler `saveButton`
}
```

Rules of thumb: listen to `activate` on buttons, `change` on everything
else (a write from code brings no event back: the code that wrote
already knows); reach for `edit` only when you genuinely need the live
stream.

<!-- chapter _example-applayout -->
# App layout

Header, sidebar, main and footer on one Grid — `areas=` names the
regions, children bind to them by NAME (spans spelled in the map, no
coordinates anywhere).

```gogo
Grid app cols=[220, fill], width=fill, height=fill, spacing=2,
        areas=["header header: 56",
               "sidebar main: fill",
               "footer footer: 40"] {
    Rectangle header color=#2E4053
    Rectangle sidebar color=#3A5268
    Panel main background=#1F2430, padding=12 {
        Label body text="main content", font_size=15
    }
    Rectangle footer color=#2E4053
}
```

<!-- chapter _example-mainmenu -->
# Main Menu

A centered title-and-buttons column with a staggered entrance — the classic
entry screen. Copy it and rename the buttons: each tap reaches code as an
`Activate` event naming its button (`newGameButton`). The `appear` anim plays every
time the screen shows: each `.MenuButton` slides up with a springy settle
(`back_out` overshoots home), then gives a little pop.

```gogo
$bg     = #1F2430
$accent = #E51400

style MenuButton min_width=260, min_height=48, font_size=18 {
    when held background=alpha(white, 0.13), scale=0.97
}

anim appear duration_each=0.2 {
    each .MenuButton stagger_by=0.1 {
        translate.y from=40, to=0, easing=back_out   // settle = overshoot
        and opacity from=0,  to=1
        then scale.x to=1.05, duration=0.08, autoreverse=true   // a little pop
    }
}

View screen background=$bg {
    Column menu halign=center, valign=center, spacing=12, on:show=play(appear) {
        Label title text="MY GAME", font_size=42, font_color=$accent, halign=center
        gap 16
        Button newGameButton .MenuButton text="New Game"
        Button settingsButton .MenuButton text="Settings"
        Button quitButton .MenuButton text="Quit"
    }
}
```

<!-- chapter _example-settings -->
# Settings form

Labeled sliders and checks in a scrolling column. The `theme` line gives
every Label a density-correct default size in one place.

```gogo
theme { font_size = 15 }

Scroll page width=fill, height=fill {
    Column form spacing=10, width=fill {
        Label heading text="Settings", font_size=22
        Label l1 text="Brush size"
        Slider sizeSlider min=1, max=300, value=80, width=fill, min_height=44
        Label l2 text="Smoothing"
        Slider smoothSlider min=0, max=1, value=0.35, width=fill, min_height=44
        Check hapticsCheck text="Haptic feedback", selected=true, min_height=44
        Check autosaveCheck text="Autosave", min_height=44
    }
}
```

<!-- chapter _example-toolbar -->
# Toolbar over canvas

A full-bleed content layer with a floating bottom toolbar — `Layers` is
the depth container, so the bar's margins pin it freely over the canvas.

```gogo
style ToolButton min_size=64x44, font_size=15 {
    when held background=alpha(white, 0.13)
}

Layers stage width=fill, height=fill {
    Rectangle canvas color=#101418
    Panel bar halign=center, valign=bottom, margin_bottom=14,
            background=#2E4053, corner_radius=8, padding=6 {
        Row spacing=8 {
            Button paintButton .ToolButton text="Paint", toggle=true
            Button colorButton .ToolButton text="Color"
            Button undoButton .ToolButton text="Undo"
        }
    }
}
```

<!-- chapter _home -->
A `.gogo` file says what is on a page. Each line is a box; the boxes in it stand between `{` and `}`, and `word=value` says how it looks and what it does.

- [How do I…?](docs:questions) Answers with code to copy.
- Whole pages to start from: [a main menu](docs:_example-mainmenu), [a page with side panes](docs:_example-applayout), [a settings form](docs:_example-settings), [a toolbar over a canvas](docs:_example-toolbar).
- [What can stand after `=`](docs:_values), [states and events](docs:_events), [names of boxes](docs:_naming), [looks with a name](docs:_styleref), [keyboard and screen readers](docs:_accessibility).

## Place boxes

- `View`
- `Column`
- `Row`
- `Layers`
- `Panel`
- `Scroll`
- `Grid`
- `row`
- `skip`
- `Tiles`
- `Flow`
- `gap`

## Show something

- `Label`
- `Run`
- `Document`
- `CodeLines`
- `Image`
- `Rectangle`
- `Circle`
- `Arc`
- `Gradient`
- `Divider`
- `ProgressBar`
- `Surface`

## Press, type and pick

- `Button`
- `Input`
- `Check`
- `Toggle`
- `OnOffSwitch`
- `Slider`
- `choice`
- `Radio`
- `DropDown`

## Lists

- `repeat`
- `List`
- `ListItem`
- `Tree`
- `TreeItem`
- `Tabs`
- `Tab`
- `template`
- `empty`

## Over the page and beside it

- `Popup`
- `FindBar`
- `Menu`
- `MenuItem`
- `Toolbar`
- `TitleBar`
- `WindowButton`
- `Splitter`
- `Dock`
- `Pane`
- `PaneTabs`
- `ChildPage`
- `backdrop`
- `AdBanner`

## One look for many boxes

- `theme`
- `style`
- `text_theme`
- `uses`
- `atlas`
- `slice`

## Change when something happens

- `when`
- `transition`
- `arrangement`
- `seat`

`when` goes by one of these: `hovered`, `held`, `focused`, `focus_within`, `selected`, `disabled`, `opened`, `leaf`, `menu_opened`, `maximized`, `screen.portrait`, `screen.landscape`, `screen.lotsOfSpace`. A `transition` also by `any` and `base`.

## Move

- `anim`
- `then`
- `and`
- `key`
- `each`
- `page_transition`
- `forward_enter`
- `forward_exit`
- `back_exit`
- `back_enter`

What a step of an anim says: `from=`, `to=`, `duration=`, `easing=`, `delay=`, `offset=`, `after=`, `autoreverse=`, `anim=`, `t=`, `v=`, `jump=`, `exponent=`, `amplitude=`, `bounces=`, `bounciness=`, `oscillations=`, `springiness=`, `bounce=`.

What a `page_transition` says: `order=`, `stagger_by=`, `stagger_max_total=`, `pressed_item=`, `pivot_page=`, `pivot_item=`, `pivot_depth=`, `back_side=`, `every_other_item=`, `field_of_view=`, `duration_each=`, `wait_for_completion=`.

## Make a box of your own

- `widget`
- `slot`
- `signal`
- `state`
- `state_builtin`
- `keys`
- `behavior`
- `code`
- `layout`
- `page`
- `allow`

## Properties

- **Size**: `width=`, `height=`, `size=`, `min_width=`, `min_height=`, `min_size=`, `max_width=`, `max_height=`, `aspect=`
- **Place**: `halign=`, `valign=`, `margin=`, `padding=`, `spacing=`, `orientation=`, `overlay=`, `side=`, `align=`, `allow=`, `seat=`
- **Look**: `background=`, `color=`, `color.a=`, `opacity=`, `brightness=`, `visibility=`, `corner_radius=`, `border_thickness=`, `border_color=`, `border_dash=`, `outline_thickness=`, `outline_color=`, `clip_contents=`
- **Text**: `text=`, `font=`, `font_size=`, `letter_spacing=`, `font_color=`, `bold=`, `italic=`, `underline=`, `wrap=`, `clip_text=`, `text_fit=`, `text_flip=`, `horizontal_alignment=`, `vertical_alignment=`, `text_theme=`, `url=`
- **Pictures**: `source=`, `fit=`, `window=`, `sampling=`, `loading=`, `release=`, `is_playing=`
- **Shapes**: `sweep=`, `thickness=`, `dash=`, `stops=`, `fill=`, `angle=`, `repeat=`
- **Turn, move, grow**: `scale=`, `scale.x=`, `scale.y=`, `rotate=`, `translate.x=`, `translate.y=`, `translate.z` in an anim, `pivot=`, `reveal_x=`, `reveal_y=`, `zoom=`
- **Values and picks**: `value=`, `min=`, `max=`, `step=`, `selected=`, `toggle=`, `select=`, `disabled=`, `disabled_opacity=`, `automatic=`
- **Press and keys**: `interactive=`, `touch_margin=`, `touch_target=`, `tap_pulse=`, `press_tilt=`, `mouse_buttons=`, `keyboard_target=`, `keys=`, `autorepeat_after_sec=`, `autorepeat_per_sec=`, `autorepeat_speed_up_sec=`, `accessibility_name=`
- **Fields and long texts**: `placeholder_text=`, `max_length=`, `multiline=`, `commit_on_enter=`, `unused_keys_to=`, `editable=`, `line_numbers=`, `scroll_past_end=`, `selection_color=`, `highlight_color=`, `caret_line_color=`
- **Parts of a text**, in a `text_theme`: `bullet=`, `header_background=`, `indent=`, and of `h1`, `code_block`, `link`, `quote`, `quote_bar`, `rule`, `list`, `picture`, `table`, `task`
- **Lists, grids, tabs**: `cols=`, `cells=`, `areas=`, `row_height=`, `col_span=`, `row_span=`, `span=`, `full_row=`, `layout=`, `bars=`, `scrollbar_side=`, `level=`, `leaf=`, `type=`, `overflow=`
- **Pages and pictures of your own**: `page=`, `open_pages_inside=`, `draw=`, `depth=`, `capture_mouse=`, `page_transition=`, `page_item=`, `page_shared_as=`
- **A window's title bar**: `action=`, `show_under_system_title_bar_macos_linux=`
- **Which panes a person drags**: `can_drag=`, `can_drag_pane_to_new_window=`
- **Of a style**: `for=`

## Events

- **Press**: `on:activate=`, `on:double_click=`, `on:press=`, `on:release=`, `on:autorepeat=`
- **A new value**: `on:change=`, `on:edit=`, `on:select=`
- **Lists and tabs**: `on:open=`, `on:close=`, `on:reorder=`, `on:drag_out=`, `on:reselect=`, `on:pane_from_outside=`
- **Links and tasks**: `on:run_activate=`, `on:task_toggle=`
- **Keys and the mouse**: `on:key=`, `on:hover=`, `on:wheel=`, `on:zoom=`, `on:pointer=`, `on:pointer_multi=`
- **A box shows and hides**: `on:show=`, `on:hide=`

<!-- chapter _naming -->
# Names of boxes

The bare word after the type is the node's NAME — the handle everything
else targets: anim lines and top-level `when` responses (`bar.height`),
Grid `areas=` binding, and the handler its events name (a tap on
`paintButton` names `paintButton`; a build generates `Handler::PaintButton`
and `NAMES.paint_button`, so code naming a node the file no longer has does
not compile). One name per node, lowerCamel by
convention. Unnamed nodes are fine — they just can't be targeted.

```gogo
Column spacing=8 {
    Label title text="Named nodes", font_size=15
    Rectangle bar color=teal, width=200, height=24
}
anim slide {
    bar.translate.x from=-40, to=0, duration=0.4, easing=cubic_out
}
```

<!-- chapter _styleref -->
# Looks with a name

`.Style` after the type (and optional name) dresses the node in that
style's property bag. Local properties win over the style's; several
(`.A .B`) apply left to right. A style carries `when` responses and
`transition` rules along with plain props — the wearer gets those too.

```gogo
style Chip background=#2E4053, corner_radius=12, min_height=36 {
    when held background=#3A5268
}
Row spacing=8 {
    Button one .Chip text="One"
    Button two .Chip text="Two"
}
```

<!-- chapter _values -->
## Values in gogo

| shape | meaning |
|---|---|
| `36`, `0.5`, `-4` | bare numbers on LENGTH properties are epx; there is no other unit (`36px` is build error G0038) |
| `"Paint"` | strings; `"new stroke"/newStroke` marks a translation term |
| `true` / `false` | booleans |
| `#E51400CC`<br>`red`<br>`accent`<br>`alpha(black, 0.5)` | colors: hex with alpha LAST, palette names, semantic tokens; each goes in `alpha(<color>, <0..1>)` for its final alpha |
| `$name` | a widget parameter (innermost scope) or theme token |
| `fill`, `hug`, `fill(2)` | sizing words on `width=`/`height=`/tracks |
| `center_bottom` | enum members / handler / easing / anim names (enum words ignore letter case) |
| `220x110`, `220x`, `x110` | size shorthand (both axes, epx) |
| `[80, hug, fill(2)]` | lists — only Grid `cols=`/`areas=`, Gradient `stops=`, `border_dash=`, an Arc's `dash=` and an Image's `window=` take one |
| `play(appear)`<br>`go(expanded)`<br>`toggle(expanded)`<br>`emit(Saved)` | calls on `on:` keys — `toggle` flips between the pose and base |
| `"res://assets/icons/save.png"` | resource paths on `source=` and `font=`, scheme always written (`res://` = a file under the build's resource root, checked at build); see the `source` card |
| `safe` | the screen's safe-area inset, on padding/margin edge keys |

**What is epx? (effective pixels)**

One epx is a perceptual pixel: the renderer multiplies it by the screen's
density scale, so `min_height=36` is the same finger-size touch target and
`font_size=15` the same legible text on a phone, a monitor, or a TV across
the room. Every number on a length property is epx; device pixels never
appear in a `.gogo` file.

```gogo
$accent = #E51400
Column spacing=8 {
    Label title text="Size", font_size=15
    Slider s min=1, max=300, value=80, width=fill, min_height=44
    Rectangle swatch color=alpha($accent, 0.8), size=120x24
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

On a Document's `template CodeBlock` line it says that a block of code came into view, or that its text is another: `Handler::ChartChanged(code)`.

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

<!-- event drag_out -->
When the person drags a tab out of the strip of a `Tabs`, or a row out of a `List` or a `Tree`. It comes once, with the pointer still down. Nothing has moved yet: your code does what the drag is for.

```gogo
Tabs tabs width=fill, height=hug, on:drag_out=TabDraggedOut {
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

A tab leaves 24 epx or more away from its strip. Where the host moves a window with the pointer (TurboDot on Windows), it leaves at the strip's edge, 4 epx out of it with a mouse, so its window is under the pointer at once. The handler carries the tab and where the pointer is, in the page's epx: `Handler::TabDraggedOut(tab, at)`. Take the tab out of your own list, and give what it showed another place, such as a window of its own.

```gogo
List files width=fill, height=fill, on:activate=FilePressed, on:drag_out=FileDraggedOut {
    empty { Label nothing text="No files" }
    repeat paths by $item.path {
        ListItem file padding=6 { Label words text=$item.path }
    }
}
```

A row leaves once the mouse moves 4 epx, or with a finger that held it still for half a second: `Handler::FileDraggedOut(key, at)`. The row stays in the list, and no `on:activate=` follows. With TurboDot, `host.drag_as_pane(key, DragLabel { name: "main.rs", icon: Some(icons::RUST), hint: "Esc to cancel" })` has the name follow the pointer, with the icon left of it and the smaller line under it, and the `Dock` the person lets go over opens the file there (`on:pane_from_outside=`).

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

<!-- event pane_from_outside -->
When the person lets go of a pane of another page over this `Dock`: a pane that was dragged out of its own Dock into a window, with that window let go here, or a row of a list that your code drags as a pane. With this line the Dock shows its mark under such a window and hears the drop, also where that window is held over a pane of this Dock that has a window of its own. Nothing has moved yet: the page's code takes what came.

```gogo
View page {
    Dock work can_drag_pane_to_new_window=true, width=fill, height=fill, on:pane_from_outside=PanesArrived {
        template Tab $title="" { Label title text=$title, padding=8 }
        layout Row {
            Tabs editors {
                repeat open by $item.path {
                    Pane file title=$item.path { Label body text=$item.path }
                }
                empty { Label nothing text="Nothing is open" }
            }
        }
    }
}
```

In the handler, with TurboDot:

- `host.with_page_of_outside_panes(|from: &mut NotesPage, host, panes| …)` calls the page the panes are of, with each pane as that page knows it: `OutsidePane::Row(key)` for a row of a `repeat`, `OutsidePane::Written(node)` for a pane its file writes by itself. That page takes a row out of its own list, and hides a pane it writes.
- This page adds them to its list (`set_items`). Then `host.ui.land_panes_from_outside(&panes)` puts the new panes where the mark was.

A pane the file writes by itself has no row to take away: its page gives what the pane shows, and hides it. Without the line, a pane let go over the Dock stays in its window. Windows only: no other system moves a window with the pointer.

**A row of a list**, on every system: its page calls `host.drag_as_pane(key, DragLabel { name: "main.rs", icon: None, hint: "Esc to cancel" })` in the handler of `on:drag_out=`. Let go here, the row comes as `OutsidePane::Row(key)`, and this page opens what the key stands for. For a list in this same page, `host.panes_from_outside()` gives it.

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

A press on another tab raises `change`. On a `Dock` it is the tab of the pane in use: a press on the picked tab of another group puts that group in use, and raises `change`.

<!-- event run_activate -->
When a link in a text is pressed that the code put there: a Markdown link, on a Label or a `Document`. The handler carries which link: `Handler::LinkPressed(link)`.

```gogo
Document notes width=fill, height=fill, on:run_activate=LinkPressed,
    text=rich"Read [what is new](https://example.com)."
```

After it, TurboDot opens an address that starts with `https://`, `http://` or `mailto:`, unless the handler says not to (`event.prevent_default()`). `link_url` has the address of any other.

Tab goes from link to link, and Enter presses the one it is on. A link that the file writes itself is a `Run`, with its own `on:activate=`.

<!-- event select -->
When other words of a `Document` are selected, or its caret is somewhere else.

```gogo
Document code width=fill, height=fill, on:select=CodeSelected,
    text="Drag over these words.\nA double click takes one word."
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
Document todo width=fill, height=fill, on:task_toggle=Ticked, text=rich"""
        - [ ] Buy milk
        - [x] Call Anna
    """
```

The handler carries the task: its place, whether it is done, and `write_into`, which writes that into the Markdown.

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
- **In a widget** each one placed has its own: `play(x)` in it plays that one, `Runtime::play_in` does it from code. So has each row of a `repeat`.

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

On an `each` line of an anim or a `page_transition`, `as` names the box each step moves, so a step can work out its number from it:

```gogo
style Card width=40, height=60, background=panel, corner_radius=4
anim fan {
    each .Card as $card {
        rotate to=6 * $card.index, duration=0.3
    }
}
Row hand on:show=play(fan) {
    Panel first .Card
    Panel second .Card
    Panel third .Card
}
```

- `$card.index` is the box's place, 0 for the first, and `$card.count` how many there are.
- In `each page_item as $item` of a `page_transition` the item has more: `$item.direction_from_tap.x` and `.y`, `$item.distance_from_tap`, `$item.x`, `$item.y`, `$item.random`.
- The calculation goes in a step's `from=`, `to=` and `offset=`.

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
            slot progress automatic=length by $value in $min..$max { Rectangle color=accent }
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
    when focused background=alpha(accent, 0.3), scale=1.05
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
    when held background=alpha(white, 0.13), scale=0.97
}
Button tryButton .Pressy text="Press me"
```

It is for what can be pressed: a Button and its like, a Slider and a Toggle during their drag, a row of a List, and a widget with `state_builtin held`. For a look that stays take `selected`.

<!-- line hovered, state hovered -->
While the mouse is over the box. A finger never is, so let nothing depend on it.

```gogo
style Hovery min_width=88, min_height=36 {
    transition duration=0.15, easing=cubic_out
    when hovered background=alpha(white, 0.08)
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

<!-- line maximized, state maximized -->
The state of a `WindowButton` while its window is as large as its screen. Written in the button's block: the place for the other sign of the button that maximizes.

```gogo
TitleBar bar width=fill, height=36, show_under_system_title_bar_macos_linux=true {
    Label title text="Notes", width=fill
    WindowButton maximize action=maximize, width=46 {
        Label sign text="□", halign=center, valign=center
        when maximized sign.text="❐"
    }
}
```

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

<!-- line page_transition, state page_transition, line forward_enter, line forward_exit, line back_exit, line back_enter, property page_transition -->
How a page comes onto the screen and leaves it. The block has a name and four slots, and the page's `View` names the block.

```gogo
page_transition slide {
    forward_enter {
        translate.x from=60, to=0, duration=0.3, easing=cubic_out
        and opacity from=0, to=1, duration=0.24
    }
    forward_exit { }
    back_exit {
        translate.x to=60, duration=0.2, easing=cubic_in
        and opacity to=0, duration=0.2
    }
    back_enter {
        translate.x from=-30, to=0, duration=0.2, easing=cubic_out
    }
}

View page page_transition=slide {
    Label words text="Settings", halign=center, valign=center
}
```

- `forward_enter` plays when the page opens, `forward_exit` when another page opens over it, `back_exit` when Back takes it away, `back_enter` when the page over it has left.
- Write all four. A slot that does nothing is `forward_exit { }`.
- A step names no node and moves the whole page. `each page_item { }` moves each box marked `page_item=true`.
- `each page_strip columns=8 { }` in the place of `each page_item` cuts a picture of the page into eight strips side by side and moves each; `rows=6` cuts it into six, one under another.
- `wait_for_completion=true` on an exit slot: the other page comes in once this one is gone.
- gogo has thirteen of its own, which a `View` names with no block and no `uses`: `turnstile`, `feather`, `continuum`, `ripple`, `swivel`, `tiles`, `zipper`, `domino`, `flap`, `burst`, `revolve`, `blinds`, `louvers`. A block of yours with the same name is used in its place.
- Code gives a page any of gogo's own while the program runs: `host.ui.set_page_transition(OwnPageTransition::Tiles)`.
- To read one of gogo's own, hold Ctrl and click its name, or press F12 on it. "Copy into my project" under it makes it yours to change.
- Put the block and a style that names it in one file, and every page that `uses` the file moves the same way.

<!-- line play, state play -->
At an event: plays an `anim`, with no code. `on:show=play(x)` plays it as the box shows, also when the page starts, and `on:hide=play(x)` before the box is gone. A new row of a `repeat` that has the box from its start does not play it. As a step of an anim, `play badgeIntro` plays another one in it.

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
    when held background=alpha(white, 0.13)
}

Button paintButton .ToolButton text="Paint"
```

It can hold `when`, how the box looks while it is pressed or picked, and `transition`, how long that change takes.

A style starts from others as a box does, with their names after its own. What it says itself counts more, and of two others the later one:

```gogo
style Base min_height=36, corner_radius=6
style Warn .Base, background=danger {
    when held background=alpha(danger, 0.7)
}
Button deleteButton .Warn text="Delete"
```

<!-- line template, state template -->
What each row looks like, written once: `template ListItem` in a List, `template TreeItem` in a Tree, `template Tab` in a Tabs or a Dock. The row's own line gives what differs, by the template's `$` names.

```gogo
List people width=240, height=120 {
    template ListItem $name="", $note="" {
        Column padding=6 {
            Label title text=$name, font_weight=bold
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
- `template CodeBlock` in a Document is what each block of code of its text shows: `CodeLines` for its lines, and a `Copy` button beside them. `for_type=sh` makes it the one for shell commands.
- `template Bullet for_type=worked` in a Document is what an item of its text shows in place of the bullet, when it starts `- [worked]`: a green dot, a ring that turns. `width=72` on the line moves the item's words right of a wide one.
- `template More` in a Toolbar is the "…" button for the tools that don't fit.

<!-- line text_theme, state text_theme, property text_theme, part h1, part h2, part h3, part h4, part h5, part h6, part code, part link, part quote, part code_block, part quote_bar, part rule, part list, part picture, part table, part task -->
How the parts of a Markdown text look, written once: the headings (`h1` to `h6`), `code`, `link`, `quote`, the items of a `list`, each `task`. A Document also has `code_block`, `quote_bar`, `rule`, `picture` and `table`. A part it does not name keeps gogo's look.

```gogo
text_theme Reader spacing=12 {
    h1 font_size=28
    link font_color=#2060FF, underline=false
    code_block background=#F2F2F2, corner_radius=6, padding=10, font_size=13
}

text_theme Night .Reader {
    h1 font_color=#FFD27A
}

theme {
    text_theme = Reader
}

theme dark {
    text_theme = Night
}

View notesPage {
    Document notes width=fill, height=fill, text=rich"""
            # Changes
            Read [what is new](https://example.com).

            ```sh
            cargo run
            ```
        """
}
```

- **To use it**: `text_theme=Reader` on a Label or a Document, `theme text_theme=Reader` in a box for all texts in it, or `theme { text_theme = Reader }` for the page. The nearest one counts.
- **`text_theme Night .Reader`** starts from Reader: it has Reader's words, and its own count more.
- **For a dark page**: `theme dark { text_theme = Night }`. Give it another name than the variant's.

<!-- line theme, state theme -->
What the boxes of a page share. It has these forms:

- **`theme { … }`** at the top of a file: `$values`, colors, and how each kind of box looks. A `$value` can stand outside of it too.
- **`theme dark { … }`**: other values, for as long as the code picks `dark` (`Runtime::set_theme_variant`).
- **`theme { accent = #8C5BFF }`**: the color that switches, sliders and marks have. Code can give all pages another while the app runs: `host.nav.set_accent(color)`.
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
    when held background=alpha(white, 0.13)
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
    when held background=alpha(white, 0.13), scale=0.97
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

<!-- property action, step action -->
What a press of a `WindowButton` does to the window: `minimize`, `maximize` or `close`. Every WindowButton writes it, on its own line.

```gogo
TitleBar bar width=fill, height=36, show_under_system_title_bar_macos_linux=false {
    Label title text="Settings", width=fill
    WindowButton close action=close, text="×"
}
```

`maximize` gives a window that is as large as its screen its size back. `close` asks the pages first, as the system's own close button does.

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
    Rectangle backdrop color=alpha(black, 0.5), width=fill, height=fill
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

<!-- property back_side, step back_side -->
On a `page_transition`: `hidden` draws no item that the camera sees from behind. `shown`, as with no word, draws it as a mirror image.

```gogo
page_transition cube pivot_page=0.5x0.5, pivot_depth=0.5, back_side=hidden {
    forward_enter { rotate.y from=-90, to=0, duration=0.5, easing=cubic_in_out }
    forward_exit { rotate.y to=90, duration=0.5, easing=cubic_in_out }
    back_exit { rotate.y to=-90, duration=0.5, easing=cubic_in_out }
    back_enter { rotate.y from=90, to=0, duration=0.5, easing=cubic_in_out }
}

View page page_transition=cube {
    Label title text="Settings"
}
```

- A box that turns about its own middle shows its back past 90 degrees. With [`pivot_depth=`](pivot_depth.md) it does so sooner: a camera in front of a cube sees a side face from behind.

<!-- property background, step background -->
The color behind what is in a box. It changes the color and nothing else.

```gogo
Panel plate background=charcoal, corner_radius=6, padding=10 {
    Button okButton text="OK" {
        when held background=alpha(white, 0.13)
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

<!-- property bold, step bold -->
`bold=` is no word of gogo since 0.7.4. How heavy a box's letters are is `font_weight=`: write `font_weight=bold` where a file said `bold=true`.

```gogo
Column spacing=6 {
    Label title text="Brushes", font_weight=bold
}
```

See `font_weight` for the other weights, and for a `font_family`, which holds a font file for each weight.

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

<!-- property brightness, step brightness -->
How light a box is drawn, with all in it: 1 as it is, 0 black. The box stays as solid as it was.

```gogo
Row spacing=10 {
    Rectangle lit color=accent, size=60x28
    Rectangle dimmed color=accent, size=60x28, brightness=0.4
}
```

An `anim`, a `when` and a `transition` can change it. In a `page_transition` it darkens an item as it turns away:

```gogo
page_transition dusk pivot_page=0x0.5 {
    forward_enter { }
    forward_exit {
        each page_item {
            rotate.y to=80, duration=0.3, easing=expo_in
            and brightness to=0.4, duration=0.3
        }
    }
    back_exit { }
    back_enter { }
}

View page page_transition=dusk {
    Label title page_item=true, text="Settings"
}
```

- A `Surface` keeps its colors, and so do the shapes of an SVG that do not take the Image's `color=`.

<!-- property bullet, step bullet -->
In a `text_theme`, on `list`: the sign before each item of a list. `•` when not written. It is the same in every language, so it takes no translation key.

```gogo
text_theme Reader {
    list bullet="–", indent=20
}

View page {
    Document notes width=fill, height=fill, text_theme=Reader, text=rich"""
            - Milk
            - Eggs
        """
}
```

<!-- property can_drag, step can_drag -->
With `can_drag=false` a pane of a `Dock` stays where the file has it: a person cannot drag its tab, and a tab let go before it lands after it. For a pane that is always there and always first, as a start page.

```gogo
View page {
    Dock work can_drag_pane_to_new_window=true, width=fill, height=fill {
        template Tab $title="" { Label title text=$title, padding=8 }
        layout Row {
            Tabs open {
                Pane home title="Home", can_drag=false { Label one text="Welcome" }
                Pane notes title="Notes" { Label two text="The notes" }
            }
        }
    }
}
```

- The empty room of its strip drags nothing either: the pane's whole group stays.
- Other panes come and go beside it as in any Dock.

Without the word, a pane goes wherever its tab is dragged.

<!-- property can_drag_pane_to_new_window, step can_drag_pane_to_new_window -->
With `can_drag_pane_to_new_window=true` a person drags a pane out of a `Dock` into a window of its own, to see it on another monitor. Drag a tab out of its strip, or the empty room of a strip of tabs to take the whole strip. The window follows the pointer and lands where you let go (Windows). With TurboDot it is as large as the pane was, and at most half as wide and half as high as the display. On macOS and Linux a tab leaves 24 epx out of the Dock, and its window opens where the system puts it.

```gogo
View page {
    Dock work can_drag_pane_to_new_window=true, width=fill, height=fill {
        template Tab $title="" { Label title text=$title, padding=8 }
        layout Row {
            Pane files title="Files", width=260 { Label one text="The files" }
            Pane notes title="Notes" { Label two text="The notes" }
        }
    }
}
```

- The pane stays a pane of its page: its name, its events and its code work as before.
- In the new window panes are arranged as in the Dock: a tab dropped there joins, splits or lies beside.
- The new window has a title bar the Dock draws: the window's tabs, and buttons that minimize, maximize and close the window (Windows). On macOS and Linux the window keeps the title bar of the system, and its tabs are over its panes.
- To write that bar yourself, add `template TitleBar show_under_system_title_bar_macos_linux=false { … }` to the Dock: its block is what the bar holds, and a `PaneTabs` line there is where the window's tabs sit.
- Let go of the new window over another such window, or over the Dock, and the pane lands there (Windows). While you hold it there, the Dock shows where it lands, and the held window is see-through.
- To put a pane back by hand, drag the new window by the free room of its title bar, or by the pane's tab, and let go over the Dock.
- The window's close button puts its panes back into the Dock.
- The new window may lie behind others. In TurboDot, `host.nav.bring_pane_window_to_front(pane)` brings the window of that pane to the front.
- The last pane that the Dock itself shows stays in the Dock.
- `host.ui.save_layout()` keeps the new window with its place on the desktop, and `host.ui.restore_layout(&saved)` opens it again.
- A program that shows one window alone, as on a phone, keeps every pane in the Dock.

Without the word, a tab let go outside the Dock goes back to where it was.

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
    caret_line_color=#FFFFFF0D, text="lives = 3\nspeed = 12"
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

On a `ChildPage` line the box cuts the pages it shows at its own sides: a page that a `page_transition` turns in 3D is drawn past them.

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

<!-- property easing, step easing, step exponent, step power, step amplitude, step bounces, step bounciness, step oscillations, step springiness, step bounce -->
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
| `expo` | the sharpest; `exponent=` says how sharp (7 when not written) |
| `power` | as `quad` to `quint`, with any number: `power=2.5` |
| `back` | goes past its end and comes back; `amplitude=` says how far |
| `bounce` | bounces at its end; `bounces=` says how often, `bounciness=` how they get smaller |
| `elastic` | swings around its end, as a spring; `oscillations=` says how often, `springiness=` how that fades |
| `spring` | lands as a thing with weight: past its end, a little back under it, at rest; `bounce=` says how far past, from 0.05 to 0.95 (0.45 when not written) |

`_out` after the name slows down at the end: good for what comes in. `_in` starts slowly: good for what leaves. `_in_out` does both. Without one it is `_out`.

Write the numbers beside it: `easing=bounce, bounces=2, bounciness=3`.

<!-- property editable, step editable -->
With `editable=true` a `Document`'s text can be typed in, with the keys of a code editor: many carets, undo, lines moved with Alt and the arrows. Without it, the text can be read, selected and copied.

```gogo
Document code width=fill, height=fill, editable=true, line_numbers=true,
    on:edit=TextTyped, on:change=TextLeft, text="lives = 3\nspeed = 12"
```

`on:edit=` hears each change, `on:change=` that the keyboard left a text that changed. The code reads the text with `source_of`. For a name or a message, take an `Input`.

<!-- property every_other_item, step every_other_item -->
On a `page_transition`: `every_other_item=mirrored` plays each slot as its mirror image, left to right, for the second item, the fourth and so on. The items are counted in the block's `order=`.

```gogo
page_transition zipper pivot_page=0x0.5, every_other_item=mirrored, order=top_down, stagger_by=0.036 {
    forward_enter {
        each page_item {
            rotate.y from=-46, to=0, duration=0.54, easing=expo_out
            and opacity from=0, to=1, duration=0.1
        }
    }
    forward_exit {
        each page_item {
            rotate.y to=80, duration=0.3, easing=expo_in
        }
    }
    back_exit { }
    back_enter { }
}

View page page_transition=zipper {
    Column spacing=8 {
        Label first page_item=true, text="Milk"
        Label second page_item=true, text="Bread"
        Label third page_item=true, text="Eggs"
    }
}
```

"Milk" and "Eggs" swing on the page's left edge, "Bread" on its right edge and the other way.

- For a mirrored item `rotate.y`, `rotate` and `translate.x` go the other way.
- The point of [`pivot_page=`](pivot_page.md) or [`pivot_item=`](pivot_item.md) is as far from the right edge as it is written from the left. A box's own `pivot=` stays as it is.
- The same word makes rows slide in from the left and from the right in turns: `translate.x from=-60, to=0`.

<!-- property field_of_view, step field_of_view -->
On a `page_transition`: how wide the camera sees the boxes the block turns with `rotate.x` and `rotate.y`, in degrees from 1 to 170. A wide one turns deep, a narrow one almost flat. 57 when not written, as on Windows Phone.

```gogo
page_transition deep_turn pivot_page=0x0.5, field_of_view=100 {
    forward_enter { rotate.y from=-80, to=0, duration=0.35, easing=expo_out }
    forward_exit { rotate.y to=50, duration=0.25, easing=expo_in }
    back_exit { rotate.y to=-80, duration=0.25, easing=expo_in }
    back_enter { rotate.y from=50, to=0, duration=0.35, easing=expo_out }
}

View page page_transition=deep_turn {
    Label title text="Settings"
}
```

- The camera is in front of the page's middle, as far away as makes the page's longer side fill its view: a wider view puts it nearer.
- A box that an anim turns outside a `page_transition` keeps 57 degrees.

<!-- property fill, step fill -->
How the colors of a Gradient run: `linear` along a line, `radial` from the middle out, `conic` around the middle. Without it: `linear`.

```gogo
Row spacing=8 {
    Gradient lin fill=linear, stops=[teal, purple], width=70, height=40
    Gradient rad fill=radial, stops=[accent, alpha(accent, 0)], width=70, height=40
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

A family of files, one for each weight, has a name: `$body = font_family { regular = "res://fonts/Regular.ttf", … }`, a row under another. `font=$body` then draws each box in the file of its `font_weight=`.

Written in the `theme`, it is the font of every page that `uses` the file. The build puts the font into the program. A text with no font is in the one that most pages of the program have in their `theme`, of a family its `regular` file. A program needs one font at least to start.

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

<!-- property font_weight, step font_weight, property italic -->
`font_weight=` says how heavy a box's own letters are, `italic=true` makes them lean.

```gogo
$body = font_family {
    light = "res://fonts/Body-Light.ttf"
    regular = "res://fonts/Body-Regular.ttf"
    italic = "res://fonts/Body-Italic.ttf"
    bold = "res://fonts/Body-Bold.ttf"
}

theme {
    font = $body
}

View page {
    Column spacing=6 {
        Label title text="Brushes", font_weight=light, font_size=32
        Label name text="Soft round", font_weight=bold
        Label note text="Not saved yet", italic=true
    }
}
```

The weights: `thin`, `extra_light`, `light`, `regular`, `medium`, `semibold`, `bold`, `extra_bold`, `black`. They are the numbers 100 to 900, and a number is taken too: `font_weight=450`.

- **A family gives the file.** A `font_family` names one font file for each weight, and `italic` or `<weight>_italic` for the leaning ones. A box whose `font=` is the family draws in the file of its weight, or the nearest one the family has.
- **One file** (`font="res://fonts/Body.ttf"`) has one weight. From `semibold` up its letters are drawn thicker, or are the file's own bold where the file is a variable font. A lighter weight changes nothing.
- **No file for it.** A weight from `semibold` up with no file that heavy is the heaviest file, drawn thicker. `italic=true` with no italic file is the upright file, leaned.
- In a `when` they change nothing but the letters. The box keeps the room of its bold words, so a tab that turns bold moves no other.

The words are the box's own: a Label in a Button writes its own. A few words of a text are bold with stars: `text=rich"A **big** one"`. Where the font is a family they are in its bold file, whoever writes the text: the page's file, Markdown or code.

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
    stops=[accent@0, alpha(accent, 0)@1], width=120, height=40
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
    Document notes width=fill, height=fill, text_theme=Reader, text=rich"""
            | Day      | Weather |
            |----------|---------|
            | Saturday | Sun     |
            | Sunday   | Rain    |
        """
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
Document notes width=fill, height=fill, highlight_color=#FFE08055,
    text="The moon is 384,400 km away."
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

<!-- property is_playing, step is_playing -->
With `is_playing=true` an `Image` plays the motion its SVG holds, again and again, for as long as the Image shows. For a spinner, a hand that waves.

```gogo
View page {
    Image spark source="res://assets/spark.svg", width=48, height=48, is_playing=true
}
```

- Hidden, the picture stands and costs nothing. Shown again, it goes on.
- `is_playing=false` shows the picture at rest, as an Image without the word does.
- A row turns it on by its own item, `is_playing=$item.is_busy`, a page by a `when`, code by `prop::IS_PLAYING`.
- A program that plays no animations shows it at rest.

To play a picture once, at another speed, or from code: `anim think for=spark`. An Image takes the word or such an anim, not both.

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

<!-- property letter_spacing, step letter_spacing -->
On a Label: room added after each letter, in epx. Under zero the letters stand nearer.

```gogo
Column spacing=4 {
    Label kicker text="SETTINGS", font_size=13, letter_spacing=1.8
    Label title text="display", font_size=64, letter_spacing=-2
}
```

- Small capitals read better with some room, a large thin title with a little less.
- A Label of Markdown or with `Run`s keeps the font's own spacing.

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
Document code width=fill, height=fill, line_numbers=true,
    text="lives = 3\nspeed = 12\nname = \"Moon\""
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
        Panel first height=40, background=teal
        Panel second height=40, background=purple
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
Layers painting width=fill, height=fill, background=panel, interactive=true,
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

- `play(appear)` plays an anim. It is all that `on:show=` and `on:hide=` take.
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

An `anim`, a `when` and a `transition` can change it. For one color alone, write it with the color: `alpha(black, 0.5)`. To darken a box and keep it solid, write [`brightness=`](brightness.md).

<!-- property open_pages_inside, step open_pages_inside -->
With `open_pages_inside=true` a page that is opened from the page in a `ChildPage` opens in that box too. What is beside the box stays: the tabs over it, a side pane.

```gogo
ChildPage content width=fill, height=fill, open_pages_inside=true
```

Without it, the new page covers the whole window.

<!-- property order, step order -->
On a `page_transition`: which item starts first. `file` is the order they are written in.

```gogo
page_transition rows order=bottom_up, stagger_by=0.05 {
    forward_enter {
        each page_item { opacity from=0, to=1, duration=0.2 }
    }
    forward_exit { }
    back_exit { }
    back_enter { }
}

View page page_transition=rows {
    Column spacing=8 {
        Label first page_item=true, text="Milk"
        Label second page_item=true, text="Bread"
    }
}
```

The words: `file`, `top_down`, `bottom_up`, `left_right`, `right_left`, `diagonal`, `from_tap`, `random`. All but `file` go by where a box is on the screen: `left_right` starts at the screen's left. `from_tap` starts with the item nearest to where the person pressed, and is `top_down` after a key.

`order=reversed(diagonal)` is an order from its other end: the last item starts first.

An `each` line may write its own, for its slot: `each page_strip columns=8, order=right_left { … }` in the two back slots plays Back from the other side.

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

<!-- property outline_color, step outline_color -->
The color of the line inside a box's edge. It needs `outline_thickness=` too: one alone draws nothing.

```gogo
Panel picked width=120, height=80, background=panel,
    outline_color=accent, outline_thickness=2 {
    Label pickedText text="picked", font_size=14
}
```

The line is drawn over what is in the box and takes no room. Write the color in a `when` and the line shows only then: `when hovered outline_color=accent`.

<!-- property outline_thickness, step outline_thickness -->
How thick the line inside a box's edge is. It needs `outline_color=` too: one alone draws nothing.

```gogo
Button tile width=120, height=80, padding=0, background=accent,
    outline_thickness=3 {
    when hovered outline_color=alpha(#FFFFFF, 0.3)
    Label tileName text="mail", halign=left, valign=bottom
}
```

The line is drawn over what is in the box and takes no room: nothing in the box moves when the line shows. A border (`border_thickness=`) takes room. The line has the box's `corner_radius=`.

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

<!-- property page_item, step page_item -->
`true`: a `page_transition` moves the box by itself, as one item. `each page_item` in a slot says how.

```gogo
page_transition rows order=top_down, stagger_by=0.05 {
    forward_enter {
        each page_item {
            translate.y from=24, to=0, duration=0.3, easing=cubic_out
            and opacity from=0, to=1, duration=0.2
        }
    }
    forward_exit { }
    back_exit { }
    back_enter { }
}

View page page_transition=rows {
    Column spacing=8 {
        Label title page_item=true, text="Notes"
        Label first page_item=true, text="Milk"
        Label second page_item=true, text="Bread"
    }
}
```

Only the items on screen move. A page with no `page_item` is one item: its `View`. An item inside another does not build.

<!-- property page_shared_as, step page_shared_as -->
A label for a box that the next page shows too, such as a person's photo in a list and on the person's page. Both pages write the same label. With `each page_shared_item { fly }` in an enter slot of the page that comes, the box flies from its place on the page that leaves to its place there.

```gogo
page_transition person {
    forward_enter {
        each page_shared_item { fly duration=0.5, easing=expo_out }
    }
    forward_exit { }
    back_exit { }
    back_enter { }
}

View page page_transition=person {
    Panel photo 48x48, background=#5B8CFF, page_shared_as=person_photo
}
```

- The box that comes starts at the other one's place, as large as fits inside it, and fades in. The other one flies the same way and fades out.
- The animation box is determined by what the node draws: a `Label` flies by the box of its text and an `Image` by the box of its picture, whatever room the node takes. A title that fills its row starts with its letters exactly on the name it flies from. A `Button` with `text=` and no body of its own flies by its text too, and its plate goes along.
- The label is on a box of two pages. A program in which one page alone carries it does not build.
- While its page leaves, the other box stays lit where it is, above both pages.
- Of several boxes with one label (each row of a list) the one in the item that was pressed flies. With no press on one of them, the one that flew last does, and else the first on screen: a tile that opens a list flies to the list's first row. Code names another with `host.ui.set_page_shared_item(node)`.
- At Back the box flies to the box it came from: write the `each page_shared_item` line in `back_enter` of the page under.
- No box of the label on screen: nothing flies.

<!-- property pivot, step pivot -->
The point of a box that stays in place while `scale=` and `rotate=` change it: `0x0` is its top left corner, `1x1` its bottom right, `0.5x0.5` its middle, which it is when not written.

```gogo
Panel door 60x90, background=accent, pivot=0x0.5 {
    when hovered scale.x=0.4
}
```

This door turns on its left edge.

<!-- property pivot_depth, step pivot_depth -->
On a `page_transition`: how far behind the page the point is that its items turn about, in widths of the page, from 0 to 10. 0 when not written: the point is on the page.

```gogo
page_transition cube pivot_page=0.5x0.5, pivot_depth=0.5, back_side=hidden {
    forward_enter { rotate.y from=-90, to=0, duration=0.5, easing=cubic_in_out }
    forward_exit { rotate.y to=90, duration=0.5, easing=cubic_in_out }
    back_exit { rotate.y to=-90, duration=0.5, easing=cubic_in_out }
    back_enter { rotate.y from=90, to=0, duration=0.5, easing=cubic_in_out }
}

View page page_transition=cube {
    Label title text="Settings"
}
```

- With `pivot_page=0.5x0.5`, `pivot_depth=0.5` turns two pages as two faces of one cube: one turns away to the side as the other comes round.
- Write [`back_side=hidden`](back_side.md) with it: a cube's side face shows its back to a camera in front of the cube.
- It goes with [`pivot_page=`](pivot_page.md), [`pivot_item=`](pivot_item.md), and with no word for the point, when each item turns about its own `pivot=`.

<!-- property pivot_item, step pivot_item -->
On a `page_transition`: the point of its own box that each item turns about with `rotate.x` and `rotate.y`, whatever the box's `pivot=` says. `0.5x1` is the middle of the bottom edge, `0x0.5` the middle of the left edge. Each item then turns as a piece of its own.

```gogo
page_transition domino pivot_item=0.5x1, order=top_down, stagger_by=0.046 {
    forward_enter {
        each page_item {
            rotate.x from=90, to=0, duration=0.88, easing=elastic_out
            and opacity from=0, to=1, duration=0.03
        }
    }
    forward_exit {
        each page_item {
            rotate.x to=90, duration=0.36, easing=cubic_in
        }
    }
    back_exit { }
    back_enter { }
}

View page page_transition=domino {
    Column spacing=8 {
        Label first page_item=true, text="Milk"
        Label second page_item=true, text="Bread"
    }
}
```

- A block takes `pivot_item=` or [`pivot_page=`](pivot_page.md), not both.
- One camera, in front of the page's middle, still sees every item.
- With [`every_other_item=mirrored`](every_other_item.md) the point is on the other side for every second item.

<!-- property pivot_page, step pivot_page -->
On a `page_transition`: the point of the page that its items turn about with `rotate.x` and `rotate.y`. `0x0.5` is the page's left edge, `0.5x0` its top edge. Without it each item turns about its own `pivot=`.

```gogo
page_transition feather pivot_page=0x0.5, stagger_by=0.04 {
    forward_enter {
        each page_item {
            rotate.y from=-48, to=0, duration=0.5, easing=expo_out
            and opacity from=0, to=1, duration=0.1
        }
    }
    forward_exit {
        each page_item {
            rotate.y to=80, duration=0.28, easing=expo_in
        }
    }
    back_exit { }
    back_enter { }
}

View page page_transition=feather {
    Column spacing=8 {
        Label first page_item=true, text="Milk"
        Label second page_item=true, text="Bread"
    }
}
```

The items of a page are seen by one camera, in front of the page's middle, so they turn as one page does.

For a hinge on each item's own box, write [`pivot_item=`](pivot_item.md) in its place.

<!-- property placeholder_text, step placeholder_text -->
The words in an `Input` while it is empty. What is typed is `text=`.

```gogo
Input searchBox placeholder_text="Search brushes…", width=220
```

<!-- property press_tilt, step press_tilt -->
With `press_tilt=true` a box that takes a press leans away under the finger while it is held, as a tile of Windows Phone does: pressed at its right edge, that edge goes back. It lies back flat when the finger lifts.

```gogo
style Tile width=150, height=150, corner_radius=0, press_tilt=true

Button mail .Tile text="Mail"
```

- It plays by itself and moves nothing else on the page. A wide box leans less than a small one.
- `tap_pulse=true` is the swing after a tap. A box may say both.

<!-- property pressed_item, step pressed_item -->
On a `page_transition`: `pressed_item=last` holds the item the person pressed back until every other one has started to leave, as a pressed tile of Windows Phone does. `in_order` when not written: it leaves at its place in the block's `order=`.

```gogo
page_transition rows order=top_down, stagger_by=0.05, pressed_item=last {
    forward_enter { }
    forward_exit {
        each page_item { opacity to=0, duration=0.2 }
    }
    back_exit { }
    back_enter { }
}

View page page_transition=rows {
    Column spacing=8 {
        Button first page_item=true, text="Milk"
        Button second page_item=true, text="Bread"
        Button third page_item=true, text="Eggs"
    }
}
```

- A press on "Milk": "Bread" and "Eggs" fade first, "Milk" after them.
- It holds for `forward_exit` and `back_exit`. After a key no item was pressed, and none is held back.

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

In an anim, `rotate.y` and `rotate.x` turn the box in 3D: `rotate.y` about the line that goes up and down through its pivot, as a door turns, and `rotate.x` about the line that goes across, as a flap does. The side that goes away draws smaller.

```gogo
anim open {
    door.rotate.y from=0, to=70, duration=0.4, easing=cubic_out
}
Panel door 60x90, background=accent, pivot=0x0.5, on:show=play(open)
```

A positive `rotate.y` takes the right side away, a positive `rotate.x` the top.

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
Document code width=fill, height=fill, scroll_past_end=true,
    text="The first line\nThe last line can go up to the top."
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

<!-- property show_under_system_title_bar_macos_linux, step show_under_system_title_bar_macos_linux -->
Whether a `TitleBar` shows on macOS and Linux, where the system draws the window's title bar. Every TitleBar writes it, on its own line.

```gogo
TitleBar bar width=fill, height=36, show_under_system_title_bar_macos_linux=false {
    Label title text="Settings", width=fill
    WindowButton close action=close, text="×"
}
```

| | Windows | macOS and Linux, `true` | macOS and Linux, `false` |
|---|---|---|---|
| The system's title bar | none | drawn | drawn |
| Your `TitleBar` | the window's title bar | a row under the system's | takes no room |
| Your `WindowButton`s | shown | gone | gone |

- `true`: for a bar that holds tabs or tools.
- `false`: for a bar that holds a title and buttons alone: the system's bar shows both already.
- On Windows the word does nothing.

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
On an `each` of an `anim`, and on a `page_transition`: how many seconds later each box starts than the one before it.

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

<!-- property stagger_max_total, step stagger_max_total -->
On a `page_transition`: the longest the last item waits, in seconds. With many items the gap between two shrinks, so a long list is not slower than a short one.

```gogo
page_transition rows stagger_by=0.05, stagger_max_total=0.3 {
    forward_enter {
        each page_item { opacity from=0, to=1, duration=0.2 }
    }
    forward_exit { }
    back_exit { }
    back_enter { }
}

View page page_transition=rows {
    Column spacing=8 {
        Label first page_item=true, text="Milk"
        Label second page_item=true, text="Bread"
    }
}
```

Three items wait 0, 0.05 and 0.1 seconds. Twenty would wait up to 0.95: with `stagger_max_total=0.3` the last one waits 0.3.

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
    stops=[white@0, alpha(blue, 0.5)@0.24, accent@1], height=40, width=100
```

- **`@0.24`** after a color says where it is, from 0 to 1. Write it for all of them, or for none: then they are as far from each other. Two at one place make a hard edge.
- **`/0.5`** says how solid it is. It comes before the `@`. To let a color fade out, end with `alpha(white, 0)`.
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
- `text=rich"…"` reads Markdown's marks: see `Label`, and `Document` for a whole page of Markdown.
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
anim dim { veil.opacity to=0.3, duration=0.4 }
Rectangle veil color=teal, size=120x40, on:show=play(dim)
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

<!-- property translate, step translate, property translate.x, property translate.y, property translate.z -->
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

In an anim, `translate.z` brings the box toward you, in epx: nearer is larger, and further from the middle of what the camera sees. Under zero it goes away. The camera is the one of [`rotate.x` and `rotate.y`](rotate.md): in front of the box's middle, and in a `page_transition` in front of the page's middle.

<!-- property type, step type -->
Which `template` a row takes, where a List or a Tree has one for each sort of row: `type=folder` takes `template TreeItem for_type=folder`.

```gogo
List shelf width=240, height=120 {
    template ListItem for_type=head, $title="" {
        Label words text=$title, font_weight=bold, padding=6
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

<!-- property under_system_title_bar, step under_system_title_bar -->
`under_system_title_bar=` is no word of gogo. Whether a `TitleBar` shows on macOS and Linux is `show_under_system_title_bar_macos_linux=`: `true` where a file said `stays`, `false` where it said `gone`.

```gogo
TitleBar bar width=fill, height=36, show_under_system_title_bar_macos_linux=false {
    Label title text="Settings", width=fill
    WindowButton close action=close, text="×"
}
```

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

<!-- property wait_for_completion, step wait_for_completion -->
On `forward_exit` and `back_exit` of a `page_transition`. `true`: the other page comes in once this one is gone. Without it both move at the same time.

```gogo
page_transition fade {
    forward_enter { opacity from=0, to=1, duration=0.2 }
    forward_exit wait_for_completion=true {
        opacity to=0, duration=0.2
    }
    back_exit wait_for_completion=true {
        opacity to=0, duration=0.2
    }
    back_enter { opacity from=0, to=1, duration=0.2 }
}

View page page_transition=fade {
    Label words text="Settings", halign=center, valign=center
}
```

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

In a `Document` it folds the lines of plain text and code, which go on past its edge without it. Its Markdown always folds.

A Label needs a width to fold at: `width=`, `max_width=`, or `width=fill` in a box that has one. To cut a long text in place of folding it, write `clip_text=end`.

<!-- property zoom, step zoom -->
Makes a box and all in it larger, and lays it out again: letters, room, rows. 1 is the size as written, 0.1 the least, 10 the most. In a box that is zoomed too, the two multiply.

```gogo
Column zoom=1.5, padding=8, spacing=4, background=#202830 {
    Label text="Half as large again", font_size=14
    Button text="OK"
}
```

With `on:zoom=<name>` Ctrl and the mouse's wheel zoom it: your code hears the zoom to take, and writes it (`prop::ZOOM`). To make a box larger and leave the others where they are, take `scale=`.

<!-- question How do I create a button? -->
```gogo
Button okButton text="OK"
```

The type is `Button`, `okButton` is its name. A completed tap on a named
button (or Enter/Space while it has focus) reaches your code as an `Activate`
event, and the handler that event names is the button's own name, `okButton`.
To name the handler yourself:

```gogo
Button okButton text="OK", on:activate=HandleOk
```

<!-- question How do I hear a button in my code? -->
Your program hands gogo each touch and gets back a list of events. An event
says what happened (`Activate`, `Change`, `Edit`, ...), on which node, and
which `on:` action the file wrote for it. `page.handler_name(&ev)` reads
the handler name off an event, as `Some("HandleOk")`, or `None` when the
event names no handler:

- `on:activate=HandleOk` names `HandleOk`.
- With no `on:` line for the event, the name is the node's own
  (`okButton`). A node inside a widget names nothing: the page hears a
  widget through the signals the line that places it wires
  (`on:saved=Save`, below).
- A tap on a Button with `toggle=true` or on a Radio raises a `Change`
  and then an `Activate`. With no `on:change=` line that `Change` names
  no handler: the button's own name hears its press, once a tap.
- `go(...)` and `play(...)` actions are carried out by gogo itself and name
  no handler.

A program that compiles its pages in `build.rs` (`gogo_ui::build_pages`)
also gets one `Handler` enum per page, with a variant for every handler
name in the file, so code that names a handler the file no longer has
stops compiling:

```rust
// Generated for menu.gogo, which holds `Button startButton` and
// `on:activate=QuitPressed`:
//     pub enum Handler { QuitPressed, StartButton }
use ui::menu::Handler;

for ev in events {
    let Some(handler) = page.handler_name(&ev).and_then(Handler::from_name) else { continue };
    match (handler, ev.kind) {
        (Handler::StartButton, EventKind::Activate) => start_game(),
        (Handler::QuitPressed, EventKind::Activate) => quit(),
        _ => {}
    }
}
```

A widget with buttons inside tells the page through its signals. Here
`Prompt ask` puts two buttons on the page, and each raises a signal of
the Prompt:

```gogo
widget Prompt {
    signal kept, dropped
    Column {
        Button keep text="Keep", on:activate=emit(kept)
        Button drop text="Drop", on:activate=emit(dropped)
    }
}

Prompt ask on:kept=KeepChanges, on:dropped=DropChanges
```

The line that places the Prompt names the page's handlers, and the build
writes `Handler::KeepChanges` and `Handler::DropChanges`:

```rust
(Handler::KeepChanges, EventKind::Activate) => keep_changes(),
(Handler::DropChanges, EventKind::Activate) => drop_changes(),
```

<!-- question How do I leave no dead room between buttons? (a menu that lights up as the mouse runs over it) -->
A menu's buttons have room between them. A mouse that runs down the menu
is over that room for a few frames, and no button is lit: the menu reads
as slow. A finger that lands in the room presses nothing.

`touch_margin=` grows the place a button takes the mouse and a finger,
past its rectangle. With half the room between two buttons, the buttons
meet:

```gogo
style MenuButton width=264, height=52, touch_margin=7 {
    when hovered background=#FFFFFF2B
    when held background=#5B8CFF
}

Column menu spacing=14 {
    Button newGame .MenuButton text="New Game"
    Button newApp .MenuButton text="New App"
    Button openExisting .MenuButton text="Open Existing"
}
```

The buttons are still 52 tall and 14 apart, and nothing moves. From 7
above the first button to 7 under the last, the mouse is always over
one of them: the upper half of each gap is the upper button's, the lower
half the lower one's. A press there presses that button.

- One side alone: `touch_margin_top=`, `touch_margin_bottom=`,
  `touch_margin_left=`, `touch_margin_right=`. A side's word wins over
  `touch_margin=`.
- Margins that overlap do no harm: the button whose rectangle is nearer
  takes the place. A margin never takes a place another button draws on.
- A small icon gets a finger's room the same way: `Button close 20x20,
  touch_margin=12` draws 20 wide and takes a finger 44 wide.
- The word goes on a box that takes input, and is 0 or more (G0090).

<!-- question How do I make a button repeat while it's held? (undo, a stepper, a scroll arrow) -->
Hold an undo button down and you expect it to keep undoing: one step at
once, then more, faster and faster. Without help, your code would keep a
clock of its own, ask every frame whether the button is still held, and
count the waits itself.

Write the pace on the Button instead, and hear each repeat with
`on:autorepeat=`:

```gogo
View page {
    Button undo text="Undo", on:press=Step, on:autorepeat=Step,
        autorepeat_after_sec=0.225, autorepeat_per_sec=[5, 30],
        autorepeat_speed_up_sec=0.9
}
```

Read it as a sentence: the finger lands, `Step` runs once (`press`);
0.225 seconds later the repeats start, 5 a second, speeding up to 30 a
second within 0.9 seconds, until the finger lifts.

- `autorepeat_after_sec=` is the wait before the first repeat.
- `autorepeat_per_sec=` is how many repeats come a second. One number keeps
  the pace even. Two, `[from, to]`, speed it up: each wait is shorter than
  the one before by the same step.
- `autorepeat_speed_up_sec=` says how long the speed-up takes. It goes with
  two numbers, and only with two.

A scroll arrow that repeats evenly needs two words:

```gogo
View page {
    Button down text="Down", on:press=ScrollDown, on:autorepeat=ScrollDown,
        autorepeat_after_sec=0.5, autorepeat_per_sec=10
}
```

The repeats are counted on the clock, not by frames: each wait starts when
the repeat before it was due. A frame that comes late sends every repeat it
missed, in order, so 30 a second is 30 a second at any frame rate. None
comes after the press's `release`, and the program keeps asking for frames
while a button repeats.

A half-written repeat does not build. With `autorepeat_per_sec=[10, 30]`
and no `autorepeat_speed_up_sec=`, the page above, saved as `page.gogo`,
says:

```text
page.gogo:2: error G2024: `autorepeat_per_sec=[from, to]` speeds up — say in how many seconds with `autorepeat_speed_up_sec=` (`autorepeat_speed_up_sec=0.9`)
```

You can now build an undo button that speeds up, a number stepper, or a
scroll arrow, with no clock in your code.

<!-- question How do I choose a parent (Column, Row, Layers, Panel)? -->
Four answers cover ~every layout:

| use | you want |
|---|---|
| `Column` | children in a line, top-to-bottom |
| `Row` | children in a line, left-to-right |
| `Layers` | children overlapping (stacked in depth, later = on top) |
| `Panel` | a styled box around one thing — background, corner radius, padding |

`Column` stacks on y, `Row` on x, `Layers` on z — a `Layers` sizes itself to
its biggest child and lets each child place itself (`halign`/`valign`,
`width`/`height`, `margin`). A child with no placement keys takes the whole
space its parent gives it, so a backdrop is just the first layer with a
color — `Rectangle bg color=surface` (the explicit `width=fill,
height=fill` spelling means the same). These four are the vocabulary the
rest of this cookbook speaks.
(A file's ROOT is `View` — see "How do I start a view file?".)

<!-- question How do I start a view file? -->
The root type is `View`: it is the screen, and it comes with the defaults
every view wants (no background, the whole space the host program gives it):

```gogo
View myPageRoot {
    Column menu halign=center, valign=center, spacing=12 {
        Button startButton text="Start"
    }
}
```

Anything you spell wins over the defaults (`View splash background=black`
paints black; `View bar valign=bottom` hugs the bottom instead of filling).
When the root itself IS a styled box — a toast banner, a progress track —
a `Panel` may be the root instead. Like `View` it takes the whole space and
paints nothing until you give it a `background=`.

<!-- question How do I style a button's held look? (pressed feedback) -->
States are answered with `when` inside a style. The state is `held` —
input is down on the control; put the pressed-down look in a
`when held` response:

```gogo
style ActionButton min_height=36, background=charcoal {
    when held background=accent
}

Button okButton .ActionButton text="OK"
```

Pressing the button applies the `when held` properties; releasing restores
the base style. With no `transition` rule, the change is instant.

To time the press and the release (press fast, release relaxed), add
`transition` rules — how a change *feels* is a separate line from what it
*is*:

```gogo
style ActionButton min_height=36, background=charcoal {
    transition any -> held duration=0.05, easing=cubic_out   // finger down
    transition held -> any duration=0.2,  easing=elastic_out // finger up
    when held background=accent
}

Button okButton .ActionButton text="OK"
```

With only the entering rule, leaving mirrors it. (A scale-down squish while
the press is held is just another standing value — `when held scale=0.95`,
next recipe.)

<!-- question How do I shrink (scale) a button while it's pressed? -->
Motion words are standing responses like any other — put the scale next to
the color:

```gogo
style MenuButton width=220, height=48 {
    transition duration=0.08
    when held background=#FFFFFF, scale=0.95
}

Button startButton .MenuButton text="Start"
```

The value holds while the state holds and hands back on release, timed
by the `transition` rules. The vocabulary: `scale=` (uniform — pops from the
center, the WP tilt feel), `scale.x=`/`scale.y=` per axis, `translate.x=`/
`translate.y=` (epx offsets), `rotate=` (degrees).

For choreographed press feedback (bounce, shake, multi-part) point a
transition's `anim=` at an anim instead — but one property gets one writer:
a `when` can't hold a property the transition's anim also drives (build
error G4003).

<!-- question How do I show keyboard/gamepad focus? (game menus) -->
You mostly don't have to: every gogo button shows a focus ring for
key-driven focus out of the box — and ONLY key-driven (D129): a tap moves
focus without showing it, so no ring is left standing after every
touch. To replace the ring with your own look, respond to `focused` — your
response takes the default's place:

```gogo
// controller main menu: the focused entry pops instead of wearing a ring
style MenuEntry min_height=44 {
    transition duration=0.1, easing=cubic_out
    when focused background=alpha(accent, 0.3), scale=1.05
}
Column spacing=8 {
    Button startButton .MenuEntry text="Start"
    Button optionsButton .MenuEntry text="Options"
}
```

When the focused control sits INSIDE the thing that should highlight —
the console settings-row pattern, where left/right drives a slider but
the whole row lights — that's `focus_within` on the container:

```gogo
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
}
```

Both are visible-focus states: a text field (`Input`) is the exception
and indicates on any focus — the caret is coming.

<!-- question How do I make my UI accessible? -->
What gogo does today: buttons, checks, radios and toggles show a focus
ring when focus arrives by key, Tab walks the page and the links in its
texts, Enter presses the link it is on, the arrow keys step a focused Slider, and `when focused` / `when focus_within` restyle both
(previous recipe). On Windows and macOS a screen reader reads a TurboDot
program's pages and uses them.

A control is named by its words, or by the Label right before it: the slider
below is "Music volume". Write `accessibility_name=` where there are none, on
a button with a picture alone:

```gogo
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
    Panel muteRow .SettingsRow {
        Row spacing=12 {
            Label text="Mute effects", width=fill
            Toggle muteToggle
        }
    }
    Button undo 44x44, text="↶", accessibility_name="Undo"
}
```

An Image whose SVG says what it shows, with `aria-label` on its
`<svg>`, is named by those words. `accessibility_name=""` on the Image
keeps an icon unsaid beside words that say the same.

Print `program.access_outline()` to see what a reader gets.

A reader says what the keyboard is on. For what comes elsewhere on the page,
such as an answer in a chat, have it said: `host.platform.announce(&words)`.
`gogo_ui::markdown::markdown_words` takes the marks out of a Markdown text.
Announce what is finished: a text that still arrives would be said again and
again.

Two more things are yours for now. Keep every control a finger must hit at
least 44 epx on a side. And when you replace the focus default (`when
focused ...`), keep the look clearly distinct from resting.

<!-- question How do I change a button's text color (foreground)? -->
Text color is `font_color=` — the text half of `background=`. It pairs with
`font_size`, works statically and in `when` responses, and round-trips with
the theme the same way `background` does:

```gogo
style MenuButton width=220, height=48 {
    when held background=#FFFFFF, font_color=#000000
}

Button startButton .MenuButton text="Start"
```

WPF's `Foreground` and CSS's `color` both land here. Gogo's `color=` is
only the color of nodes that own one (a `Rectangle`'s or `Circle`'s fill, an
`Arc`'s stroke, a `Slider`'s filled part) — on anything else it's an error
that points you to `font_color=`/`background=`/`opacity=`.

<!-- question How do I style a toggled (selected) button? -->
`held` is the momentary state while a finger is down; `selected` persists while a
`toggle=true` button is on. A selection look belongs in `selected`, so it doesn't
inherit the press choreography:

```gogo
style GalleryItem background=charcoal {
    transition any -> selected duration=0.1, easing=cubic_out
    when held background=#FFFFFF22         // momentary flash while the press is held
    when selected background=accent        // persists while toggled on
}

Button paintRow .GalleryItem toggle=true, text="paint"
```

<!-- question How do I make one button style differently on press? -->
`when` responses work directly on a node, same form as in a style:

```gogo
style GalleryItem background=charcoal {
    when held background=accent
}

Button shareRow .GalleryItem text="Share"
Button dangerRow .GalleryItem text="Delete" {
    when held background=danger
}
```

Merge order, the later one wins: style base → node properties → style when →
node when override. A `when` beats a plain property while its state holds, so
a property on the node never switches a style's response off.

<!-- question How do I style multiple buttons the same way? -->
Define a style once, apply it with `.StyleName`:

```gogo
$plate = #34495E

style ToolButton min_height=36, tap_pulse=true, background=$plate

Button paintButton  .ToolButton text="Paint"
Button smudgeButton .ToolButton text="Smudge"
Button undoButton   .ToolButton text="Undo"
```

`$plate` is a value with a name: give it another color at the top, and every
line that says `$plate` follows (see "How do I define theme colors and use
them?").

Local properties override the style, so exceptions stay one-liners:

```gogo
$plate = #34495E

style ToolButton min_height=36, tap_pulse=true, background=$plate

Button undoButton .ToolButton text="Undo"
Button bigButton  .ToolButton text="Huge", min_height=72
```

Styles usually live in a shared file, pulled in with `uses`:

```gogo
uses "styles/theme.gogo"
```

The path starts at the folder of the file that writes the line.

(If you guess `style=ToolButton` instead, the compiler refuses it: `style=`
is not a property (G2001). The spelling is `.ToolButton`.)

<!-- question How do I style a control I build in code? -->
In gogo, code does not create controls. The file declares every node and
styles it with `.StyleName` like any other; code decides how many there
are and what they show. For "one button per item my code has", that is a
`repeat` (see "How do I show a list of items"):

```gogo
style ToolButton min_height=36, tap_pulse=true, background=charcoal

Row tools spacing=8 {
    repeat toolButtons by $item.id {
        empty { }
        Button .ToolButton text=$item.title
    }
}
```

For a control that is only sometimes there, declare it with
`visibility=gone` and show it from code (`Runtime::set_visible`).

<!-- question How do I style multiple buttons the same way, with animation? -->
Put the responses and their timing in the shared style — every button using
the style gets the same behavior:

```gogo
// styles/theme.gogo
$plate = #34495E

style ToolButton min_height=36, background=$plate {
    transition any -> held duration=0.05, easing=cubic_out
    transition held -> any duration=0.2,  easing=elastic_out
    when held     background=accent
    when disabled opacity=0.4
}
```

```gogo
// toolbar.gogo
uses "styles/theme.gogo"

Row spacing=10 {
    Button paintButton  .ToolButton text="Paint"
    Button smudgeButton .ToolButton text="Smudge"
    Button undoButton   .ToolButton text="Undo"
}
```

Edit the style's timing, save, and every button updates live.

<!-- question How do I define theme colors and use them? -->
Give a value a name at the top of the file, `$name = value`, and write the
name wherever the value goes. A color can have one, and so can a size or a
text:

```gogo
$brand = #E51400        // #RRGGBB
$shade = #000000AA      // #RRGGBBAA: the last two digits say how solid it is
$gap = 12
$greeting = "Hello"

Column width=fill, spacing=$gap, padding=$gap, background=$shade {
    Label title text=$greeting, font_color=$brand, font_size=20
    Rectangle line width=fill, height=2, color=$brand
}
```

- **Change it once**: each line that says `$brand` follows.
- **A dark look**: `theme dark { $brand = #FF8A70 }` gives it another color
  while the page is dark.
- **For several pages**, write the values in a file of their own, and
  `uses "styles/theme.gogo"` at the top of each page.
- A typo like `$brnad` is a build error with a suggestion.

Code that draws with a theme color (a GPU outline, a chart) reads it by
name, following the dark/light variant:

```rust
let brand: Option<Color_Straight_Srgb_4xU8_RGBA> = rt.theme_color(&page, Theme::Brand); // the page's generated `enum Theme`
```

(You don't have to start from hex: named colors — `red`, `accent`,
`surface`, ... — are ready to use in any color position; next recipe.)

<!-- question How do I use named colors — and get dark mode for free? -->
Gogo ships a built-in palette: bare color names, legal in any color-typed
position (the way `fill`/`hug` work on `width=`).

```gogo
style DeleteButton {
    when held background=danger       // semantic token — reads as intent
}
Panel card background=surface {      // flips with dark mode
    Label hint text="3 items", font_color=text_muted
}
Rectangle stripe color=teal           // literal — same in every mode
Rectangle scrim  color=alpha(black, 0.5)      // any color goes in alpha(…): its final alpha
```

Three kinds of names:

- **Literals** — `red orange yellow green teal blue indigo purple pink
  brown` plus the neutral ramp `smoke silver gray charcoal` and
  `transparent`. Softened, readable defaults (not CSS's neon).
  `black`/`white` are exact `#000`/`#FFF`, reserved for testing — leave
  them alone.
- **Semantic tokens** — `accent on_accent danger warning success info`.
  Aliases into the literals, resolved at theme time: remap
  `theme { accent = purple }` once and every widget follows. Code can change
  `accent` while the app runs (`host.nav.set_accent(color)`).
- **Mode tokens** — `surface panel border text text_muted`. These carry
  light *and* dark values; `Runtime::set_theme_variant(&page, "dark")` flips
  them all (the well-known variant name), no theme file needed.

Overrides go inside theme blocks, no `$` prefix — and your values always
win. Override one literal and the semantic tokens pointing at it follow:

```gogo
theme {
    red = #E51400         // WP-red everywhere, danger included
}
theme dark {
    surface = #141414     // beats the built-in dark surface
}
```

<!-- question How do I make a reusable component? -->
Declare a `widget`. `$name=default` on the declaration line is a parameter;
reference it inside the body:

```gogo
widget LabeledSlider $label="", $min=0, $max=100, $value=0 {
    signal changed(f64)
    Column spacing=4 {
        Label text=$label
        Slider min=$min, max=$max, value=$value, on:change=emit(changed)
    }
}
```

Instantiate it like a built-in, and name the page's handler for its
signal:

```gogo partial
LabeledSlider sizeSlider     label="Size", min=1, max=300, value=80,
    on:changed=SizeChanged
LabeledSlider hardnessSlider label="Hardness", value=30,
    on:changed=HardnessChanged
```

`signal changed(f64)` is what the widget tells the page, and the Slider
inside raises it when the finger lifts (`on:change=emit(changed)`). A
drag on `sizeSlider` reaches the page once, as
`Handler::SizeChanged(80.0)`, carrying the value. To hear the value while
the finger moves too, raise a second signal from `edit`:
`signal changed(f64), changing(f64)` and `on:edit=emit(changing)`.

<!-- question How do I let a component accept children? -->
Put a `slot` where instance children should go:

```gogo
widget Card {
    Panel padding=12 {
        Column spacing=8 {
            slot
        }
    }
}

Card infoCard {
    Label text="Any children go into the slot"
    Button moreButton text="More"
}
```

<!-- question How do I add named slots to a widget? -->
Name a slot to give a widget several content regions; give the region props
to place and paint it. Instances fill by name with `slot <name> { ... }`;
bare children keep going to the bare (default) slot:

```gogo
widget StatCard {
    Panel corner_radius=6, padding=12 {
        Column spacing=8 {
            slot header height=24, width=fill { Label text="Untitled" }  // default content
            slot                                  // the default slot, as before
            slot footer background=#00000033, corner_radius=3, padding=4  // a region needs no content
        }
    }
}

StatCard runCard {
    slot header { Label text="Run stats", font_size=14 }   // replaces "Untitled"
    Label text="12 strokes"                                // -> default slot
    slot footer { Label text="updated now", font_size=11 }
}
```

- A named slot is a **region**: its line takes placement (`width`/`height`/
  `halign`/`valign`/margins/`WxH`) and the box family (`background`/
  `corner_radius`/`border_*`/`padding`). Content is clipped to it and fills
  it; `padding` pushes content in; the region takes its content's space in a
  stack, so it never collapses.
- Filling replaces that slot's **default content** entirely. Box props stay
  (they belong to the region). Slots declared *inside* another slot's content are
  structure — they survive a fill and draw above it.
- Restyling content is filling: a content word on the widget's own slot line
  (`slot label font_size=12`) errors — bring the node instead
  (`slot label { Label font_size=12 }`). On an instance's fill line a
  word is a build error too (G5004): that line takes the slot's name and
  nothing else.
- Typos are caught where they are written (G5004): a fill for a slot name
  the widget does not have (the message names the nearest slot), one slot
  filled twice, and bare children on a widget without a default slot.

<!-- question How do I show a list of items (repeat)? -->
Declare the shape in gogo; hand the data over from code. `repeat` renders
one template per item, and the `by` key is each item's identity.

```gogo partial
Column spacing=8 {
    Label text="Today"
    repeat tasks by $item.id {
        empty { Label text="Nothing due today" }
        TaskRow title=$item.title, done=$item.done
    }
}
```

An item is a record of named fields. Here `host.rt` is the page's
`Runtime` and `tasks` is the repeat's node (`page.find("tasks")`):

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

- Assignment IS the change event: re-assign and gogo reconciles by key —
  an item keeps its row as long as its key stays: unchanged data leaves
  the row untouched, changed data is written onto the same row, so focus
  and states stay with the item (nothing is rebuilt); a removed key's row
  goes back to the pool, order follows the array. Sort or filter app-side
  and just assign the result.
- `$item.field` reads the item's data; `as $task` renames the binding
  (`repeat tasks as $task by $task.id`). Primitive collections key on the
  item itself: `repeat names by $item`.
- `empty { ... }` is the zero-items screen: it shows before the first
  assignment, and `set_items` with no items clears back to it. In a plain
  `repeat` it sits in the repeat's body, and the compiler does not ask for
  one; a `List` must have exactly one, beside its repeat (G9016). Truly
  nothing to show? A literal `empty { }` says so explicitly.
- Buttons inside the template know their row: a handler written there
  carries the row's place first (`Handler::CellPicked(row)`), and for an
  event from inside a row `Runtime::item_key(&page, ev.node)` is the key
  of that row.
- Bad data — a duplicate `id` above all — refuses the WHOLE assignment:
  `set_items` returns an error that says why (G9101 to G9103), and the
  list keeps showing the last good items. Fix the data, assign again.
- Selection, keyboard navigation and activation belong to the `List`
  control (next recipe) — a plain `repeat` in a `Column`/`Scroll` is pure
  rendering.

<!-- question How do I make a selectable list (List)? -->
Put the repeat inside a `List` instead of a `Column`, and root each row in
a `ListItem` — the selectable/focusable/tappable unit (required, D121).
The chosen row's `ListItem` holds the universal `selected` (style it THERE),
the keyboard cursor is the `focused` state, `when held` gives WP press
feedback, and tapping a row reports `Activate` on that row. The List scrolls
itself — no `Scroll` wrapper, ever. A bare list already shows selection,
the cursor and press feedback (a selection fill and its echoes, D122);
styles like the ones below replace those defaults per state.

```gogo
style TaskLook padding=8 {
    when selected background=accent
    when held opacity=0.7
}
List picker select=many, spacing=2 {
    Label text="Today"
    empty { Label text="Nothing due today" }
    repeat tasks by $item.id {
        ListItem .TaskLook { Label text=$item.title }
    }
}
```

The data is handed over exactly as before (`set_items`). In a page of
TurboDot, `List picker on:activate=Open` gives `Handler::Open(key)`, the
key of the row's item. A host that reads gogo's events itself asks the
row for it:

```rust
    // A tap on a row: `Change` when the selection changed, then
    // `Activate`, both on the row. Its key says which item it was.
    let first_row: NodeId = host.rt.items(&host.page, tasks)[0];
    for ev in host.tap(first_row, 1.0) {
        match ev.kind {
            EventKind::Change(_) | EventKind::Activate => assert_eq!(host.rt.item_key(&host.page, ev.node), Some(&ItemKey::Int(1))),
            _ => {}
        }
    }
    assert_eq!(host.rt.selected_keys(&host.page, picker), vec![ItemKey::Int(1)]);

    // Code writes the selection too: a list of keys, empty to clear.
    host.rt.set_selected(&host.page, picker, &[ItemKey::Int(2)]).expect("key 2 is a row");
    assert_eq!(host.rt.selected_keys(&host.page, picker), vec![ItemKey::Int(2)]);
```

- `select=one` (default) — the selection is one key or none; tapping selects,
  tapping the selected item again does NOT deselect (radio doctrine).
  `select=many` — taps toggle; a mouse picks one row with a plain click,
  flips one with Ctrl and picks a range with Shift. `select=off` — no selection at all, items
  just focus and activate (menus).
- Selecting keys whose items haven't loaded yet is fine — they sit
  **inert** and light up when the data arrives (select-then-load).
- The body is statics plus exactly ONE repeat, and each row template is
  ONE `ListItem` root — a drawn box like `Panel` (`background=`,
  `padding=`); multi-part rows lay out with a `Row`/`Column` inside it.
  A `when selected` on a node INSIDE the row never fires — the List drives
  the root (linted, G9014).
- The List's box is its VIEWPORT: unplaced, it expands to the space its
  parent offers and the rows scroll inside (statics scroll along, the
  cursor stays in view); `height=` pins it. Fixed content — statics and
  the `empty` text — counts into the minimum (D127), so a bare list shows
  its header and "none yet" line even in a HUG parent (a centered menu
  `Column`, a scrolling page) — but the ROWS starve there: provable cases
  warn at build time (G9015); the rest give no warning, and a host can ask
  `gogo_ui::layout::starved` which Lists got no room for a row. Fixes:
  `height=<epx>`,
  or `height=hug` to size to the items (a bare hug never scrolls —
  content past the screen overflows). `height=hug, max_height=400` is the
  full centered-menu arc: the block grows with the items until the cap,
  then the list scrolls.

<!-- question How do I show tabs? -->
Write a `Tabs`, with its tabs in a `layout` block: `Tab` lines for the
tabs that are always there, and a `repeat` for the ones that come from
data. One tab is always picked; a tap, the arrows with Enter, and
Ctrl+Tab pick another, and the strip pans when the tabs do not fit.

```gogo
Tabs tabs width=fill, height=hug, on:change=TabPicked, on:close=TabClosed, on:reorder=TabMoved {
    template Tab $title="" {
        Row spacing=8, padding=8 {
            Label title text=$title
            Button close text="x", on:activate=TabClosed
        }
        when selected background=#2C2F38
    }
    layout Row spacing=2 {
        Tab all padding=8 {
            Label text="All notes"
            when selected background=#2C2F38
        }
        repeat notes by $item.id {
            Tab note title=$item.title
        }
    }
}
```

`template Tab` is the body of every `Tab` line that writes none: here
the notes' tabs, each with its title and a close button. "All notes"
writes its own body, with no button. `when selected` says how the
picked tab looks.

The build writes an enum of the tabs, named from the Tabs' name (`Tabs
tabs` gives `Tab`): `Tab::All` for the tab written out, and
`Tab::Note(key)` for a note's, with the key its `repeat` gives the row
(`by $item.id`). Every handler of the Tabs, and of a line inside a tab,
gets the tab first. `Handler::TabPicked(tab)`, from a tap or Ctrl+Tab, comes
with the tab picked already: the page shows what belongs to it (`show_tabs`,
below). The others:

```rust
                // A tab's own button, Ctrl+W, the mouse's middle button.
                // No tab closes by itself: the page takes the note out
                // of its list, and the tab before it is picked.
                Handler::TabClosed(Tab::Note(ItemKey::Int(id))) => {
                    self.open.retain(|(open, _)| *open != id);
                    // The tab's page goes with it: its `left`, then freed.
                    host.nav.close_child_page(NAMES.content, id);
                    self.show_tabs(host);
                }
                // "All notes" stays.
                Handler::TabClosed(_) => {}
                // A tab was dragged: the strip's order is the page's list.
                Handler::TabMoved(Tab::Note(ItemKey::Int(id)), place) => {
                    if let Some(from) = self.open.iter().position(|(open, _)| *open == id) {
                        let note: (i64, String) = self.open.remove(from);
                        self.open.insert(place, note);
                        self.show_tabs(host);
                    }
                }
                Handler::TabMoved(..) => {}
                Handler::SidePicked(side) => self.side = side,
```

No tab closes by itself. `TabClosed` is a request, from the tab's own
button, from Ctrl+W, or from the mouse's middle button; the page takes
the note out of its list and hands the strip its tabs again. The tab
before the closed one is picked then, with no event, so the page reads
the picked tab when it shows what belongs to it:

```rust
        pub fn show_tabs(&self, host: &mut Host<AppState>) {
            let items: Vec<Item> = self.open.iter().map(|(id, title)| Item::Record(vec![("id".to_string(), ItemValue::Int(*id)), ("title".to_string(), ItemValue::Str(title.clone()))])).collect();
            host.ui.set_items(NAMES.notes, &items).expect("an id and a title a note");
            let body: String = match host.ui.picked_tab(NAMES.tabs) {
                Some(Tab::Note(ItemKey::Int(id))) => self.open.iter().find(|(open, _)| *open == id).map_or(String::new(), |(_, title)| format!("Note: {title}")),
                _ => format!("{} notes are open.", self.open.len()),
            };
            host.ui.set_text(NAMES.body, &body);
            self.show_picked_tabs_page(host);
        }
```

- **Tabs down a side** are `layout Column`. The tour's page has both
  (`examples/tour/ui/tabs_page.gogo`); its side tabs are `Tabs side`,
  whose enum is `SideTab`.
- **What a tab shows under the strip** is the page's own: a `Label`
  here, and a whole page a tab in a box under it: the next recipe.
- **Pick a tab from code** with `host.ui.pick_tab(NAMES.tabs,
  &Tab::All)`. It raises no event.
- **Tabs that overlap**, as a browser's do: `layout Row spacing=-10`.
  The picked tab lies over its neighbours.
- **Tabs the user drags to another place** are `on:reorder=TabMoved`: the
  handler above gets the tab and its new place, and moves the note in its
  list. Without the line no tab drags.
- **A strip that turns into side tabs** on a wide window: a `when` that
  writes `tabs.layout = Column`, and a `template Tab for_layout=Column`
  for how a side tab looks (see "List", `template`, in the reference).

<!-- question How do I show a page a tab, and keep each as it was left? -->
A tab's content is often a page of its own: its own `.gogo` file, its
own struct, its own handlers. Set into one box with `set_child_page`,
each pick would free the page that showed and make the next from its
start: the note half typed in the tab the user just left is gone.

Write ONE `ChildPage` box beside the `Tabs`, with no `page=`, and show
the picked tab's page in it with `show_child_page`. The box keeps a
page a tab, each under a key, and shows one:

```gogo
Column width=fill, height=fill {
    Tabs tabs width=fill, height=hug, on:change=TabPicked, on:close=TabClosed {
        layout Row spacing=2 {
            Tab all padding=8 { Label text="All notes" }
            repeat notes by $item.id {
                Tab note padding=8 { Label text=$item.title }
            }
        }
    }
    // The picked tab's page.
    ChildPage content width=fill, height=fill
}
```

```rust
        fn show_picked_tabs_page(&self, host: &mut Host<AppState>) {
            match host.ui.picked_tab(NAMES.tabs) {
                Some(Tab::Note(key)) => {
                    let title: String = self.open.iter().find(|(id, _)| ItemKey::Int(*id) == key).map_or(String::new(), |(_, title)| title.clone());
                    // The closure runs only when the box keeps no page
                    // under this key yet.
                    host.nav.show_child_page(NAMES.content, key, move || NotePage::new(title));
                }
                _ => host.nav.show_child_page(NAMES.content, "all", || OverviewPage),
            }
        }
```

The key is the tab's own: a note's tab hands the key of its row, the
tab written out a word of the page's choice. `show_child_page` shows
the page the box keeps under that key. The closure makes the page, and
runs only when the box keeps none under the key yet.

The page of the tab that showed before stays kept, **asleep**:

- It is as it was left when its tab is picked again: what was typed
  in its field, where its `Scroll` was, its own child pages.
- It costs no frame: it is not laid out and not drawn, and gets no
  `frame`, no `needs_frames`, no `after_layout`, no touch and no key.
- It hears `covered` as it goes asleep, and `show` when it is picked
  again. `show` is where it writes what the program's state got while
  it slept. A field of it lets go of the caret first (the field keeps
  its text): no page out of sight is typed into.
- It still hears what every live page hears: `paused`, `quitting`,
  `focus_lost`, `memory_low`, `language_changed`.
- **Work that goes on while a tab is hidden** (a download, a session
  with a tool that answers later) belongs in the program's state
  (`App::frame`), not in the tab's page: the page asleep gets no call,
  and writes what the state holds when it shows again.

When a tab closes, its page goes with it (its `left`, then freed):
`host.nav.close_child_page(NAMES.content, id)`, in the handler of
`on:close=` above.

**When memory is short** (`Program::memory_low`, which a phone's OS
raises) TurboDot frees every page asleep, after its `left`. Its tab
stays, and the next pick makes the page again with the closure. A page
that should come back as it was writes `Restorable`, as a page that
comes back after the phone ended the program does, and the program
lists it once at its start (`program.restorable::<NotePage, _>()`).
TurboDot then saves the page before it frees it and makes it again
from that:

```rust
    impl Restorable<AppState> for NotePage {
        type Saved = NoteSaved;

        fn save(&self, host: &SaveHost<AppState>) -> NoteSaved {
            NoteSaved { title: self.title.clone(), draft: host.ui.text_of(NOTE.draft).unwrap_or("").to_string() }
        }

        fn restore(saved: NoteSaved, _app: &mut AppState) -> Option<NotePage> {
            Some(NotePage { title: saved.title, draft_at_restore: Some(saved.draft) })
        }
    }
```

`set_child_page` and `remove_child_page` still mean "one page in the
box": each frees every page the box keeps.

<!-- question How do I show a tree? -->
Write a `Tree`: a List whose rows sit at levels. Each row says how deep
it sits with `level=`, and a row that does not open says `leaf=true`.
A tap on a folder shows the rows that belong to it, and a second one
folds them away.

```gogo
Tree files width=fill, height=fill, indent=18, on:activate=FilePressed, on:open=FolderOpened {
    template TreeItem $title="" {
        Row spacing=6, padding=6 {
            Label arrow text=">", width=14
            Label title text=$title
        }
        when opened arrow.text="v"
        when leaf arrow.visibility=space_only
        when selected background=#2C2F38
    }
    empty { Label text="No files" }
    repeat rows by $item.path {
        TreeItem level=$item.level, leaf=$item.is_file, title=$item.title
    }
}
```

`template TreeItem` is the body of every row. A `when` in it answers the
row's state: a word with a name (`arrow.text`) is that part's, and a
word with none (`background=`) is the whole row's, from the Tree's left
edge to its right one. The arrow is a Label of
its own: `when opened` turns it for a row that is open, and `when leaf`
hides it for a row that does not open, keeping its room so a file's
title starts where a folder's does. `indent=18` moves a row's content
in 18 epx for each level; the row's own box stays as wide as the Tree.

The page hands the rows as ONE list, in the order they show with every
folder open: a folder, then what it holds. The Tree shows the ones
whose folders are open:

```rust
    fn row(path: &str, is_folder: bool) -> Item {
        let title: &str = path.rsplit('/').next().unwrap_or(path);
        Item::Record(vec![
            ("path".to_string(), ItemValue::Str(path.to_string())),
            ("title".to_string(), ItemValue::Str(title.to_string())),
            ("level".to_string(), ItemValue::Int(path.matches('/').count() as i64)),
            // A file is a leaf: it does not open, and shows no arrow.
            ("is_file".to_string(), ItemValue::Bool(!is_folder)),
        ])
    }
```

```rust
        fn show_files(&self, host: &mut Host<AppState>) {
            let mut items: Vec<Item> = Vec::new();
            for (path, is_folder) in FILES {
                items.push(row(path, *is_folder));
                if *path == "assets" && self.is_assets_read {
                    items.extend(ASSETS.iter().map(|file| row(file, false)));
                }
            }
            host.ui.set_items(NAMES.rows, &items).expect("a path, a title, a level and a leaf mark a row");
        }
```

Every handler of the Tree gets the row's key first, the value `by`
names (here the file's path), so the page never asks which row a
number is:

```rust
            match event.handler {
                // A folder opened that the page has not read: its files
                // go among the rows, after it. The folder is open
                // already, so they show at once.
                Handler::FolderOpened(ItemKey::Str(path), true) if path == "assets" && !self.is_assets_read => {
                    self.is_assets_read = true;
                    self.show_files(host);
                }
                // Any other folder, and a folder closed: the Tree has
                // shown or folded away its rows already.
                Handler::FolderOpened(..) => {}
                // A tap or Enter on any row, with the row's key.
                Handler::FilePressed(ItemKey::Str(path)) => {
                    host.ui.set_text(NAMES.picked, &path);
                    self.pressed = Some(path);
                }
                Handler::FilePressed(_) => {}
                // Picked in a row's menu, with the key of the row that was
                // clicked, whichever is picked.
                Handler::CopyPath(ItemKey::Str(path)) => host.platform.copy_text(&path),
                Handler::CopyPath(_) => {}
                Handler::CloseFolders(_) => host.ui.set_opened_keys(NAMES.files, &[]),
            }
```

- **The last two** are what a right click on a row offers: see "How do I
  open a menu with a right click?".
- **A folder read when it is first opened** is a row with no rows after
  it yet. Opening it raises `on:open=` with `true`; the page reads the
  folder and hands the rows again. The folder is open already, and the
  rows that were open stay open: the Tree keeps them by key.
- **Open a row from code** with `host.ui.set_opened(NAMES.files,
  &ItemKey::from("src"), true)`. It raises no event.
- **Keep the open folders for the next start**: save
  `host.ui.opened_keys(NAMES.files).to_vec()`, and hand it back with
  `host.ui.set_opened_keys(NAMES.files, &keys)`.
- **The keyboard**: Up and Down walk the rows that show, Right opens a
  folder and then goes inside, Left closes it and then goes to the
  folder it is in, Enter presses.
- **A tree the file knows** (a settings tree) needs no code: write its
  rows out as `TreeItem` lines in the Tree's body, each with a name
  and its `level=` (`TreeItem fonts level=1, leaf=true,
  title="Fonts"`). A row's name is its key.
- The tour's page is `examples/tour/ui/tree_page.gogo`, its code the
  module `tree` of `examples/tour/src/lib.rs`.

<!-- question How do I show thousands of rows? -->
Say how tall a row is with `row_height=`, on the List or the Tree. It
then makes rows only for the items in view, some thirty for a screen,
however many items the code hands it:

```gogo
List log width=fill, height=fill, row_height=24, on:activate=LinePressed {
    template ListItem $text="" { Label text=$text }
    empty { Label text="Nothing yet" }
    repeat lines by $item.id {
        ListItem text=$item.text
    }
}
```

Nothing changes in the code: `set_items` takes all the items, and the
handler gets the pressed one's key.

When some rows are taller, give each kind of row a name and a template
of its own. Here an item whose `type` is `markdown` has a second line
under its title, and every other item is a plain row:

```gogo
Tree files width=fill, height=fill, row_height=24, on:activate=FilePressed {
    template TreeItem for_type=markdown, row_height=44, $title="", $about="" {
        Column padding_left=6 {
            Label text=$title
            Label text=$about, font_size=12
        }
    }
    template TreeItem $title="" {
        Label text=$title, padding_left=6
    }
    empty { Label text="No files" }
    repeat rows by $item.path {
        TreeItem type=$item.type, level=$item.level, leaf=$item.is_file, title=$item.title, about=$item.about
    }
}
```

- **Bring an item into view** with `host.ui.scroll_to_key(NAMES.files,
  &ItemKey::from("docs/spec.md"))`.
- **Keep the same rows in view while items change.** A file deleted above
  them, or a row that grows, moves every row under it. Ask for the first
  row in view before the change, `host.ui.row_at_top(NAMES.files)`, and
  hand it back after it with `host.ui.set_row_at_top(NAMES.files, &at)`.
  Saved with your settings, it puts the list back at the next start: it
  names an item, where `scroll_of` is a distance.
- **Keep what a person changes in the item.** A row that leaves the view
  is used for another item, so a `Check` takes its side from a field
  (`selected=$item.is_done`), and the handler of its `on:change=` writes
  the field and hands that item again (`set_item`, in the next recipe). A control with no such field is a
  build warning.
- **Some hundred rows need none of this.** A List with no `row_height=`
  makes them all, takes rows of any height, and keeps what is typed into
  them.

<!-- question How do I show a progress bar in each row? -->
Give gogo's own `ProgressBar` the item's number:

```gogo
View downloadsPage {
    List downloads width=fill, height=fill, select=off {
        empty { Label none text="No downloads" }
        repeat rows by $item.file {
            ListItem {
                Column padding=6, spacing=6 {
                    Label title text=$item.file
                    ProgressBar bar value=$item.percent, width=fill
                }
            }
        }
    }
}
```

The page hands the rows once. When one download moves on, it hands that
ONE item again:

```rust
                Handler::More => {
                    self.song_percent = (self.song_percent + 25).min(100);
                    host.ui.set_item(NAMES.rows, &download("song.mp3", self.song_percent)).expect("a file and a percent");
                }
```

- **`set_item` finds the row by the item's key**, the field `by` names
  (`file` here), and writes that row alone. It returns `Ok(false)` when
  no item has that key: new items and deleted ones take `set_items`.
- **The bar glides to a new value of its own item**, as its `transition`
  says. A row that is used for another item shows that item's bar at
  once.
- The tour's page is `examples/tour/ui/downloads_page.gogo`, its code
  the module `downloads` of `examples/tour/src/lib.rs`.

<!-- question How do I build a slider or a knob of my own? -->
When input must become a VALUE, give a widget a `behavior` line: the
behavior turns the finger into `$value`, and slots the value drives show
it. For a slider shape the stock behavior does it all:

```gogo
widget Fader $value=0, $min=0, $max=100, $step=0 {
    behavior slider by $value in $min..$max, step=$step   // the stock slider behavior
    // `held` IS the drag state — the runtime's gesture tracking maintains
    // it (D181); a behavior never writes a state
    state_builtin hovered, focused, disabled, held
    signal value_changed(f64), drag_started, drag_ended
    transition duration=0.12, easing=cubic_out  // an unstyled Fader still glides

    // The behavior's events are the root's: they raise the signals.
    Layers on:change=emit(value_changed), on:press=emit(drag_started),
        on:release=emit(drag_ended) {
        slot track width=fill, height=24, background=charcoal {
            slot progress automatic=length by $value in $min..$max { Rectangle color=accent }
        }
        slot label { Label text=$value }  // updates as it drags
        slot thumb automatic=position by $value in $min..$max { Circle width=20, height=fill, color=white }
    }
}

Column width=fill, spacing=10 {
    Fader gain value=25, width=fill, on:value_changed=GainChanged,
        on:drag_started=GainGrabbed, on:drag_ended=GainLetGo
    Fader vol  value=50, width=fill, on:value_changed=VolumeChanged {
        when held opacity=0.85
    }
}
```

The page hears a Fader through the signals its line wires:
`Handler::GainChanged(f64)` once per release that changed the value,
`GainGrabbed` as a drag begins, and `GainLetGo` after it ends, a
cancelled drag included. A signal no line wires (the second Fader's drag
ends) goes nowhere.

Every automatic coupling is fully spelled — the kind (config in its
parens for the radial kinds), the driver after `by`, the range after
`in`. The forms at a glance:

```gogo
slot fill  automatic=length by $value in $min..$max
slot thumb automatic=position by $value in $min..$max
slot mark  automatic=presence by selected
slot wedge automatic=arc(from=-135, sweep=270) by $value in $min..$max
slot dot   automatic=angle(from=-135, sweep=270) by $value in $min..$max
```

A switch is the other stock behavior — `behavior toggle by $value in
$min..$max` over a `slot track` holding a `slot thumb`: a tap glides to
the other end, a drag settles nearest, Enter/Space flip. Its thumb stands
at the right when it is on; with `automatic=position by $value in
$max..$min` at the left, as in gogo's own `OnOffSwitch`.

A shape neither fits (a knob, a vertical fader) is a behavior of your own:
a Rust type implementing `gogo_ui::Behavior` that only ever sees values —
the value triad and the slots as widget-local rects — and writes only
the value. The runtime keeps everything else (`held`, `press`/`release`,
`edit`/`change`, restore on cancel, the glide):

```rust
/// A vertical fader: the value follows y over the track, bottom = min.
#[derive(Default)]
struct VFader;

static VFADER: BehaviorSpec = BehaviorSpec { name: "vfader", slots: &["track"], keys: KEYS_ARROWS, payload: Payload::Number };

impl VFader {
    fn apply(cx: &mut Cx, y: Epx) {
        let track = cx.slot(0); // the spec's slot order
        cx.set_fraction((track.y + track.h - y) / track.h); // snaps to step=, clamps
    }
}

impl Behavior for VFader {
    fn spec(&self) -> &'static BehaviorSpec {
        &VFADER
    }
    fn began(&mut self, cx: &mut Cx, at: PointEpx) -> Claim {
        Self::apply(cx, at.y);
        Claim::Take
    }
    fn moved(&mut self, cx: &mut Cx, at: PointEpx) {
        Self::apply(cx, at.y);
    }
    fn key(&mut self, cx: &mut Cx, action: KeyAction) -> bool {
        match action {
            KeyAction::Increment => cx.set_value(cx.value() + cx.key_step()),
            KeyAction::Decrement => cx.set_value(cx.value() - cx.key_step()),
            _ => return false, // Home/End: not ours
        }
        true
    }
}
```

Two registrations, then the file names it:

```rust
    // The compiler checks the `.gogo` text against the spec (slots, keys).
    let options = CompileOptions { behaviors: &[VFADER], ..CompileOptions::default() };
    let compiled: Compiled = compile_with(VOLUME, &|_| None, options);
    assert!(!has_errors(&compiled.diags), "{:?}", compiled.diags);
    let mut host: Hosted = Hosted::new(compiled.page, 360.0, 640.0);
    // While the program runs, the page's Input finds the behavior by name.
    host.input.register(Box::new(VFader));
```

```gogo partial
widget Vol $value=5, $min=0, $max=10, $step=0 {
    behavior vfader by $value in $min..$max, key_unit=10%
    state_builtin focused, held
    keys home_end                     // the behavior leaves Home/End: yours to claim
    Layers width=40, height=200 { slot track width=fill, height=fill { Rectangle color=charcoal } }
}
```

`began` returns `Claim::Pass` to let a press go on as if there were no
behavior (a knob that turns only from its handle). Dragging writes the
value directly; a tap's settle, a key step or a code write glides through
the `transition` rule. The arrows, Home/End AND the mouse wheel all reach
the behavior as logical actions — a vertical wheel tick is
`Increment`/`Decrement` on the instance under the pointer, no focus
needed. `text=$value` keeps the label current: any property in the body
that reads `$value` follows a drag, a key step and a code write. A shown
number rounds to 0.1 by default; `round($value, 1)` picks another step. The
position thumb takes its width from its content — give the Circle a real
width (`width=20`), not `width=fill`.

<!-- question How do I restyle a widget's parts (slots)? -->
Point a style at the widget with `for=` (always the first property) — slot
paths and state names are then checked as you type:

```gogo partial
style ThinFader for=Fader, slot.track.height=4, slot.thumb.size=8 {
    when held    slot.thumb.scale=1.2
    when focused slot.track.background=accent
}

Fader vol .ThinFader value=50
Fader gain slot.track.corner_radius=3, value=25   // one-off: no style needed
```

- Typos die at the declaration: `slot.thmb` lists the real slots,
  `when hovred` lists the real states, and a driven property
  (`slot.thumb.halign`) errors — the value moves it, you style its look.
- Slot responses in `when` take the motion words (`scale`, `translate.x`,
  `rotate`), `opacity`, `background` and `border_color`. The rest of the box
  family (`corner_radius`, `border_thickness`) is the region's base look: it
  goes on the style line, and in a `when` it is an error (G3002).
- A plain style (no `for=`) may respond to `held` too — it's checked
  where you apply it, and works on any press surface (buttons, `ListItem`
  rows, sliders, widgets declaring `state_builtin held`).

<!-- question How do I restyle the built-in Slider? -->
The built-in `Slider` draws its own parts: a `track`, the `fill` that
grows with the value, and a `thumb`. A `for=Slider` style (or a slot path
on the instance line) can restyle three things today: the track's color,
the track's corners, and the fill's color.

```gogo
$track = #34495E

style ThinSlider for=Slider, slot.track.corner_radius=0, slot.track.background=$track,
    slot.fill.background=accent

Slider volume .ThinSlider value=50, min=0, max=100, step=5
Slider gain slot.track.background=$track, value=25   // one-off: no style needed
```

Any other slot word on a built-in Slider is a build error that lists those
three (G3002). To give every slider in the app the look, name the style in
a theme entry:

```gogo
style ThinSlider for=Slider, slot.track.corner_radius=0
theme {
    Slider .ThinSlider    // every Slider: this look
}
Slider plain value=1
```

A slider that needs more (its own thumb, a label that follows the value,
another shape) is a widget with `behavior slider`: see "How do I build a
slider or a knob of my own?". Its slots are yours to draw and to restyle.

<!-- question How do I animate a panel entrance (choreography)? -->
For anything beyond A→B state changes, declare a named `anim`. An anim is a
chain of steps — every line says when it runs: `and` joins the previous
step (they run together), `then` starts after it. Each line targets
`nodeName.property.path`; `duration_each=` on the header is every step's
default (per-step by NAME — it is never the anim's total):

```gogo partial
anim appear duration_each=0.5, easing=cubic_out {
    listBrush.translate.x from=-60, to=0
    and panelMiddle.opacity from=0, to=1, duration=0.3   // its own wins
    and imgArrow.translate.x {
        key t=0,   v=14, jump=true
        key t=0.8, v=0,  easing=cubic_out
        key t=0.8, v=4,  jump=true        // same t twice = discontinuity
        key t=1.0, v=0                    // easing defaults to linear
    }
    then imgArrow.scale to=1.05, duration=0.08, autoreverse=true
}
```

Motion words (`translate`/`scale`/`rotate`/`opacity`) use a visual-only
channel — layout never moves, containers can't stomp it, and it works on any
node (no restructuring a tree to animate it). An anim line on a size, a
margin or a padding (`card.width to=200`) moves the box itself, and the
box and what is around it are laid out again on every frame of the play;
where only the picture has to move, a motion word does it with no new
layout.

- `from`/`to` is shorthand for two keys. `to=` alone starts from the LIVE
  value when the step begins (interruptible fades); `from=` pins the start,
  and on the first step that moves a property it holds from play start.
- Key `t` is in seconds; a keyframed line's duration **is** its last key's `t`.
- `jump=true` sets the value instantly (no interpolation into that key).
- `then` waits for the whole `and`-cluster before it (longest member,
  autoreverse's way back included); a pause in the chain is its own step
  (`then delay=0.3`), and a signed `offset=` shifts any step but a pause
  (negative overlaps the previous step's tail).
- Crossing dependencies graduate to named `group`s + `after=` (next
  recipe); staggering wearers to `each` blocks ("How do I stagger buttons
  into a menu?").

Play it from code. On a page compiled while the program runs, an anim is
found by its name:

```rust
    // An anim's id on a page compiled while the program runs.
    let appear: StrId = host.page.intern_lookup("appear");
    host.rt.play_id(&host.page, appear, Finish::Nothing); // restarts if already running
```

A build generates an `enum Anim` per page, and the call is then
`rt.play(&page, Anim::Appear, Finish::Nothing)`: a misspelled anim does
not compile.

<!-- question How do I sequence animations across nodes? (dim, then drop) -->
`then` already sequences across nodes — lines keep their dotted targets, so
a chain choreographs several controls. `group` blocks come in when steps
SHARE timing words, or when a step must be referenced by name (`after=` —
the escape hatch for dependencies that cross the `and`/`then` flow):

```gogo partial
anim openMenu {
    group dim { backdrop.opacity to=0.6, duration=0.15 }
    then group drop duration_each=0.25 {          // starts when dim ends
        menu.translate.y from=-40, to=0, easing=back_out
        and menu.opacity from=0, to=1
    }
    group flash after=dim { backdrop.scale to=1.02, duration=0.1 }
}
```

- `then` waits for the previous step's whole cluster; `after=dim` starts
  when THAT group's chain completes, no matter what else runs — a
  referenced step stands alone (no connective; the reference places it).
  To overlap an anchor's tail, shift with `offset=` (`after=dim,
  offset=-0.05`). Unknown names and cycles are build errors — retiming
  `dim` never breaks what follows it.
- `group duration_each=` is each inner step's default (a line's own
  `duration=` wins) — never the group's total; names are opt-in, only
  referenced groups need one.
- `self` works as a target too (`self.scale to=1.05`) — handy for anims
  attached to a style's `transition ... anim=`.
- Inside an `each` block, lines drop the target prefix — the `each` names
  it once for every line (next recipe). `play <anim>` runs a whole other
  anim as one step of the chain.

<!-- question How do I stagger buttons into a menu? (slide, settle, pop) -->
`each` names the wearers (every wearer of a style, in file order), its body is
a step chain every wearer copies, and `stagger_by` shifts each successive
copy:

```gogo
style MenuButton width=220, height=48 {
    transition duration=0.08                  // press in/out feel
    when held background=#FFFFFF22
}

Column menu halign=center, valign=center, spacing=12, on:show=play(appear) {
    Button newGame  .MenuButton text="New Game"
    Button settings .MenuButton text="Settings"
    Button quit     .MenuButton text="Quit"
}

anim appear duration_each=0.2 {
    each .MenuButton stagger_by=0.1 {
        translate.y from=40, to=0, easing=back_out   // settle = overshoot
        and opacity from=0,  to=1
        then scale.x to=1.05, duration=0.08, autoreverse=true   // a little pop
    }
}
```

- `from=` values are asserted and HELD from play start, so the later buttons
  never flash at their final spot while waiting out the stagger.
- `then` means "when the slide-and-fade cluster ends" — retime the slide
  and the pop follows.
- `autoreverse=true` plays the pop out and back (WPF AutoReverse).
- With `stagger_by` > 0 the each's length depends on how many wearers play
  it, so nothing may sequence AFTER the each — keep it the tail of its
  chain.
- More wiggle than `back_out`'s single overshoot? `easing=elastic_out,
  oscillations=2`. Springy words map to the WPF easings: overshoot/settle →
  `back`, a landing with weight → `spring`, wiggle → `elastic`, bouncing → `bounce` (see REFERENCE
  "Easing" for the parameters).

<!-- question How do I play an animation on a state change? -->
A value that simply holds while the state holds needs no anim — write it
in the `when` (`when held scale=0.95`, see the shrink recipe). Reach for
`anim=` when the flip deserves *choreography* — keyframes, overshoot, several
properties on their own clocks. Point a `transition` rule's `anim=` at a
named anim:

```gogo partial
anim pressBounce {
    self.scale {
        key t=0,    v=1.0
        key t=0.1,  v=0.92, easing=cubic_out
        key t=0.25, v=1.0,  easing=back_out
    }
}

style ToolButton background=charcoal {
    transition any -> held duration=0.1,  easing=cubic_out, anim=pressBounce
    transition held -> any duration=0.15, easing=cubic_out
    when held background=accent
}
```

`self` inside a style's anim targets whichever node the style is applied to.

`anim=` runs the choreography; `duration`/`easing` on the same rule time the
state's *plain* responses (`background` here). Without them the plain
responses change **instantly** — predictable, but an instant color pop next
to a smooth scale reads as a bug, so time them whenever a rule carries an
anim. Leaving the state cancels the anim: what the anim moved goes back at
once, and the plain responses tween back with the leaving rule's timing.

<!-- question How do I animate parts of a button differently on press? -->
A button with named internals is a widget — and a widget can carry its own scoped
`anim` and `style`, targeting its internal nodes by name. Here the icon "pops" and
the caption "shakes" on press:

```gogo
widget FxButton $icon="", $text="" {
    signal pressed

    anim pressFx {
        icon.scale {
            key t=0,   v=1.0
            key t=0.1, v=1.25, easing=cubic_out   // pop out fast
            key t=0.3, v=1.0,  easing=back_out    // settle with overshoot
        }
        and caption.translate.x {
            key t=0,    v=0
            key t=0.05, v=-3
            key t=0.10, v=3
            key t=0.15, v=-2
            key t=0.20, v=1
            key t=0.25, v=0                       // shake = decaying jitter keys
        }
    }

    style Root background=charcoal {
        transition any -> held anim=pressFx
        transition held -> any duration=0.15, easing=cubic_out
        when held background=accent
    }

    Button .Root on:activate=emit(pressed) {
        Row spacing=6 {
            Image icon source=$icon
            Label caption text=$text
        }
    }
}
```

Every instance gets the behavior:

```gogo partial
FxButton paintButton icon="res://icons/brush.png", text="Paint", on:pressed=Paint
FxButton undoButton  icon="res://icons/undo.png",  text="Undo",  on:pressed=Undo
```

Notes:
- One `anim` holds both effects — tracks run in parallel.
- Widget-scoped anims and styles see the widget's internal names (`icon`,
  `caption`) and are invisible outside it.
- Leaving the state puts what the anim moved back to base at once (the
  leaving rule times only the plain responses); tracks that end at their
  base value (the shake ends at 0) need no undo.
- Rapid press/release is safe: entering a state cancels its exit tween
  (and vice versa), always starting from current values.
- Scaling pops from the center: `scale` and `rotate` turn about the box's
  center unless `pivot=` says otherwise (the WP tilt feel).
- The `$icon=""` default is safe: an empty string on a picture property
  means no picture. A *non-empty* `res://` path that names no file is still
  a build error.
- Names you invent share one convention: camelCase for nodes and anims
  (`caption`, `pressFx`), PascalCase for widgets and styles (`FxButton`, `Root`).

<!-- question How do I trigger an animation declaratively? -->
`on:show` and `on:hide` fire when the node is shown or hidden:

```gogo partial
Panel optionsPanel on:show=play(appear), on:hide=play(disappear) {
    ...
}
```

`on:hide` plays the animation first and hides the node when it finishes — the
deferred hide everyone otherwise hand-rolls wrong once. Showing during a running
hide cancels it and plays the show animation from current values (same
interruption rule as states). `play(name)` is a call value: an ident plus
parenthesized argument, naming an anim in scope.

Arrangements flip declaratively the same way — no host handler needed:

```gogo partial
Button settingsButton text="Settings", on:activate=go(settings)
Button backButton     text="Back",     on:activate=go(base)
```

<!-- question How do I slide a page in and out? -->
A page says in its own file how it comes and goes, with a
`page_transition` block and its name on the page's root. The block has
four slots, one for each way a page moves:

- `forward_enter`: the page opens.
- `forward_exit`: another page opens over it.
- `back_exit`: Back takes the page away.
- `back_enter`: the page over it left, and it shows again.

Each page plays the slots of its own block. When B opens over A, A
plays its `forward_exit` and B its `forward_enter`. At Back, B plays
its `back_exit` and A its `back_enter`.

```gogo
style SlidingPage page_transition=slide

page_transition slide {
    // In from the right, slowing down. Solid a little before it is in place.
    forward_enter {
        translate.x from=60, to=0, duration=0.3, easing=cubic_out
        and opacity from=0, to=1, duration=0.24
    }
    // Stays as it is under a page that opens over it.
    forward_exit { }
    // Out to the right, speeding up.
    back_exit {
        translate.x to=60, duration=0.2, easing=cubic_in
        and opacity to=0, duration=0.2
    }
    // Back in from the left, half as far.
    back_enter {
        translate.x from=-30, to=0, duration=0.2, easing=cubic_out
        and opacity from=0, to=1, duration=0.16
    }
}

View settingsPage .SlidingPage background=#17181C {
    Label title text="Settings"
}
```

- All four slots are written. One that does nothing is empty:
  `forward_exit { }`.
- A step in a slot names no node: `translate.x`, not
  `settingsPage.translate.x`. It moves the whole page.
- In a program the style and the block sit in a file of their own
  (`sliding_page.gogo`). A page that slides says
  `uses "sliding_page.gogo"` and puts `.SlidingPage` on its root.
- A page with no `page_transition=` is in place at once and gone at
  once, and the page under it does not move for it.
- `wait_for_completion=true` on `forward_exit` or `back_exit` holds the
  other page back until this one is gone:
  `back_exit wait_for_completion=true { … }`. Without it both pages move
  at the same time.
- A page that takes another's place (`Nav::replace`) opens as any page
  does. The page it replaces plays its `forward_exit` and stays under
  the new page until that one is in place.
- When the person goes on while a transition plays, the pages jump to
  where that transition ends, and the next one starts.
- A program's first page plays its `forward_enter` when the program
  starts. To have it in place at once and still come back from the
  left, give it a block of its own with three empty slots and a
  `back_enter`.
- TurboDot plays the slots. A host of your own plays one with
  `Runtime::play_page_slot`.
- `translate` and `opacity` move the picture only. The page is laid out
  once, however long the slide is. TurboDot goes one step further for
  a page's root: it moves and fades the page's finished picture, so no
  node is drawn again on any frame of the slide. A touch during the
  slide lands where the page is laid out.
- What the host draws in the page with its own code (a GPU picture, a
  child page) moves and fades with the page.
- On TurboDot the page under hears each step in its code: `covered` as
  a page opens over it, `show` as that page starts to leave, `arrived`
  once it is off screen. A main screen hides its bars in `covered`,
  shows them again in `show`, and shows its ad banner in `arrived`, when
  nothing slides over it any more.
- The page that leaves lets go of the caret as it starts to leave, as a
  tap beside its field would: a field whose text the user changed since
  tapping it commits, and the page hears that `change` before its
  `left`. A page that another page opens over does the same, before its
  `covered`: a field holds the caret only on the page on top. A layer
  (`add_layer`) that shows a node taking touches over the field, such
  as a dialog's dark sheet, takes the caret the same way; a toast that
  takes no touch there does not. A page that comes back, cached or
  uncovered, has no caret, so a phone's keyboard stays down until the
  user taps a field.

<!-- question How do I bring a page's boxes in one after another? -->
Mark each box that moves by itself with `page_item=true`, and move them
with `each page_item` in a slot of the page's `page_transition`:

```gogo
page_transition rows order=top_down, stagger_by=0.04, stagger_max_total=0.3 {
    forward_enter {
        each page_item {
            translate.y from=24, to=0, duration=0.3, easing=cubic_out
            and opacity from=0, to=1, duration=0.2
        }
    }
    forward_exit { }
    back_exit {
        opacity to=0, duration=0.15
    }
    back_enter { }
}

View listPage page_transition=rows, background=#17181C {
    Column spacing=8 {
        Label title page_item=true, text="Notes"
        Label first page_item=true, text="Milk"
        Label second page_item=true, text="Bread"
    }
}
```

- Only the items on screen take part, so a long list costs what the
  screen shows. A row of a `repeat` is an item when its box says
  `page_item=true`.
- A page with no `page_item` is one item: its `View`.
- `order=` says which item starts first: `file` (as written),
  `top_down`, `bottom_up`, `left_right`, `right_left`, `diagonal`,
  `from_tap` (the nearest to where the person pressed; `top_down`
  after a key), `random`. `order=reversed(diagonal)` is an order from
  its other end. An `each` line may write its own `order=` for its
  slot: with `order=reversed(top_down)` on the `each page_item` of
  `back_exit` and `back_enter`, Back plays from the bottom up.
- `stagger_by=` is how many seconds each item starts after the one
  before it. `stagger_max_total=` caps the wait of the last one: 40
  rows at 0.04 would take 1.6 seconds, and with
  `stagger_max_total=0.3` the gap shrinks so that the last row starts
  at 0.3.
- `pressed_item=last` on the block's line: the row the person pressed
  leaves after every other one, as on Windows Phone. It holds for the
  two exit slots, and does nothing after a key.
- A slot takes bare steps for the whole page and one `each page_item`,
  in any order. A `page_item` inside another does not build.

<!-- question How do I turn a page in and out, as on Windows Phone? -->
gogo has thirteen of its own:

| Name | What a person sees |
|---|---|
| `turnstile` | The whole page swings on its left edge, like a revolving door. |
| `feather` | The items peel away one at a time, all hinged on the page's left edge. |
| `continuum` | `feather`, and the item that was pressed flies to the next page: a box of each page says `page_shared_as=` with the same label, here a row of a list and the title of the page it opens. |
| `ripple` | `feather` as a wave from where the person pressed: an item starts later the further its middle is from the press, 0.0006 s for each epx. |
| `swivel` | Each item flips about its own middle line and lands with a little spring, like a departures board: `easing=spring` goes an eighth past its end, a little back under it, and rests. |
| `tiles` | Each item turns over about its own middle, in a wave from the top left corner, like live tiles. |
| `zipper` | `feather` from both sides: one item swings on the page's left edge, the next on its right edge, and so on down the page. |
| `domino` | Each item falls over backward on its own bottom edge, one after another, and stands up again with a spring. |
| `flap` | The items hinge on the page's top edge and swing back, like a garage door. |
| `burst` | The items blow outward and toward you from where you pressed, and the next page comes in from far away. |
| `revolve` | The two pages are faces of a cube that pulls back, turns and settles. |
| `blinds` | The page is cut into eight strips side by side, and each one turns over to show the next page on its back. |
| `louvers` | `blinds` in rows: six strips one under another tilt open from the top down, like a shutter. |

1. Write `page_transition=feather` on a page's `View`. No block, no
   `uses`.
2. Mark each box that moves by itself with `page_item=true`.

```gogo
View peoplePage page_transition=feather, background=#17181C {
    Column spacing=8 {
        Label title page_item=true, text="People"
        Label first page_item=true, text="Ada"
        Label second page_item=true, text="Grace"
    }
}
```

**To see one's block** in Storvald: hold Ctrl and click the name after
`page_transition=`, or press F12 with the caret on it. The docs under
the text show the block as gogo has it. Any other word of a `.gogo`
file shows its docs the same way.

**To change one**, press "Copy into my project" under that block.
Storvald writes it to `page_transitions/feather.gogo` beside your
pages, adds the `uses` line to the page and opens the copy. A block of
yours is used in place of gogo's of the same name.

In another editor, copy the block from
[gogo's own files](https://github.com/nokola/storvald/tree/main/crates/gogo-ui/src/own_page_transitions) into a
file the page `uses`. `feather`, as gogo has it:

```gogo
page_transition feather pivot_page=0x0.5, order=top_down, stagger_by=0.042, stagger_max_total=0.48, pressed_item=last {
    forward_enter {
        each page_item {
            rotate.y from=-48, to=0, duration=0.5, easing=expo_out
            and opacity from=0, to=1, duration=0.02
        }
    }
    forward_exit wait_for_completion=true {
        each page_item {
            rotate.y to=80, duration=0.28, easing=expo_in
            and opacity to=0, duration=0.021, offset=0.259
        }
    }
    back_exit wait_for_completion=true {
        each page_item {
            rotate.y to=-48, duration=0.28, easing=expo_in
            and opacity to=0, duration=0.021, offset=0.259
        }
    }
    back_enter {
        each page_item {
            rotate.y from=80, to=0, duration=0.5, easing=expo_out
            and opacity from=0, to=1, duration=0.02
        }
    }
}

View peoplePage page_transition=feather, background=#17181C {
    Column spacing=8 {
        Label title page_item=true, text="People"
        Label first page_item=true, text="Ada"
        Label second page_item=true, text="Grace"
    }
}
```

- The two curves are what makes it a Windows Phone turn.
  `expo_in` leaves: slow for most of its time, then away at once.
  `expo_out` arrives: there almost at once, then settling. A box that
  leaves stays solid until the last frames of its turn, and one that
  comes is solid from its first, so a person sees the turn and not a
  fade.
- `rotate.y` turns a box about the line that goes up and down, as a
  door turns; `rotate.x` about the line that goes across, as a flap
  does. The right side and the top go away for a positive angle.
- `pivot_page=0x0.5` hinges every item on the page's left edge,
  `0.5x0` on its top edge. Without it each item turns about its own
  `pivot=`, its middle when not written.
- `pivot_item=0.5x1` hinges each item on its own bottom edge, whatever
  the box's `pivot=` says: `domino`. A block takes `pivot_page=` or
  `pivot_item=`, not both.
- `every_other_item=mirrored` plays each slot as its mirror image,
  left to right, for the second item, the fourth and so on, counted in
  the block's `order=`: `rotate.y`, `rotate` and `translate.x` go the
  other way, and the block's hinge is on the other side. `zipper` is
  `feather` with that word: one item swings on the page's left edge,
  the next on its right edge.
- One camera, in front of the page's middle, sees every item, so the
  items turn as one page does.
- A row half under a list's edge stays cut along that edge while it
  turns.
- `field_of_view=90` on the block's line is how wide the camera sees
  the boxes the block turns, in degrees from 1 to 170: a wide one turns
  deep, a narrow one almost flat. 57 with no word, as on Windows Phone.
  It is measured on the page's longer side, so a wide window turns as
  deep as a high one.
- `translate.z to=260` brings a box toward you, in epx: nearer is
  larger, and further from the page's middle. Under zero it goes away.
- `pivot_depth=0.5` puts the point the items turn about behind the
  page, in widths of the page. With `pivot_page=0.5x0.5` two pages turn
  as two faces of one cube: `revolve`. `back_side=hidden` beside it
  draws no face that the camera would see from behind, mirrored.
- `brightness to=0.3` darkens a box and all in it as it turns away; it
  stays solid.
- `each page_item as $item { … }` names the item, and a step's number
  may then be a calculation that reads it:
  `translate.x to=150 * $item.direction_from_tap.x` moves each item
  away from where the person pressed, as `burst` does, and
  `offset=0.0006 * $item.distance_from_tap` starts each item later the
  further it is from the press, as a wave: `ripple`.
- `each page_strip columns=8 { … }` in the place of `each page_item`
  cuts a picture of the page into eight strips side by side, and its
  steps move each strip: `blinds`. `rows=6` cuts it into six, one under
  another: `louvers`. The picture is made once, when the slot starts.
  What changes on the page while the slot plays is not seen in it. A
  page in one of its boxes and what a `Surface draw=gpu` draws are in
  the picture, as they are when it is made.
- For a strip of the page that comes to start as its twin of the page
  that goes ends, no exit waits, and the enter's line starts later by
  the exit's time: `each page_strip columns=8, offset=0.28 { … }`.
- Code picks another block of your files:
  `host.ui.set_page_transition(ui::turns::PageTransition::Tiles)` in
  the page's `loaded` for how it comes in, and on the page that opens
  another before `host.nav.go(…)` for how that page goes. The build
  writes `enum PageTransition` once for a file of blocks, in a module
  named as the file (`ui/turns.gogo` is `ui::turns`): the same
  variant names the block on every page that uses the file. The blocks
  a page's own file writes are in the page's module
  (`people_page::PageTransition`).
- Code picks among gogo's own on any page: the next recipe.
- A tool with sliders turns two numbers of every block at once, on top
  of what the files write:
  `host.nav.set_page_transition_tuning(PageTransitionTuning { stagger_scale: 2.0, field_of_view_deg: Some(90.0) })`.
  `stagger_scale` stretches `stagger_by=`, `stagger_max_total=` and
  the starts a calculated `offset=` gives the items, and
  `field_of_view_deg` takes the place of each block's `field_of_view=`.
  The tour's "Transitions" page has a slider for each. A program's own
  look belongs in its file.
- A page that opens in a box (`open_pages_inside=true`) comes and goes
  the same way: the page under it in the box plays its `forward_exit`,
  and the new one waits for it where that slot says
  `wait_for_completion=true`.
- A box that turns may be drawn past the sides of its page. The window
  cuts a page that covers it. For pages in a box, write
  `clip_contents=true` on the `ChildPage` line: the box cuts its pages
  at its own sides, and no letter lands on the bar beside it. The
  tour's `transitions_page.gogo` does.
- A `Surface` with `draw=gpu` turns with its page or its item, and a
  page in a box (`ChildPage`) turns with the box: nothing to write.
  The tour's shop page comes in by `turnstile` with its model.
- The first transition of a program that turns a row under a list's
  edge compiles a shader: that frame takes longer.

<!-- question How do I let a person pick how pages turn? -->
Give the page one of gogo's own page transitions from code, by
`OwnPageTransition`. It works on any page: the page's file writes
nothing for it.

The tour's "Transitions" page picks by the list in its bar
(`examples/tour/src/transitions.rs`):

```rust
fn block_of(effect: Effect) -> OwnPageTransition {
    match effect {
        Effect::Turnstile => OwnPageTransition::Turnstile,
        Effect::Feather => OwnPageTransition::Feather,
```

```rust
fn play_picked(host: &mut Host<AppState>) {
    host.ui.set_page_transition(block_of(host.app.lab.effect));
```

- Call `set_page_transition` in the page's `loaded` for how the page
  comes in, and on the page that opens another before `host.nav.go(…)`
  for how that page goes.
- Until code picks, the page plays what its `View` names.
- A block of yours with the name of one of gogo's own, in a file the
  page uses, is picked in its place.
- The first pick of a block compiles it, once for the program. A page
  holds only the blocks it was given.

<!-- question How do I make the pressed item fly to the next page? -->
A row's photo grows into the photo of the page it opens; a name in a
list becomes that page's title. Both boxes say `page_shared_as=` with
the same label, and the page that comes says that such boxes fly:

```gogo
page_transition person {
    forward_enter {
        each page_shared_item { fly duration=0.5, easing=expo_out }
    }
    forward_exit { }
    back_exit { }
    back_enter { }
}

// The person's page: its large photo carries the label.
View personPage page_transition=person {
    Panel portrait 240x240, background=#5B8CFF, page_shared_as=person_photo
}
```

```gogo
page_transition people {
    forward_enter { }
    forward_exit { }
    back_exit { }
    // At Back the photo flies down into the row it came from.
    back_enter {
        each page_shared_item { fly duration=0.5, easing=expo_out }
    }
}

// The list: each row's small photo carries the same label.
View peoplePage page_transition=people {
    Column {
        Panel anna page_item=true, width=fill, height=64 {
            Panel annaPhoto 48x48, background=#5B8CFF, page_shared_as=person_photo
        }
        Panel boris page_item=true, width=fill, height=64 {
            Panel borisPhoto 48x48, background=#5B8CFF, page_shared_as=person_photo
        }
    }
}
```

- The box that comes starts where the other one is, as large as fits
  inside it, and fades in as it grows into its own place. The other one
  flies the same way and fades out. Two same pictures read as one that
  grows.
- **Which row's box flies:** the one in the item that was pressed. A
  page opened with no press (by code, by a key) names it before
  `host.nav.go(…)`: `host.ui.set_page_shared_item(NAMES.boris_photo)`.
  With neither, a label that several boxes on screen carry flies none.
- While its page leaves, the pressed row's box stays lit where it is,
  above both pages; its row may turn away under it.
- A slot may hold both lines: `each page_shared_item { … }`, then
  `and each page_item { … }` for the boxes that come one after
  another. gogo's own `continuum` does.
- **The animation box is determined by what the node draws.** A
  `Label` flies by the box of its text and an `Image` by the box of
  its picture, whatever room the node takes: a title that fills its
  row starts with its letters exactly on the letters of the name it
  flies from. A `Button` with `text=` and no body of its own flies by
  its text too, and its plate goes along: a row of a list is often a
  Button as wide as the page. Any other box flies by its own rectangle.
  The same holds for a text with `text_fit=stretch` and a picture with
  `fit=cover` or `fit=distort`, which fill their boxes.
- **A label is on two pages.** A program in which one page alone
  carries a label does not build: its box would never fly.
- Nothing flies with page transitions off, or when the page that
  leaves shows no box of the label.

<!-- question How do I let a person turn motion off? -->
Some people get sick from motion on a screen. The program has two
settings, one for page transitions and one for every other anim. Your
Settings page writes them. The tour's "Transitions" page has a switch
that turns page transitions off and on, at the speed its "Speed"
slider says:

```rust
// For the whole program: while off no page moves as it
// comes and goes, and one fades only where its transition
// writes `opacity`. Other anims are left as they are.
Handler::Motion(is_played) => {
    let was: MotionSettings = host.nav.motion_settings();
    let speed: f32 = host.app.lab.speed;
    host.nav.set_motion_settings(MotionSettings { page_transitions: if is_played { MotionSetting::AtSpeed(speed) } else { MotionSetting::Off }, ..was });
```

- Each setting is `On`, `Off`, `OsPreferred` or `AtSpeed(…)`.
  `OsPreferred` plays unless the person asked their device for less
  motion (Windows' "Animation effects", Android's "Remove animations").
  Both start as `On`: a program that wants to follow the device says so
  at start, `program.set_motion_settings(…)`. macOS, Linux and iOS are
  not read yet: there `OsPreferred` plays.
- `AtSpeed(0.5)` plays at half the speed its file writes, so in twice
  the time, and `AtSpeed(2.0)` in half the time: for a look at a motion
  while you tune it, or a "faster animations" setting. It plays whatever
  the device says, and a speed of 0 is `Off`.
- **Page transitions off**: a slot plays its `opacity` lines and
  nothing else. Each line keeps its `duration=` and `easing=` and
  starts with the slot, for every item at once, whatever `offset=` and
  `stagger_by=` say. Nothing slides, turns or flies, and no page waits
  for another (`wait_for_completion=true`), so two pages that fade do
  it together. A transition that writes no `opacity` has its page there
  at once: write `opacity from=0, to=1, duration=0.15` in
  `forward_enter` for a page that should still fade in.
- **Other anims off**: an `anim` shows its end at once, and what follows
  its end runs. A state's `transition` timing and `tap_pulse` play
  nothing. An anim with `repeat=forever`, or a picture that loops,
  stands where it is and goes on when anims play again.
- A spinner made with `repeat=forever` is then a still wheel. Show how
  far the work is with a `ProgressBar`, or turn the wheel from code.
- Not covered: scrolling, the caret's blink, what your code moves frame
  by frame.
- The engine saves neither setting: keep them with your app's settings
  and hand them over at start.

<!-- question How do I stop an animation and put things back? -->
`Runtime::stop` ends the anim without playing it out and, called with
`restore` true, returns every property it animated to what the file says
without the anim — the declared value, the `when` value holding at the
time, or a finished anim's end pose the play started from. Called with
`false`, the values stay where the anim left them. A stopped anim is not in
the list `Runtime::take_finished` hands out.

```gogo
anim pulse repeat=forever {
    dot.scale from=1, to=1.2, duration=0.4, autoreverse=true
}
style DotLook {
    when held dot.scale=0.9
}
Button dotButton .DotLook width=40, height=40 {
    Circle dot width=24, height=24, color=accent, halign=center, valign=center
}
```

With `pulse` in place of `appear` (the dot breathes 1 -> 1.2 -> 1 until
the stop puts `dot.scale` back to 1, the declared value):

```rust
    host.rt.play_id(&host.page, appear, Finish::Nothing);
    host.rt.stop_id(appear, true); // true: every property goes back to what stands without the anim
```

Three answers to "back to what?":

- Nothing else writes the property → the **declared** value (`scale` 1).
- A `when` is holding it (the button is held: `when held dot.scale=0.9`) →
  the **when's** value, 0.9. The anim was the top writer while it played;
  stopping hands the property back to the `when`.
- The play started from a **finished** anim's end pose (`vanish` faded the
  dot to `opacity` 0 and ended) → that pose stays: a finished anim's end
  is a standing value the author chose, not something `stop` undoes.

One property, one writer: a `when` and a `transition … anim=` may not both
drive the same property in one scope (build error G4003 — "two writers
would fight on every flip"); an anim started from code simply outranks the
`when` while it plays.

<!-- question How do I animate a color (a glow, a flash)? -->
An anim can drive the look words a `transition` rule can move — colors,
`corner_radius`, `border_thickness`, `font_size` — with everything an anim
already has (chains, `autoreverse`, `repeat=forever` on the header, easings):

```gogo partial
anim warn repeat=forever {
    saveButton.background to=#E51400FF, duration=0.2, autoreverse=true
}

anim fadeHint {
    hint.font_color.a to=0.3, duration=0.6      // alpha alone — the hue
}                                               // keeps following its ladder
```

While the anim plays it OWNS the lane: a `when held background=` on the
same node waits its turn, and `stop(warn, restore)` puts the pre-play
color back. Colors mix in premultiplied Oklab (one law with gradients and
transitions), so a red→green flash passes through a real midtone, not
brown, and a fade to transparent never darkens.

<!-- question How do I scale or rotate from a corner (pivot)? -->
`pivot=` places the fixed point `scale`
and `rotate` transform about — a 0..1 box point, the Gradient `from=`
spelling; unset = the center:

```gogo
Panel card width=220, height=120, background=surface, pivot=0x0 {
    // scale=1.1 grows RIGHT and DOWN — the top-left corner holds still
    transition any -> held duration=0.1
    when held scale=1.05
}

Image door source="res://door.png", pivot=0x0.5      // rotate swings on the left
                                            // edge like a hinge
```

Taps follow the picture — a scaled or rotated box takes input where it is
drawn, pivot and all.

<!-- question How do I do something when a flip has landed? -->
A drawer closes over 0.2 s. Its note stays in it while it closes and
goes once it is closed. Code that hides the note at the tap hides it too
early. Code that waits 0.2 s repeats the file's timing and drifts from
it at the next edit.

Write `on:arrangement_settled=` on the root line of the widget's body.
gogo raises it in the frame the last box of the flip comes to rest:

```gogo
widget Drawer {
    code crate::drawer::Drawer
    signal closed
    arrangement open
    transition duration=0.2
    when open { strip.height = 80 }

    Column drawerRoot spacing=4, on:arrangement_settled=PoseSettled {
        Button flip text="Drawer", width=120, height=40, on:activate=FlipTapped
        Panel strip width=120, height=20, background=#404040 {
            Label note text="Inside", visibility=gone
        }
    }
}

View page {
    Drawer drawer on:closed=DrawerClosed
}
```

The handler carries the arrangement the flip landed in, as the widget's
own enum:

```rust
fn handle(&mut self, cx: &mut WidgetCx<'_, DrawerSignal>, event: WidgetEvent<DrawerHandler>) {
    match event.handler {
        DrawerHandler::FlipTapped => {
            if cx.rt.arrangement_in(&self.names) == DrawerArrangement::Base {
                cx.rt.set_visible(cx.page, self.names.note, true);
            }
            cx.rt.toggle_in(&self.names, DrawerArrangement::Open);
        }
        DrawerHandler::PoseSettled(DrawerArrangement::Base) => {
            cx.rt.set_visible(cx.page, self.names.note, false);
            cx.emit(DrawerSignal::Closed);
        }
        DrawerHandler::PoseSettled(DrawerArrangement::Open) => {}
    }
}
```

- What the code writes there is laid out in the same frame: no frame
  shows the closed drawer with its note still in it.
- The page hears the widget's signal (`on:closed=`), not the widget's
  arrangement. `on:arrangement_settled=` on the line that places a
  widget is an error (G5005).
- A widget with no code raises a signal straight out:
  `on:arrangement_settled=emit(landed)`. It carries no value.
- Another widget or the page still moving does not hold the event back.
- On a page's root line the event is for the page's own arrangement,
  and the handler carries the page's `Arrangement`.
- `examples/widgets` has a drawer like this one, with its code and a
  test.

<!-- question How do I give my widget arrow keys? -->
Declare the claim on the widget — a list line like `state_builtin`:

```gogo
widget Stepper $value=0, $min=0, $max=10 {
    code crate::stepper::Stepper
    state_builtin focused, disabled
    keys arrows, home_end          // claimable: arrows, home_end, enter, space
    Row on:key=Stepped { Label text=$value }
}
```

With focus on a `Stepper`, arrows and Home/End arrive at the widget's
root as `key` events, and `on:key=Stepped` hands them to its code
(`StepperHandler::Stepped`, the key in `event.kind`): step `$value` there
(`Runtime::set_value`). They never move focus. Unclaimed keys traverse as
always, and Tab ALWAYS leaves (the way off a widget, never claimable).
The file says which keys the widget takes.

<!-- question How do I disable a control (and style it)? -->
Write `disabled=true` in the file, or flip it from code with
`rt.set_state(node, DISABLED, true)`
(`rt.set_prop(node, prop::DISABLED, true)` sets the same state); style
the look in the shared style:

```gogo
style ToolButton background=charcoal {
    when disabled opacity=0.4
}

Button undoButton .ToolButton text="Undo", disabled=true
```

Built-in states: `held`, `hovered`, `focused`, `focus_within`, `disabled`,
`selected`.
`hovered`, `focused`, and `disabled` may be written on **any** node.
`disabled` stops input on the node and on everything inside it (a disabled
`Panel` switches off every control in it), and `when disabled` answers on
each of them; on a node that takes no input it is a styling flag (the greyed
Label beside its greyed Slider). `focused` holds only on a node the keyboard
can reach (the Button family, a `ListItem` row, a Slider, an `Input`, a
widget declaring `state_builtin focused`), `hovered` on the input-taking
node under the mouse and on every node that contains it. `held` needs a
press surface (a
button, a `ListItem` row, a slider); `selected` needs a provider (a
toggle-mode button, a Radio, a `List`).
`hovered` answers a real mouse only — a finger isn't a pointer, so touch
screens never show hover styles (the host feeds hover from a mouse,
`Input::hover`, never from a finger, so no look is left where a finger
lifted) — and a mouse press holds hover through
a mid-drag slip off the control until release. A misspelled state is a
build error that names the states (G0036).

<!-- question How do I size things? -->
Bare numbers are effective pixels (density-independent). `width`/`height`
answer "how big?" three ways — exact, natural, or flexible:

```gogo
Button save width=200, text="Save"   // exactly 200 epx wide
Button ok   width=hug,  text="OK"    // natural size — shrink to content
Slider vol  width=fill               // take the leftover space
Panel body width=fill(2)            // a double share of the leftover
Label name min_width=220         // at least 220 — still stretches
```

There is no device-pixel unit: every length is epx (a `px` suffix is build
error G0038), and the renderer snaps each box's corner to a whole device
pixel (its size keeps its fraction).

`size=WxH` (or a bare `50x90`) is the exact-size shorthand for both axes;
omit a component to leave that axis alone (`size=x72`). `min_*` is the
"at least" spelling — the control keeps stretching with its container.
Heads-up on the default: children stretch across a `Column`'s width unless
you say `hug` (or give an exact size).

An exact size is a hard edge: the box is exactly that size, and content
that needs more hangs out and is cut at the edge. Wrap the content in a
`Scroll` and put the exact size there (the next recipe), let the axis
`hug`, or shrink the content. To hug *up to a limit* — a box that follows its text until a cap,
then wraps — see "How do I make a box hug text that can wrap (a toast)?".

<!-- question How do I make a box hug text that can wrap (a toast)? -->
`width=hug` on a box holding a wrapping `Label` stops short: the text wraps
at the room the parent offers and the box is only as wide as its longest
wrapped line (in a `Row` the text stays on one line). The cap is the fix:
`max_width=`
pairs with `hug` and means "size to the text, wrap only past this". With
`max_width=fill` the limit is the space a `width=fill` box would get — the
parent frame minus the margins — tracked live across resizes:

```gogo
Layers {
    Panel toast width=hug, max_width=fill, halign=center, valign=top,
            margin_left=12, margin_right=12, padding=12, background=#000000FF {
        Label tipText text="Saved!", wrap=true,
            horizontal_alignment=center
    }
}
```

Short text: the plate is exactly as wide as the text, centered. Long text:
the plate stops at the screen minus 24 and the text wraps. Swapping
`tipText.text` from code re-fits the plate. On a fill-capped axis the
margins bind the measuring frame (the plate is centered in the room they
leave); a number (`max_width=336`) is the fixed-limit form. A cap
is a hard edge: content that can't shrink is cut at it, and only a
`min_width` floor beats it.

Add `min_width=` for a floor and the box hugs inside a band (D135):
`width=hug, min_width=100, max_width=336` never drops below 100 however
short the text runs, and the floor beats the cap (WPF clamp order).

<!-- question How do I make a box my code sizes (an ad strip, a seated card)? -->
Some boxes get their size from code: a card the code drags, a strip as
wide as a number the code worked out. There are two ways, by what the
box is. (An ad banner's box needs neither: see "How do I show an ad
banner?".)

**The box is a node on a page.** Write its size from code. A code write
wins over the file until the code takes it back:

```rust
    // Any property the file could write, code can write. A code write
    // wins over the file until `clear_prop` takes it back.
    host.rt.set_prop(title, prop::WIDTH, Epx(200.0));
```

The file declares the floors and the content fills whatever box it gets:

```gogo
Panel adPlate min_width=320, min_height=50 {
    Row width=fill, height=fill {
        Label textInfo width=fill, wrap=true,
                text="Free version. Everything works, but with ads."
        Button buy text="buy ad-free", min_height=44
    }
}
```

**The box is a whole page** (a component file the host program places
itself). The host lays that page out in the rectangle it chose: the
`viewport` it passes for the page's frame (`KeptFrame::frame_retained`).

`width=host` / `height=host` from the Godot version are gone (build error
G0055). They existed because content could push a code-sized box bigger
there; in the Rust crate layout is one pass that writes nothing back, so
there is nothing to guard.

<!-- question How do I show an ad banner? -->
Write an `AdBanner` box where the banner goes, with what you show while
no ad is loaded inside it:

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

The box is as wide as you say and as tall as the ad service's banner for
that width, from the first frame. With ads off it takes no room, so the
title is at the top and no code moves anything.

In the program, turn on TurboDot's cargo feature `ads`, write the five
functions of `AdService` over your ad SDK, and hand the service over
once:

```rust partial
struct MyAds { /* your ad SDK */ }

impl turbodot::AdService for MyAds {
    fn standard_banner_width_px(&self) -> u32 { /* 320 dp in px */ }
    fn banner_height_px(&self, width_px: u32) -> u32 { /* ask the SDK */ }
    fn show_banner(&mut self, place: turbodot::AdBannerPlace) { /* move and show its view */ }
    fn hide_banner(&mut self) { /* hide its view */ }
    fn is_banner_loaded(&self) -> bool { /* an ad is in the view */ }
}

program.set_ad_service(MyAds::new());
```

What TurboDot does with it:

- It asks for a banner's height when a page with an `AdBanner` box is
  laid out, once per width.
- After each frame's layout it tells the service where the box is
  (`show_banner`), or that none shows (`hide_banner`). It calls when the
  place changes, not every frame.
- The banner is a view over the window: it does not slide or fade. So it
  is hidden while a page is on its way in or out, and while another page
  is open above the box's page. It is back in the frame the box's page
  is at rest on top.
- `host.nav.set_ads_enabled(false)` from a page (the purchase went
  through), or `program.set_ads_enabled(false)`, ends the ads: every
  box gives its room back.
- A page that shows no ad for a while hides its own box
  (`visibility=space_only` keeps the room, `gone` gives it back).

Consent, loading an ad and full-screen ads are your SDK's and stay in
your code. Without the feature `ads` the same pages build, and every
`AdBanner` box takes no room. `examples/ads` is a small program with a
pretend ad service and tests.

<!-- question How do I give a page a shortcut that works while a text has the keyboard? -->
Someone reads a long file in your program. They click in its text to
select a line, then press Ctrl+F to look for a word. The click gave the
text the keyboard, so a key goes to the text, and the text does nothing
with Ctrl+F.

In TurboDot a page answers such a key in `Page::shortcut(host, key,
mods)`: return `true` for a key it takes. A key held with Ctrl or Alt,
and a function key (`Key::F(12)`), is offered there before the control
that has the keyboard hears it: first to the page that has the keyboard,
then to each page that holds it in a `ChildPage` box, out to the first
page. So a file's page takes Ctrl+F
over its own text, and the page that holds the files takes Ctrl+P from
any of them. With the keyboard on no page, the topmost page drawn is
asked first.

The page then shows its field (`host.ui.set_visible(...)`), and gives
it the keyboard after the layout that shows it, in `Page::after_layout`,
with `host.focus(NAMES.find.text)`: a box that was hidden at the last
layout takes no keyboard. `host.focus` makes every other page let go of
the keyboard too, so the keys typed reach the field and not the text a
page below it still held.

A key with nothing held is the text's: Enter is a new line there. A page
that shows a list beside the text asks for such keys as long as the list
is open: after `host.ui.hear_first(&[Key::Up, Key::Down, Key::Enter])`
each of them comes to `Page::shortcut` first, and goes on to the text
when that returns `false`. `hear_first(&[])` gives them back. Storvald's
list of words that fit at the caret does so
(`src/file_page/completing.rs`).

A page that shows something until the next key, whichever that is, asks
for every key: `host.ui.hear_every_key_first(true)`. Each one, also with
Ctrl, Alt or Shift held, comes to `Page::shortcut` first and does what it
does when that returns `false`; `hear_every_key_first(false)` ends it.
Esc is not among them: it is the back request. Storvald's chat does so
after the first Esc: "Press Esc again to stop, any other key to dismiss"
(`src/chat_page.rs`).

Back (Esc on a PC) closes the field: a page under the page on top is
asked `Page::back` while it, or a page it holds, has the keyboard, before
the page on top and before a selection is dropped. Return `Back::Stay`
when it closed something.

For Ctrl+F itself, gogo has a bar: the next recipe. Storvald's project page
does all of this for Ctrl+P (`src/project_page.rs`, and
`src/go_to_page.rs` for the box).

<!-- question How does a person find words in a text? -->
They press Ctrl+F, and gogo's own `FindBar` opens over your `Document`:

```gogo
Column width=fill, height=fill {
    FindBar find visibility=gone, on:asked=Find
    Document notes width=fill, height=fill, padding=16, text=rich"""
            # The moon
            The moon is 384,400 km away. By car, that takes five months.
        """
}
```

Keep a `turbodot::FindBar` in your page, and hand it what the page hears:

```rust
Handler::Find => _ = self.find.handle(host, NAMES.notes, &event),
```

```rust
fn shortcut(&mut self, host: &mut Host<AppState>, key: Key, mods: Mods) -> bool {
    self.find.shortcut(host, NAMES.notes, key, mods)
}
```

```rust
fn back(&mut self, host: &mut Host<AppState>) -> Back {
    self.find.back(host, NAMES.notes)
}
```

```rust
fn after_layout(&mut self, host: &mut Host<AppState>, _layout: &Layout<'_>) {
    self.find.after_layout(host, NAMES.notes);
}
```

It is made with `FindBar::new(NAMES.find)`.

- **When the text changes** under an open bar, say `self.find.text_changed()`:
  its places are found again, and the selection stays.
- **In another language**, `FindBar::new(NAMES.find).saying(count_in_french)`
  writes "2 of 5", from a `FindCount`. The buttons' words are the keys
  `findUp`, `findDown` and `findClose`.
- **Words that are elsewhere too**: `find.say_more(host, "3 other pages")` shows
  a button, and `handle` returns `FindBarEvent::MorePressed`.
- **Ctrl+F again looks further**: in `shortcut`, ask `self.find.has_keyboard(host)`
  before you hand the bar the key. When it says yes, the person pressed Ctrl+F in
  the bar: go to your wider search with `self.find.words_in_use(host, NAMES.notes)`.
- **A bar of your own** asks `host.ui.find_words(NAMES.notes, words)` for the
  places, hands them to `highlight_places`, and one of them to
  `select_places`, which scrolls to it. In a Markdown text it finds only what
  the reader sees, not the address of a link.

<!-- question How do I let a search field pick in the list it sorts out? -->
Someone types "pln" in your program's search field, and the list under
it shows three files. They want the second. Down moves the keyboard out
of the field and into the list, so the next letter they type goes
nowhere, and they reach for the mouse.

Write `unused_keys_to=` on the field, naming the list:

```gogo
View page {
    Column {
        Input search width=300, unused_keys_to=results, on:edit=Typed, on:key=Opened
        List results width=300, height=200, select=one {
            empty { }
            repeat rows by $item.name {
                ListItem { Label text=$item.name }
            }
        }
    }
}
```

That one word does two things for you. Up, Down, Page Up and Page Down,
which a one-line field does not use, now pick a row of `results` and
scroll it into view. And the field keeps the keyboard: typing, Left,
Right, Home, End and Enter stay its own.

Your code does the rest. At each `Typed` it fills the list and picks
the first row (`set_selected`), so Enter alone takes the best match. At
`Opened` it reads the row picked (`selected_keys`) and opens it.
Storvald's Ctrl+P box does both (`src/go_to_page.rs`).

`on:key=` hears every Enter. `on:change=` would hear Enter only when
the text is new since the last Enter: someone who picks a row with
Down and presses Enter, with nothing typed, would open nothing. With
`unused_keys_to=` on the field, Enter is the only key `on:key=` hears.

A field without `unused_keys_to=` hears Up, Down, Page Up and Page
Down at `on:key=` too, and keeps the keyboard. A `FindBar` steps through
the places it found that way: Enter and Down go to the next, Shift+Enter
and Up to the one before.

A name that is no List or Tree does not build. With `results` a Label
in the page above, saved as `page.gogo`:

```text
page.gogo:3: error G2039: `unused_keys_to=results` names a Label — the keys a field does not use go to a List or a Tree, which picks its rows by them
```

<!-- question How do I bring the user back to the pages they left, after the phone ended the program? -->
Someone is writing a note in your program. They switch to their
messages for an hour. The phone needs memory and ends your program in
the background: on Android that is normal, and it happens without a
call to your code. They come back, and see your first page. The note
is gone.

Android expects the program to come back as the user left it. In
TurboDot a page that should come back writes `Restorable`: what it
keeps, and how it is made again from that.

```rust
use serde::{Deserialize, Serialize};

#[derive(Serialize, Deserialize)]
pub struct EditSaved {
    index: usize,
    typed: String,
}

impl Restorable<AppState> for EditPage {
    type Saved = EditSaved;

    fn save(&self, host: &SaveHost<AppState>) -> EditSaved {
        EditSaved { index: self.index, typed: host.ui.text_of(NAMES.note_text).unwrap_or("").to_string() }
    }

    fn restore(saved: EditSaved, app: &mut AppState) -> Option<EditPage> {
        // `None`: the page cannot come back, and the pages over it neither.
        (saved.index == app.notes.len()).then(|| EditPage::restored(saved))
    }
}
```

`save` gets one read-only `host`. `host.ui` is the page's nodes, for
what the user typed or moved there, `host.app` is the program's state,
and `host.device.screen()` is the screen, for a size the page keeps in
device pixels.
`restore` makes the struct, as `new` does; the page's `loaded` and
`show` follow as at an open, and write the kept text back into its
nodes. `Saved` is small: what the page shows and where. A photo or a
picture the user drew stays in a file, and `Saved` names the file. A
page with nothing to keep says `type Saved = ();`.

The program lists those pages once, at its start:

```rust
program.restorable::<EditPage, _>();
```

That is all. TurboDot's loop (`start`, `start_on_android`, `Loop`)
writes the pages to `saved_pages.json` in the device's data folder each
time the phone sends the program away, and makes them again at a start
after the phone ended the program, once the program's state heard that
the GPU is there (`App::gpu_ready`, in the next recipe) and before the
first frame.

A host with a loop of its own makes the same two calls itself:
`program.save_pages()` when the phone sends the program away, whose
answer it writes to a file (`SavedPages::write`), and
`program.restore_pages(&saved)` at a start after the phone ended the
program, before the first frame, with what `SavedPages::read` got from
that file.

What you get:

- The pages are on screen at the first frame, in place, with no slide.
  The first page is made as at every start; the pages over it come back
  bottom first.
- The saved file is JSON. `cat` it to see what the user will come back
  to.
- A page that is not listed does not come back, and the pages over it
  stay away too (a debug build names it in its log). The same holds for
  a page whose `restore` returns `None`.
- Saving costs a few KB at a pause, never a frame. A start reads the
  file only after the phone ended the program: Android says so, and
  after a swipe from the recent apps, or an update, the program starts
  fresh.

<!-- question How does my window open where the user left it? -->
Say so where the program starts:

```rust
pub fn window_options() -> StartOptions {
    StartOptions { remembers_window: true, ..StartOptions::window("TurboDot tour", SizeEpx::new(960.0, 640.0)) }
}
```

`turbodot::start(window_options(), program)` then opens the window at the
size and the place it had when it closed, and maximized if it was. The
size in the line is a first start's.

- **A screen that was unplugged**: the window opens on one that is there,
  and no bigger than it.
- **Where it is kept**: `window.json`, in the folder your program's files
  are in (`%LOCALAPPDATA%\<title>` on Windows). It is written when the
  window loses the keyboard and when it closes.
- **What it costs a start**: one small file is read.
- **Linux with Wayland** places every window itself, so only the size
  comes back.

What your pages show is yours to keep: write it in `App::focus_lost` and
`App::quitting` ("Where does work go that is the whole program's, and no
page's?").

<!-- question How do I keep settings for the next start? -->
Put them in a struct in your program's state, and write that as JSON:

```rust
#[derive(Default, serde::Serialize, serde::Deserialize)]
#[serde(default)]
pub struct Settings {
    pub is_music_on: bool,
    pub zoom: ZoomLevels,
}

impl Settings {
    pub fn read(file: &Path) -> Settings {
        std::fs::read(file).ok().and_then(|json| serde_json::from_slice(&json).ok()).unwrap_or_default()
    }

    pub fn write(&self, file: &Path) -> std::io::Result<()> {
        turbodot::write_whole(file, serde_json::to_vec_pretty(self)?)
    }
}
```

- **Write with `turbodot::write_whole`, not `std::fs::write`.** A program
  that ends in the middle of `std::fs::write` leaves half a file, and
  starts as new the next time. `write_whole` leaves the old file or the new
  one, and makes the folder.
- **Where**: `turbodot::app_data_dir("My game").join("settings.json")`, with
  the title your window has.
- **`#[serde(default)]`** reads the file of an older version of your program,
  with no line for what is new.

<!-- question How does my program update itself? -->
It downloads a new version while the person works, offers it, and starts again
as the new one. For a program on a web server or on GitHub; a store updates its
own.

Turn on TurboDot's feature, and say where the new versions are:

```toml
turbodot = { version = "0.7", features = ["updates"] }
```

```rust
/// `cargo turbodot release-key` made it, and its other half.
const PUBLIC_KEY: [u8; 32] = [0x3d, 0x40, 0x17, 0xc3, 0xe8, 0x43, 0x89, 0x5a, 0x92, 0xb7, 0x0a, 0xa7, 0x4d, 0x1b, 0x7e, 0xbc, 0x9c, 0x98, 0x2c, 0xcf, 0x2e, 0xc4, 0x96, 0x8c, 0xc0, 0xcd, 0x55, 0xf1, 0x2a, 0xf4, 0x66, 0x0c];
Release::of_build(option_env!("MOON_LANDER_BUILD"), "https://example.com/moon-lander", PUBLIC_KEY)
```

That goes into `StartOptions::updates_from`. A build with no number, such as
your own `cargo run`, looks nowhere.

A page offers what came:

```rust
fn frame(&mut self, host: &mut Host<AppState>, _dt_sec: f32) {
    let new_version = host.updates.ready();
    host.ui.set_visible(NAMES.update, new_version.is_some());
    host.ui.set_visible(NAMES.what_changed, new_version.is_some_and(|new| new.changes.is_some()));
    host.ui.set_text(NAMES.problem, host.updates.problem().unwrap_or_default());
}
```

```rust
Handler::Update => host.updates.install(),
Handler::WhatChanged(is_open) => {
    let changes = host.updates.ready().and_then(|new| new.changes.as_deref()).unwrap_or_default();
    host.ui.set_markdown(NAMES.changes, changes);
    host.ui.set_visible(NAMES.changes, is_open);
}
```

- **`install` closes the window and opens it again**, with no page asked: save
  in `quitting`. `StartOptions::remembers_window` brings it back where it was.
- **When it looks**: once the window shows, and every six hours. While nothing
  is new that is one file of 30 bytes. `host.updates.look_now()` looks at once.
  A version the person did not take is offered again at the next start.
- **"Stable" or "Beta" in your settings**: a release is a folder, so each has
  its own, and `host.updates.look_in(Some(address))` changes to it. `None` turns
  updates off.
- **What cannot happen**: a download that somebody changed is thrown away, by
  its signature. A new version that does not start never takes the place of
  yours: it is started once, with no window, before it is offered.
- **`moon-lander self-check`** is that start, and TurboDot answers it. A program
  that reads its own command line lets it through to `turbodot::start`.
- **The program's folder** must be one the person can write in: not `Program
  Files`.

### How do I make a release?

Your program is `moon-lander` here. One made with **New Game** or **New App** in
Storvald has its files already (`src/updates.rs`,
`.github/workflows/release.yml`): fill in what steps 2 and 3 give you.

**Once**

1. `cargo install cargo-turbodot`.
2. Make the key your releases are signed with:

   ```sh
   cargo turbodot release-key moon-lander-key.pem
   ```

   Paste what it prints into your program. Keep the file out of the repository,
   in a folder that survives reinstalling your PC: another drive, a USB stick, a
   synced folder. In Storvald, **Settings**, **Signing keys** keeps that folder
   for all your programs. Nobody needs to read the file, and what is in it goes
   into no chat and no log.
3. Write the address in your program:
   `https://github.com/<you>/moon-lander/releases/download/stable`. The
   repository must be public, or nobody can download from it.
4. Give GitHub the key: in the repository, **Settings**, **Secrets and
   variables**, **Actions**, **New repository secret**, named
   `TURBODOT_RELEASE_KEY`, with all of the file's text. Or, with GitHub's `gh`:

   ```sh
   gh secret set TURBODOT_RELEASE_KEY < moon-lander-key.pem
   ```

   GitHub signs with it from then on, even if you lose the file, but never shows
   it again. With both gone, no program out there takes your next version.
5. Put
   [release.yml](https://github.com/nokola/storvald/blob/main/templates/turbodot-app/.github/workflows/release.yml) into
   `.github/workflows`, with your program's name in place of `my-project`. It
   builds for Windows, Linux and macOS.

**Each time**

1. Raise `version` in `Cargo.toml`.
2. Say in `CHANGELOG.md`, under `## <version>`, what changed: **What changed**
   shows that.
3. Push, then on GitHub: **Actions**, **release**, **Run workflow**.

**With no GitHub**: build with the next number, make the folder, and upload what
is in `dist` to the address in your program.

```sh
MOON_LANDER_BUILD=12 cargo build --release
cargo turbodot release --key moon-lander-key.pem --build 12 --out dist target/release/moon-lander
```

Built on each system, name each program with its own:
`windows-x64=moon-lander.exe linux-x64=moon-lander macos-arm64=moon-lander-mac`.

**Try it on your PC** before the first release, with `http://127.0.0.1:8000` as
the address in your program:

```sh
MOON_LANDER_BUILD=1 cargo build --release
mkdir -p try && cp target/release/moon-lander* try/
MOON_LANDER_BUILD=2 cargo build --release
cargo turbodot release --key moon-lander-key.pem --build 2 --out dist target/release/moon-lander
python -m http.server --directory dist 8000
```

Start the one in `try`: it offers build 2 within seconds.

<!-- question What does my program leave when it crashes? -->
On a PC two files in your program's folder (`%LOCALAPPDATA%\<title>` on
Windows), with nothing to turn on:

- `crash.txt`: when, the message, its place in the code and the way there.
- `log.txt`: the warnings and errors of the last run that had any
  (`log::warn!`, `log::error!`), yours and TurboDot's. Those of the run
  before are in `log.before.txt`.

To say so at the next start:

```rust
turbodot::take_crash_note(&turbodot::app_data_dir("TurboDot tour"))
```

- **The name** is your window's title.
- **You get the note once**, `None` after that. It is kept as
  `crash.before.txt`.
- **A thread of yours that panics** ends alone. Your program goes on, and once
  it is closed as usual that is no crash: its note is in `crash.before.txt`.
- **A logger of your own** set before `turbodot::start` gets the lines, and
  there is no `log.txt`.
- **On Android** both go to the phone's log, and a crash into the store's
  report.

<!-- question Where does work go that is the whole program's, and no page's? -->
Someone draws in your program and presses the home key. An hour later
the phone ends the program. Their drawing must be in a file by then.
Which page saves it? The page on screen may be the settings page, which
knows nothing of drawings. The drawing page may be three pages down the
back stack.

That work belongs to the program's state: the struct every page reaches
as `host.app`. In TurboDot the state hears what happens to the whole
program itself. It writes `App`:

```rust
impl turbodot::App for AppState {
    // The program goes to the background. The phone may end it after
    // this call, with no other.
    fn paused(host: &mut AppHost<'_, AppState>) {
        host.app.save_drawing();
    }

    // Once a frame, before every page's `frame`.
    fn frame(host: &mut AppHost<'_, AppState>, _dt_sec: f32) {
        host.app.step_autosave(host.device.now_secs());
    }

    // At a frame's end, after every page's `frame`. True: frames keep
    // coming with nobody touching the screen. Work a page started for
    // the state in that frame is in the answer too.
    fn needs_frames(host: &AppHost<'_, AppState>) -> bool {
        host.app.is_save_owed() || host.app.is_exporting
    }
}
```

A state with no such work says so in one line:
`impl turbodot::App for AppState {}`.

The functions take no `self`. The state is `host.app`, as in a page, and
the same `host` reaches the pages: `host.with_page::<ToastPage>(..)`
calls into a live page, `host.nav.go(..)` opens one, `host.platform`
shares a picture or opens a link, `host.device` reads the date and the
language, `host.device.screen()` is the screen, `host.device.now_secs()`
is the program's clock.

The calls, each with a default that does nothing:

- `gpu_ready(host, gpu)`: the GPU is there, once, before the first
  frame. *For:* state that lives on the GPU (a painting's texture).
- `frame(host, dt_sec)`: once a frame, before the pages.
  *For:* a model that takes another thread's answers, a timer.
- `needs_frames(host) -> bool`: asked at a frame's end, after the
  pages, when nothing else keeps frames coming. True keeps frames
  coming with nobody touching the screen. *For:* work that goes on
  over many frames, whoever started it: the state in its `frame`, or a
  page later in that same frame. It reads the state and does no work.
- `screen_changed(host)`: the window's size, a turn of the phone, the
  safe edges. *For:* what the state sized by the screen.
- `paused(host)` and `resumed(host)`: the program goes to the
  background and comes back. *For:* saving what the user would lose.
  `paused` comes after every page's `paused`.
- `quitting(host)`: a PC's window closes. *For:* the same save. It
  comes after every page's `quitting`.
- `focus_lost(host)`: a PC's window lost the keyboard. It comes after
  every page's `focus_lost`.
- `memory_low(host)`: the phone is short of memory. *For:* freeing
  what can be made again. The engine frees the cached pages itself.
- `image_shared_in(host, image)`: another app shared a photo into this
  one. *For:* opening it; no page asked for it.
- `idle_work(host) -> bool`: one short piece of work for when nothing
  moves and the user does nothing. *For:* work that would make a stroke
  stutter, such as compressing an undo history.

A page can keep a PC's window open to ask first: `Page::may_close(host)`
is asked when the person closes the window, before `quitting`. A page with
work that would be lost shows its question and returns false; its "yes"
calls `host.platform.close_window()`, which closes the window and asks
nobody again.

Every live page hears the six in the middle too (`screen_changed`,
`paused`, `resumed`, `quitting`, `focus_lost`, `memory_low`), also a
cached page that is not drawn. Three of them say something came back
or changed (`screen_changed`, `resumed`, `memory_low`): they reach the
state first and the pages right after. The other three say the user
left (`paused`, `quitting`, `focus_lost`) and go the other way: the
pages first, the state last. The state saves in those, and by then
each page has ended what a finger was doing on it (a line half drawn is
in the drawing the state saves). Each page does its own part there, so
the state never names a page for it. A collage page, in its
`impl Page`:

```rust
// No lift comes for a finger that is down when the program is sent
// away: one still counted turns the next finger's drag into a pinch.
fn paused(&mut self, _host: &mut Host<AppState>) {
    self.fingers.clear();
}
```

A test, or a host with a loop of its own, makes the same calls on the
program: `program.paused()`, `program.memory_low()`,
`program.gpu_ready(&gpu)`. `program.frame(..)` runs the state's frame,
then the pages'.

### When does the program stop drawing frames?

A still screen drawn 60 times a second drains a phone's battery.
TurboDot's loop draws no frame while nothing on screen can change, with
no code in your program. It keeps drawing while:

- a finger or a mouse button is down, and for a moment after any input;
- a page moves, or a lazy picture is still being decoded;
- the state's `needs_frames`, a page's or a widget's returns true;
- a second after the screen changed, and three after the program was
  sent away or came back.

Otherwise the loop first warms the pages marked `HINT_PRELOAD`
("How do I open a page with no slow first frame?"), then calls the
state's `idle_work`, a piece every few milliseconds until it returns
false, and waits for the user: a PC's loop for the system's next
event, a phone's for a touch. An input stops both until the loop waits
again.

A page that changes with time, and not with a touch, does its step in
`frame` and says in `needs_frames` whether it needs the next frame too.
A toast that hides its line after two seconds:

```rust
// Once a frame while the page is drawn: counts the line's time
// down, hides it at 0.
fn frame(&mut self, host: &mut Host<AppState>, dt_sec: f32) {
    if self.seconds_left <= 0.0 {
        return;
    }
    self.seconds_left -= dt_sec;
    if self.seconds_left <= 0.0 {
        host.ui.set_visible(NAMES.plate, false);
    }
}

// At a frame's end. True: frames keep coming with nobody
// touching the screen, here while a line shows.
fn needs_frames(&self, _app: &AppState) -> bool {
    self.seconds_left > 0.0
}
```

A page that waits for a thread of its own needs no frames meanwhile: the
thread wakes the window when it has something.

```rust
let (to_page, answer) = mpsc::channel();
let waker = host.waker();
std::thread::spawn(move || {
    let _ = to_page.send(best_move());
    waker.wake();
});
self.answer = Some(answer);
```

The page's next `frame` takes the answer:

```rust
if let Some(best) = self.answer.as_ref().and_then(|answer| answer.try_recv().ok()) {
    host.ui.set_text(NAMES.computers_move, best);
    self.answer = None;
}
```

Without the `wake` it would show at the next move of the mouse.

`needs_frames` is asked after every page's `frame` has run, so work
another page started for this one in that same frame is in the answer.
It reads the page and the state (`app`) and does no work. A widget
with code has the same pair: `frame(page, rt, dt_sec)` and
`needs_frames() -> bool`.

What you learned:

- Work of the whole program goes to the state's `App`, not to a page.
- The state reaches the pages through its `host`, as a page does.
- Each page hears a pause, a resume, a screen change and low memory
  itself, and does its own part.
- The loop stops drawing by itself; `needs_frames` returning true is
  how the state, a page or a widget says "not yet".
- A thread wakes it with `host.waker()`.

<!-- question How does a page get a photo from the gallery or the camera? -->
The page asks, and the same page hears the answer:

```rust
fn handle(&mut self, host: &mut Host<AppState>, event: PageEvent<Handler>) {
    match event.handler {
        Handler::AddPhoto => host.platform.select_image(), // or capture_camera()
        Handler::NoteText => {} // typing: the field keeps the text
    }
}

fn image_picked(&mut self, host: &mut Host<AppState>, image: Option<PickedImage>) {
    let Some(image) = image else { return }; // the user picked none
    host.ui.set_text(NAMES.photo_path, &image.path.display().to_string());
    self.photo = Some(image.path);
}
```

`PickedImage` is the program's own copy of the photo (`path`) and how
far it is turned in its file (`rotation_degrees`).

While the gallery is open, the phone may end your program. The page
that asked then comes back (previous recipe), still waiting, and hears
the answer in `image_picked` like any other time. There is no second
way to write for that case. That is why a debug build stops a page that
asks and would not come back: in a program that lists pages that come
back, list the asking page too.

The host carries the ask out and hands the answer back. A test does the
same with no phone:

```rust
program.tap(EDIT.add_photo, 2.0);
assert_eq!(program.take_platform_ask(), Some(PlatformAsk::SelectImage));
program.image_picked(Some(PickedImage { path: "pick.jpg".into(), rotation_degrees: 0 }));
```

You now know enough to make every page of a phone program come back
where the user left it, with the photo they were picking.

<!-- question How does a page ask for a folder or a file? -->
The page asks with a title for the dialog, and the same page hears the
answer:

```rust
fn handle(&mut self, host: &mut Host<AppState>, event: PageEvent<Handler>) {
    match event.handler {
        Handler::PickFolder => host.platform.pick_folder("Export the notes into"),
    }
}

fn folder_picked(&mut self, host: &mut Host<AppState>, folder: Option<PathBuf>) {
    let Some(folder) = folder else { return }; // the dialog was closed with no folder
    host.ui.set_text(NAMES.folder_path, &folder.display().to_string());
    self.folder = Some(folder);
}
```

On Windows, macOS and Linux the OS's own dialog opens over your window.
The user can make a new folder in it and pick that one. Your window
goes on drawing while the dialog is open: `handle` returns at once, and
`folder_picked` is called in a later frame.

A file works the same way: `host.platform.pick_file("Open a note",
&["md", "txt"])` shows the files with those extensions (an empty list
shows every file), and the page hears the answer in `file_picked`.

The dialogs come with TurboDot's cargo feature `dialogs`, which is on by
default. A build without it answers `None` at once, and so does Android,
which has no such dialog yet.

A test answers the ask itself, with no dialog:

```rust
program.tap(EXPORT.pick_folder, 2.0);
assert_eq!(program.take_platform_ask(), Some(PlatformAsk::PickFolder { title: "Export the notes into".to_string() }));
program.folder_picked(Some("exports".into()));
assert_eq!(program.ui().text_of(EXPORT.folder_path), Some("exports"));
```

<!-- question How does a page hear that a file changed? -->
Your page shows a file, and the user saves that file in an editor. Ask
for the folder it is in, and the page is told:

```rust
        fn loaded(&mut self, host: &mut Host<AppState>) {
            host.files.watch(&self.folder);
            self.show_plan(host);
        }

        fn files_changed(&mut self, host: &mut Host<AppState>, changed: &[PathBuf]) {
            // The folder itself in the list: look at everything again.
            if changed.contains(&self.folder.join("plan.md")) || changed.contains(&self.folder) {
                self.show_plan(host);
            }
        }
```

- **What it tells**: every file and folder in `folder`, and in the
  folders under it, that was written, made, renamed (both names) or
  deleted. The list says what to look at again, not what was done to it:
  a file in it may be gone by now.
- **When**: 50 milliseconds after the last write, and at most a quarter
  of a second after the first. A file saved in three pieces is in the
  list once, and a build that writes a thousand files makes a few calls.
- **The folder itself in the list** means: look at everything again. It
  comes that first time, and when Windows, macOS or Linux lost count,
  which it may when thousands of files change at once.
- **The first call comes when the watch has begun**, a few milliseconds
  after the ask, with the folder itself in the list. So a file saved
  while your page was opening is not missed.
- **It ends with the page.** A page that stays and wants no more calls
  `host.files.stop_watching(&folder)`.
- **No frame waits for the disk.** TurboDot watches on a thread of its
  own, started at the first ask: not even a network drive that is gone
  holds your window up. A window that draws nothing wakes for a change.

Watching comes with TurboDot's cargo feature `file_watch`, which is on
by default (the `notify` crate). A build without it, and Android, hear
of no change: the same code runs.

A test says what changed itself:

```rust
        program.files_changed(&[folder.join("plan.md")]);
        assert_eq!(program.ui().text_of(PLAN.plan), Some("Build a ship"));
```

<!-- question How do I delete a file so the person can get it back? -->
Put it into the PC's recycle bin. Ask first, and say so where there is none:

```rust
// Where there is no bin, it is gone for good.
let words = if recycle_bin::keeps(&self.level) { "Delete it?" } else { "Delete it for good?" };
```

Once the person said yes:

```rust
// A large folder takes seconds, so a thread does it.
let (to_page, put) = mpsc::channel();
let (level, waker) = (self.level.clone(), host.waker());
std::thread::spawn(move || {
    let _ = to_page.send(recycle_bin::put(&level));
    waker.wake();
});
self.put = Some(put);
```

And in `frame`, what came of it:

```rust
if let Some(put) = self.put.as_ref().and_then(|put| put.try_recv().ok()) {
    // `SaidNo`: to Windows' own question, for a file too large for the bin.
    let problem = if let Err(NotPut::Refused(why)) = put { why } else { String::new() };
    host.ui.set_text(NAMES.problem, &problem);
    self.put = None;
}
```

`use turbodot::recycle_bin;`: it is a feature of TurboDot, on by default.
Android has no bin.

<!-- question How do I play music? -->
Put the music's file into the program, give it a name, and ask for it
from a page:

```rust
pub static MENU_MUSIC: Music = Music::new("Menu", include_bytes!("../sounds/menu.wav"));
```

```rust
fn handle(&mut self, host: &mut Host<AppState>, event: PageEvent<Handler>) {
    match event.handler {
        Handler::Music(true) => host.sound.play_music(MENU_MUSIC),
        Handler::Music(false) => host.sound.stop_music(),
    }
}
```

Here the page's file has a `Toggle music`, so its handler carries the
switch's new side.

- **The file is inside the program**: `include_bytes!` reads it when
  the program is built, so a program that is one file needs nothing
  beside it. mp3, ogg (Vorbis) and wav play.
- **Write it as a `static`**, which is in the program once.
- **Music plays again and again** until `stop_music`, on every page.
  It fades in and out over half a second. Asking for another music
  fades from one to the other.
- **Asking again for the music that plays does nothing**, so a page may
  ask each time it shows.
- **How loud**: `MENU_MUSIC.with_volume(0.5)` is half the file's
  amplitude.
- **No frame waits for sound.** TurboDot opens the sound output on a
  thread of its own at the first ask, and reads the file a piece at a
  time.

Sound comes with TurboDot's cargo feature `sound`, which is on by
default (the `kira` crate). A build without it, and Android today,
plays nothing: the same code runs and nothing is heard. On Linux,
building with `sound` needs ALSA's headers (`libasound2-dev` on Debian
and Ubuntu).

A test needs no sound output: it reads what plays.

```rust
program.tap(MUSIC.music, 2.0);
assert_eq!(program.music(), Some(MENU_MUSIC));
program.tap(MUSIC.music, 3.0);
assert_eq!(program.music(), None);
```

`MENU_MUSIC.check_playable()` says in a test whether the file is one
this build plays.

<!-- question How do I show an SVG? -->
Name it in an Image, as a PNG:

```gogo
Image star source="res://assets/icons/star.svg", width=48, height=48
```

- **Sharp at any size.** The build turns the SVG into outlines, and the
  program draws them at the size the box shows them, on every screen.
  Many icons cost about what as many letters do.
- **Its own size** is the SVG's `width` and `height` (or its `viewBox`),
  for `size=hug` and `aspect=natural`.
- **The build needs TurboDot's `import` feature** on the build script's
  line: `turbodot = { …, default-features = false, features = ["import"] }`.
- **What outlines don't draw is refused** with a code that names the
  element and its line: a blur or any other filter, text, a picture
  inside. Flatten it in your editor, or keep that SVG as pixels with
  `svg = "picture"` in an `assets.toml`.

More: [SVGs are drawn as outlines](https://github.com/nokola/storvald/blob/main/docs/assets.md#svgs-are-drawn-as-outlines).

<!-- question How do I play an SVG that moves (a spinner)? -->
Say so on the Image's line:

```gogo
View page {
    Image spark 48x48, source="res://assets/spark.svg", color=#D97757, is_playing=true
}
```

- **The motion is the SVG's**: CSS `@keyframes` in its `<style>`, or
  SVG's own animation elements such as `<animateTransform>`. A picture
  that ends starts again.
- **Hidden, it costs nothing**: the clock stands and no frame is drawn.
- **On and off** as any value: `is_playing=$item.is_busy` in a row,
  `when busy { spark.is_playing = true }`, or from code
  `rt.set_prop(NAMES.spark, prop::IS_PLAYING, true)`. Off, the picture is
  at rest.
- **Once, or at another speed**: an anim plays the picture instead.
  `anim think for=spark, speed=2`, and `on:show=play(think)` on the
  Image, or from code `rt.play(&page, Anim::Think, Finish::Nothing)`.
- **Keep it small.** A picture that plays is drawn again each frame, at
  the size shown: a 48 epx spinner is cheap, a full-screen one is not.

More: [An SVG that moves](https://github.com/nokola/storvald/blob/main/docs/assets.md#an-svg-that-moves).

<!-- question How do I move one part of an SVG from my page? -->
Give the element an `id` in the SVG, and name it after `part.`:

```svg
<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 48 48" width="48" height="48">
  <circle id="core" cx="24" cy="24" r="8" fill="currentColor"/>
  <path id="rays" d="M24 4v8M24 36v8M4 24h8M36 24h8" stroke="currentColor" stroke-width="3"/>
</svg>
```

```gogo
anim wave {
    spark.part.rays.rotate from=0, to=90, duration=0.6, easing=cubic_out
}
View page {
    Button turn on:activate=play(wave) {
        Image spark 48x48, source="res://assets/spark.svg", part.core.opacity=0.5
    }
}
```

- **The words** are `opacity`, `rotate`, `scale`, `scale.x`, `scale.y`,
  `translate.x` and `translate.y`: on the Image's line, in a `when`, or
  in an anim after the Image's name.
- **A part turns about its own middle.** Write `transform-origin` on the
  element in the SVG for another point.
- **Your page wins.** Where the SVG's own animation moves the same
  part, your `rotate`, `scale` and `translate` take the place of that
  move.
- **An `id` such as `left-eye`** goes in quotes:
  `part."left-eye".opacity=0.5`.
- **A misspelled `id` is a warning of the build** (G4008), which lists
  the ids the file has.

<!-- question How do I show one icon in many colors? -->
Draw it in `currentColor`, and give the Image a `color=`:

```svg
<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" width="24" height="24">
  <path d="M12 3l9 18H3z" fill="none" stroke="currentColor" stroke-width="2"/>
</svg>
```

```gogo
Row tools spacing=8 {
    Image warn 24x24, source="res://assets/icons/warn.svg", color=#E51400
    Image note 24x24, source="res://assets/icons/warn.svg", color=accent
}
```

A shape with a color of its own keeps it. With no `color=`, the
`currentColor` shapes are black.

<!-- question How do I name a picture or a sound in Rust? -->
Put a file named `assets.toml` at the top of the crate's `assets/`
folder. It can be empty. Every picture and sound in `assets/` then goes
into the program with a Rust name: `assets/icons/star.svg` is
`ui::assets::icons::STAR`, an `ImageKey`.

```rust
fn loaded(&mut self, host: &mut Host<AppState>) {
    host.ui.runtime.set_prop(ui::forest_page::NAMES.badge, prop::SOURCE, ui::assets::icons::STAR);
}
```

- **A renamed or deleted file stops the build** where code names it,
  instead of an empty place on the screen.
- **A sound's name is its bytes** (`&'static [u8]`), for
  `Music::new("Theme", ui::assets::music::MAIN_THEME)`.
- **Each folder is a module, each file a constant in capitals**; spaces
  and dashes become `_` (`Main Theme.mp3` is `MAIN_THEME`).

More: [Every asset has a Rust name](https://github.com/nokola/storvald/blob/main/docs/assets.md#every-asset-has-a-rust-name).

<!-- question How do I change how a file is imported? -->
Write the setting in an `assets.toml`: at its top for a whole folder, in
a `[[rule]]` for the files a pattern matches, or in one file's own
entry.

```toml
# assets/assets.toml
loading = "lazy"

[[rule]]
files = "icons/*.svg"
loading = "eager"

[file."icons/sky.svg"]
svg = "picture"
```

- **The settings**: `svg` (`"outlines"` or `"picture"`),
  `picture_scales`, `loading` (`"eager"` or `"lazy"`, as an Image's
  `loading=`), `load_group`.
- **The nearest place wins, one setting at a time**: the file's own
  entry, then the last rule that matches it, then the top of that
  `assets.toml`, then the folders up, then TurboDot's default.
- **See where each one came from**: `cargo turbodot assets why
  assets/icons/sky.svg` prints each setting with its `file:line`.
  Storvald shows the same lines above a file you open, each one TOML
  you can copy into an `assets.toml`.

More: [The settings](https://github.com/nokola/storvald/blob/main/docs/assets.md#the-settings) and [Which setting
wins](https://github.com/nokola/storvald/blob/main/docs/assets.md#which-setting-wins).

<!-- question How do I load a level's art behind a loading screen? -->
Put the level's pictures in a load group, in an `assets.toml` of their
folder:

```toml
# assets/levels/forest/assets.toml
load_group = "forest"
```

The build names the group `ui::load_groups::FOREST`. A loading page asks
for it, shows how far it is, and opens the level once it is loaded:

```rust
#[derive(Default)]
pub struct ForestLoadingPage {
    shown: Option<GroupProgress>,
}

impl Page<AppState> for ForestLoadingPage {
    const PAGE: &'static BuiltPage = &ui::forest_loading_page::PAGE;
    type Handler = ui::forest_loading_page::Handler;

    fn loaded(&mut self, host: &mut Host<AppState>) {
        host.assets.load_group(FOREST);
    }

    fn frame(&mut self, host: &mut Host<AppState>, _dt_sec: f32) {
        let progress: GroupProgress = host.assets.group_progress(FOREST);
        if self.shown != Some(progress) {
            self.shown = Some(progress);
            host.ui.set_text(ui::forest_loading_page::NAMES.progress, &format!("{} of {} pictures", progress.loaded, progress.total));
        }
    }

    fn group_loaded(&mut self, host: &mut Host<AppState>, _group: LoadGroup) {
        host.nav.go(ForestPage);
    }

    fn handle(&mut self, _host: &mut Host<AppState>, _event: PageEvent<Self::Handler>) {}
}
```

- **No frame holds.** The pictures are decoded on a thread, and each
  frame puts them on the GPU for a few milliseconds, one at least.
- **`group_loaded` comes once**, to the page that asked, at the start
  of the frame after the last picture is on the GPU.
- **`host.assets.unload_group(FOREST)`** frees the forest's pictures
  when the level ends, each once no page shows it.
- **A picture shown before its group was asked for still shows**, as
  its `loading` says, and the log names the group.

More: [Load groups](https://github.com/nokola/storvald/blob/main/docs/assets.md#load-groups-load-a-levels-art-together).

<!-- question How does a page read today's date, or the device's language? -->
From its host, where it uses the fact:

```rust
fn show(&mut self, host: &mut Host<AppState>) {
    let today: LocalDate = host.device.local_date();
    let name: String = format!("note-{}-{:02}-{:02}", today.year, today.month, today.day);
    host.ui.set_text(NAMES.name, &name);
}
```

`host.device` answers six facts: today's date (`local_date`), the
device's language (`system_language`), its memory (`system_memory_mb`),
its OS (`os`), whether its screen takes fingers (`is_touch_device`) and
how far apart the two presses of a double click may be
(`double_click_time`; gogo's own double clicks follow it by themselves).
Each call asks the device, so a page keeps no copy: a program left open
past midnight names tomorrow's note with tomorrow's date.

A test fixes the facts, so a name made from the date is the same every
run:

```rust
program.set_device(Arc::new(FixedDeviceFacts {
    local_date: LocalDate { year: 2031, month: 1, day: 2 },
    ..FixedDeviceFacts::default()
}));
```

A program no test handed a device reads 1970-01-01, English and no
fingers. In a window (`start`, `Loop`), pages read the real device.

The screen and the clock are read through `host.device` too, each as
one call:

- `host.device.screen()` is the screen every page is laid out against:
  its size in device pixels (`size_px`), device pixels per epx
  (`px_per_epx`), the view's size in epx (`view_epx`) and which way a
  phone is held (`orientation`). A page that makes a texture as big as
  the window reads its size here.
- `host.device.safe()` is the safe edges in epx, the same numbers
  `padding=safe` uses: a cutout's insets, with the bottom raised over
  the system bars and a risen keyboard.
  `host.device.screen().safe_epx` is the cutout alone.
- `host.device.now_secs()` is the program's clock, and
  `host.device.last_input_secs()` the clock at the user's last touch,
  key or wheel turn.
- `host.device.rest_secs()` is how long the user has rested: the
  seconds since that last input, and 0 while a finger is on the screen
  or a mouse button is held. Work that must not run under a finger
  waits on it: a finger held still sends no input.
- `host.device.mods()` says which of Shift, Ctrl and Alt are held now,
  and `host.device.mouse_at()` where the mouse is in the window (`None`
  while it is outside). A page reads both in its `frame`, for a look that
  lasts while a key is held: no event says that Ctrl alone went down, and
  none comes while the mouse is at rest. A frame comes when one of the
  keys goes down or up. In a test: `program.set_mods(Mods::CTRL)`.

`host.device` is a field of the host, like `host.ui` and `host.app`, so
a page reads the screen while it holds its nodes for writing:

```rust
fn show_size(&mut self, host: &mut Host<AppState>) {
    let PageUi { page, runtime, .. } = &mut *host.ui;
    // `host.device` is a field apart from `host.ui`: read with
    // the page's nodes held.
    let size_px: WholeSizePx = host.device.screen().size_px;
    self.text.clear();
    let _ = write!(self.text, "{} x {} px", size_px.w, size_px.h);
    runtime.set_text(page, NAMES.size, &self.text);
}
```

A page that keeps something sized for the screen writes
`Page::screen_changed`, which runs when a fact of the screen changed,
with the new screen already in `host.device.screen()`. The program's
state has the same four calls on its own host. With no window (a test)
the screen is made of the frame's size, and a test sets a measured one
with `Program::set_screen`.

What a page asks the device to do (a photo, a save, a link) is
`host.platform`, in the recipe above.

<!-- question How does a page switch the app's language? -->
A settings page has a row per language. Its code says which one, and
the engine does the rest:

```rust
match event.handler {
    Handler::German => host.language.set(Some("de")),
    Handler::PhoneLanguage => host.language.set(None), // the device's language
}
```

For that, the app says once, at its start, where a language's texts come
from:

```rust
program.set_translations("en", |tag| match tag {
    "de" | "de-DE" | "de-AT" => Some(german_texts()),
    _ => None, // no texts for it: pages show their files' own
});
program.set_language(saved_pick.as_deref());
```

The function gets a language's tag as a device says its own (`de`,
`pt-BR`) and returns that language's table (`Locale::build`, in "How do
I translate my UI" below), or `None`. Which table serves a tag is the
function's own rule. `"en"` is the language the pages' files are written
in. `set_language` hands over the pick the app saved with its settings:
the engine keeps none between runs. With no pick, pages follow the
device's language.

At a switch the engine does three things, in this order:

1. It loads the font the language's script needs (Arabic, Japanese,
   Thai). A language the page fonts cover loads none.
2. It hands every page the texts: each `text=/key` shows the new
   language in this frame.
3. It calls `language_changed` of every live page, also one that is not
   drawn. That is where a page writes again the texts its code put
   together:

```rust
fn language_changed(&mut self, host: &mut Host<AppState>) {
    let count: String = self.count_text(host); // "2 notes", in the new language
    host.ui.set_text(NAMES.count, &count);
}
```

Without step 3 a text from code stays in the old language until the
page is opened again. Without step 1 before step 2, the first frame in
Japanese draws boxes.

- `host.language.picked()` is the language last asked for (`None`: the
  device's); `host.language.shown()` the one pages show (`None`: the
  files' own texts).
- A page that writes another language than the one shown (a list that
  names each language in its own script) loads those fonts itself, in
  its `loaded`: `host.fonts.load_script_font("ja", false)`. `false`
  stops it from reading every font of the device when the script's known
  file is missing (hundreds of ms on a phone); that row then shows
  boxes.

<!-- question How do I make a column fill a phone but stop at a maximum on wide screens? -->
The web's centered-column shape (`width:100%; max-width:N; margin:auto`),
WPF's `MaxWidth` on a stretched panel. In gogo the cap goes on a `fill`
axis, and the side is written out (D245):

```gogo
Layers {
    Column page width=fill, max_width=380, halign=center {
        Label title text="Settings"
        Button done text="Done"
    }
}
```

On a phone narrower than 380 the column fills edge to edge, exactly like
plain `fill`. On anything wider it stops at 380 and centers — by pure
width math, no per-screen-class poses. The side (`halign=center`, or
left/right) says where the leftover space goes when the cap binds. It is not
required: with no side written the column centers, as WPF does.

On a stack's own stacking axis (a width cap in a `Row`, a height cap in a
`Column`) a cap on a `fill` axis is refused (G1002: the slot is the frame
there) — cap the stack itself. Margins
inset the measuring space, and rigid content wider than the cap is cut at
it (the cap is a hard edge, the same as the hug cap).

<!-- question How do I show a file's path with a button right after it? -->
Give the path's Label `clip_text=path` and no width:

```gogo
View v {
    Row width=fill, spacing=4 {
        Label path text="FanRust/crates/app/ui/effect_select.gogo", clip_text=path
        Button copy text="Copy"
        gap fill
        Label done text="78%"
    }
}
```

The path is as wide as its words, and "Copy" sits right after it. In a narrow window the path is the first to give way: it loses folders from its middle (`FanRust/…/ui/effect_select.gogo`), so its file name and the button stay in view. `clip_text=end` cuts any other text the same way, at its end.

A cut Label is as wide as its words only in a `Row`. In a `Column` or a tile it asks for no width and is cut to the room it gets, so a long caption never widens its tile.

<!-- question How do I make a box scroll when its content is too tall (a menu)? -->
Give the exact size to a `Scroll` — a Scroll axis is allowed to be smaller
than its content (that's its whole job); any other exact-size box cuts off
what does not fit. A Scroll pans down only unless `allow=` says
otherwise, and its width is a box's width like any other, so a menu hugs
its width and pans down:

```gogo
Scroll halign=center, valign=center, height=100, width=hug {
    Column menu spacing=12 {
        Button text="Ok"
        Button text="hello"
        Button text="hello1"
        Button text="hello2"
        Button text="hello3"
    }
}
```

The centering moved to the Scroll — it is the 100-tall box now; the Column
inside takes the viewport and scrolls past it (touch pan, fling, springy
edges — see "How do I let a list scroll under the notch?" for insets). A
height that hugs too leaves nothing to scroll, and the build warns (G1021). For selectable
rows use a `List` instead; it scrolls itself and must not sit in a `Scroll`.

Don't know how tall the menu should be? Cap the hug instead of picking a
number — the box grows with its content, then scrolls (D138):

```gogo
Scroll halign=center, valign=center, width=hug, height=hug, max_height=300 {
    Column menu spacing=12 {
        Button text="New Game"
        Button text="Continue"
        Button text="Settings"
    }
}
```

Two more words tune the axes: `allow=horizontal` (or `both`) names the
sides that pan outright (a strip of pictures that pans sideways; a Scroll
that pans down only, the default, holds its content to its width, so text
with `wrap=true` wraps on screen and one line too long to wrap is cut at
the edge on its own), and `bars=never`
hides the scroll bar while the axis keeps panning — the handheld look.
Without it the bar lies over the content while the mouse is there, so
nothing moves when it comes or goes; `bars=reserve` puts it beside the
content, in room of its own. `scrollbar_side=top` puts a strip's bar over it
in place of under it (a `Tabs` has it there with no word).

<!-- question How do I center a control? -->
`halign` and `valign` — and they work the same on a free layer
(`Layers`) and inside containers (`Column`, `Row`,
`Panel`, `Scroll`), with one exception: along a stack's own line (`valign`
in a `Column`, `halign` in a `Row`) they do nothing:

```gogo
Layers page {
    Panel dialog halign=center, valign=center, background=panel,
            corner_radius=8, padding=16 {
        Label text="Centered both ways", font_size=15, font_color=text
    }
}
```

```gogo
Column spacing=8 {
    Label title text="brush", font_size=15
    Button okButton halign=center, text="OK", min_width=120
}
```

`halign` takes `left/center/right`, `valign` takes `top/center/bottom` —
they only say *where*; *how big* is the `width`/`height` triad in the
previous recipe (`halign=center, width=fill` is an error — fill leaves
nothing to position). And these place the *control*; `horizontal_alignment`
in the next recipe places *text* inside its box.

<!-- question How do I line up a small text with a large one? -->
`valign=baseline` on each text of the Row: their letters stand on one line,
whatever the font sizes. A button, a field and a picture can say it too (a
picture stands with its bottom on the line).

```gogo
Row spacing=8 {
    Label title text="Boss fight", font_size=20, valign=baseline
    Label status text="busy", font_size=12, valign=baseline
}
```

`valign=center` puts the middles of the two boxes on one height, so the small
letters end over the large ones' line.

<!-- question How do I center or wrap text? -->
`horizontal_alignment` / `vertical_alignment` place the text inside the
Label's own box (WPF `TextAlignment`, plus the vertical centering WPF rows
give you for free):

```gogo
Label caption text="fullscreen", font_size=12, horizontal_alignment=center
Label rowLabel text="save + share", font_size=15, min_height=48, vertical_alignment=center
```

Wrapping is `wrap=true` (WPF `TextWrapping="Wrap"`). A wrapping
Label needs a width to wrap against — its own `width=` (a number or `fill`),
a container that stretches it, or `max_width=fill` on a hugging box (wrap at
the screen). A `min_width` is only a floor, the text does not wrap at it:

```gogo
Label blurb text="A longer description that wraps onto several lines",
    font_size=13, min_width=180, wrap=true
```

A Label that hugs its own width (`width=hug`, or `halign=` and no width),
or sits in a `Row` with no width word, renders its wrap-text single-line at
its full text width (hug = natural size, D254). `wrap=true` beside
`width=hug` with no `max_width` is linted (G1004).

A Button, a Check, a Radio and a Toggle fold the text on their line the
same way, and each grows as tall as its lines:

```gogo
Button saveCopy text="Save a copy to the gallery", wrap=true, width=140
```

<!-- question How do I add margins? -->
WPF `Margin` splits into three tools, by intent:

- **Space between siblings** — `spacing` on the panel: `Column spacing=8`.
- **Breathing room around content** — `padding` on a `Panel` (or a button).
  A `Panel` with `padding` and no `background` draws nothing — the
  transparent margin wrapper:

```gogo
Panel padding=12 {
    Label text="12 epx of air on every side", font_size=15
}
```

  A `Layers` (and the `View` root) takes `padding_*` directly — free
  placement is gogo's own math, so the air folds into every child's
  placement with no wrapper at all:

```gogo
Layers padding_left=10, padding_right=10 {
    slot track width=fill, height=20, valign=center { ... }
}
```

- **Air around a free child** (under `Layers`) —
  `margin=N`, or per-edge:

```gogo
Layers body {
    Column fileOps valign=bottom, margin_left=40, margin_bottom=90 {
        Button openButton text="Open"
        Button saveButton text="Save"
    }
}
```

Margins bind to the edges the alignment touches: both on a filled axis, the
near edge otherwise. On a centered axis a per-edge margin shifts the box by
half of itself (`margin=N` adds none there). A Column, a Row, a `choice`,
a Flow, a Grid, Tiles and a List place their children themselves and
refuse margins on them (G1014) — `spacing`/`padding`/`gap` own that job,
and the error will point you back here. The one body of a Scroll takes
margins.

<!-- question How do I put extra space between two stack children? -->
`spacing=` is uniform — the same air between EVERY pair. For a one-off
break (a bigger gap between groups, or "push the rest to the far edge"),
drop a `gap` in:

```gogo
Column spacing=8 {
    Label title text="Brushes"
    gap 12                       // fixed: 12 epx, on top of any spacing
    Row { ... }
}
Row {
    Label caption text="Size"
    gap fill                     // elastic: takes the leftover space
    Button close text="X"
}
```

`gap` is a structure word (lowercase, like `row`/`skip`): it takes one size
word and nothing else — no name, no props, no children. Space you need to
address (style, animate, collapse from a `when`) is a layout element — use
a real node instead. Row/Column only; in a `Flow` use `spacing=`, in a
`Grid` size the tracks, under `Layers` position with margins.

<!-- question How do I make a button size to its content? -->
You don't have to — gogo buttons do it (WPF behavior):

```gogo
Button settingsRow {
    Panel padding=6 {                       // measured air — WPF Padding
        Row spacing=6 {                     // passive content never steals the press
            Image source="res://icons/settings.png", min_width=32, min_height=32
            Label text="settings", font_size=12, vertical_alignment=center
        }
    }
}
```

The button's minimum becomes the content's (6+32+6 tall here, icon+text+air
wide) and follows it live. Rules of thumb: `min_width`/`min_height` merge via
max; an exact size (`width=50`, `50x90`) clamps its axis — content never
grows it. Air works both ways (D242): `Panel padding=N` and positive
placement margins both count into the derived minimum — the empty space you
declared is space the button reserves. Negative margins mean "stick out past
the edge on purpose": the part that hangs out comes off the derived
minimum, never below zero. See REFERENCE "Button content
sizing".

<!-- question How do I overlay controls (layers)? -->
Put them in a `Layers`: children stack in declaration order — later = on
top — and each child places itself with the usual `halign`/`valign`/`width`/
`margin` words:

```gogo
$shade = #000000B0      // black, and see-through by its last two digits

Layers screen {
    Image photo source="res://photo.png", width=fill, height=fill
    Rectangle scrim color=$shade, width=fill, height=fill   // darkens below
    Panel toast halign=center, valign=top, margin_top=20,
            background=panel, corner_radius=6, padding=10 {
        Label text="Saved!", font_size=15, font_color=text
    }
}
```

The layer host is a `Layers` (the `View` root and a `Panel` stack their
children the same way) — a `Column`/`Row`
would lay the children out in a line instead of letting them stack.

<!-- question How do I show one painting or world behind several pages (a backdrop)? -->
Make it a page of its own, the **backdrop page**, and tell TurboDot once
(`host.nav.set_backdrop(BoardPage)` in the first page's `loaded`). It is
outside the back stack and lives as long as the program.

A page that shows it says so in its own file, in a `page` block:
`backdrop` first, then the page's root.

```gogo
page {
    backdrop
    View penPage {
        Row halign=center, valign=bottom, padding=16, spacing=8 {
            Button help text="Help"
            Button done text="Done"
        }
    }
}
```

What TurboDot does with that line:

- It draws the backdrop page once, at the bottom, and never moves or
  fades it: a root that slides in moves only itself.
- The page is drawn straight on the backdrop. Pages under it on the back
  stack are not drawn from its first frame, and the page under it comes
  back (its `back_enter`) when it leaves. So a menu can open a page on
  the backdrop: the menu is hidden, the backdrop shows, and Back returns
  to the menu.
- While no drawn page says `backdrop`, the backdrop page is not drawn.
- A touch goes to the page first. A page that says `const
  TAKES_EVERY_TOUCH: bool = false;` lets a touch its nodes do not take go
  on to the backdrop page (a stroke on the painting, a drag in the
  world). A page that does not say so keeps every touch.

A page on the backdrop writes no `const KIND`: it is a fullscreen page.
A dialog over it stays `PageKind::Overlay` and shows the page that
opened it. Another page reaches the backdrop page with
`host.with_backdrop(|board: &mut BoardPage, host| …)`. `with_page`
reaches it too while no other live page is a `BoardPage`.

`examples/backdrop` in the repository is a whole program in this shape:
a board, a home page on it, a list that covers it, a page opened from
the list that is on the board again, a dialog, and the split page of
the next recipe.

<!-- question How do I show the backdrop in one box of a page, not the whole window? -->
Say a photo editor has a clone tool: the photo you copy from on the
left, the painting you copy onto on the right. The painting is the
backdrop page, and the pages around it say `backdrop`. On this page it
has to fit the right pane only. Laid out over the whole window, its
left part sits under the photo, and a finger on the photo lands on the
painting.

Name the pane on the `backdrop` line:

```gogo
page {
    backdrop in=paintingPane
    View clonePage {
        Row width=fill, height=fill {
            ChildPage photoPane page="photo.gogo", width=fill(2), height=fill
            Layers paintingPane width=fill(3), height=fill
        }
    }
}
```

That one word does three things for you:

- TurboDot lays the backdrop page out in `paintingPane`'s rectangle,
  on whole device pixels, so its picture is sharp. A box beside it (a
  child page here) meets it on the same pixel, with no gap.
- A finger outside `paintingPane` does not reach the backdrop page.
  Inside it, the backdrop page's box gets the place measured from its
  own corner (`at`) and from the window's (`window`, `window_px`).
- When the box moves, the backdrop moves in the same frame: a `when`
  that seats the box elsewhere as the screen turns, or code that writes
  its size in a handler or in `after_layout`.

While the box is gone or hidden, the backdrop page is not drawn and
takes no touch. It stays still while the page's root slides in: the
box at rest counts. A page with bare `backdrop` over this one has the
backdrop in the whole window again.

A name that is not a box of the page's own file is a build error. With
`backdrop in=painting` in the page above, saved as `page.gogo`:

```text
page.gogo:2: error G7025: `backdrop in=painting`: no box named `painting` in this page's file — `in=` names a box written in the page's own root (a part of a widget is written in the widget's file)
```

A page that shows the backdrop's type a second time, in a child page
(the left pane of the split page in `examples/backdrop`), has two live
pages of one type: `host.with_backdrop` reaches the backdrop page,
`host.with_child_page` the other.

<!-- question How does the page on top hear the backdrop page? -->
Say the backdrop page is a painting with an eyedropper. On the main
screen, a color picked from the painting is the brush's color. On an
effect page opened over the main screen, the same pick is the effect's
color, and the brush must not change. The painting does not know which
page shows it.

The backdrop page says what it tells, in its `page` block:

```gogo
page {
    signal marked
    View boardPage {
        Button mark text="Mark", halign=center, valign=center
    }
}
```

Its code raises the signal: `host.emit(Signal::Marked)`.

A page that wants to hear it says so on its `backdrop` line, with the
backdrop page's file and a handler:

```gogo
page {
    backdrop page="board_page.gogo", on:marked=BoardMarked
    View home {
        Button tools text="Tools"
    }
}
```

The page's `handle` gets `Handler::BoardMarked`, on the page's root.
A signal that carries a value (`signal picked(u32)`) brings it along,
typed (`Handler::BoardPicked(7)`).

Here is who gets it, with the pages of `examples/backdrop`:

- On the home page alone, the home page gets the board's signal.
- Open the pen page over it (its file says `backdrop` too): now only
  the pen page gets it. The home page under it gets nothing.
- Close the pen page: the home page gets it again at once, while the
  pen page is still sliding away.

The rule: the page on top gets it. A page on top whose `backdrop` line
wires no signal (the split page) hands it to nobody, not to the page
under it either.

`page=` is there because the program's code picks the backdrop page
(`host.nav.set_backdrop`), so the build could not tell otherwise which
signals it has. With the file named, a misspelled signal does not
build. With `on:markd=` in the page above, saved as `page.gogo`:

```text
page.gogo:2: error G7024: `on:markd`: the backdrop page has no signal `markd` — `board_page.gogo` declares `marked`
```

<!-- question Should a part be a page or a widget? -->
A part of a screen with its own file and its own code can be written
two ways: as a **widget** the page's file places, or as a **page** of
its own that sits in a box of another page (a child page, next recipe).

Write a widget unless one of these holds:

1. **The user goes to it and leaves it.** It slides in, the back key
   leaves it, it is on the back stack. That is a page.
2. **Making it is heavy, or nothing of it may stay in memory.** A dialog
   with pictures and GPU work made a moment after the program starts; a
   splash only the first run shows. A widget is made with its page, at
   every start. A page is made when the code says, and freed whole.
3. **Its code needs the program.** A widget's code reaches its own
   nodes. A page's code reaches the program's state, opens pages, hears
   the back key and draws with the GPU.

What each is:

| | Widget | Page |
|---|---|---|
| Written | `widget EditBar { … }`, placed by a line of a page's file | its own file and struct, set by code |
| Made | with its page | when code says; freed when it leaves |
| Nodes | in its page's tree: one layout, one draw list | its own tree, layout and draw list |
| Tells its parent | `signal`, wired on the line that places it | `signal`, wired on its `ChildPage` line |
| Its parent tells it | a call on its struct (`self.widgets.toolbar`) | `host.with_child_page(…)` |
| Its code reaches | its own nodes | the program (`Host`) |
| Size | takes part in its page's layout | fills its box |

A widget that is hidden costs little: with `visibility=gone` gogo lays
out and draws nothing of it. Its nodes are still made with the page. So
"it is not always shown" is no reason for a page; "making it is heavy"
is.

<!-- question How do I show a page inside another page (a child page)? -->
Some parts of a screen are pages in their own right: a tool strip two
screens share, a dialog the program makes a moment after it starts, a
splash only the first run shows. Each has its own `.gogo` file, its own
struct and its own handlers. Written as a widget, such a part is made
with its page at every start, whether it shows or not.

Make it a **child page**. The parent page's file has a `ChildPage` box
where the part goes. The box names the child page's file, and wires
what the parent wants to hear from it:

```gogo
View homePage {
    // Empty: the page's code sets the splash in it on a first run.
    ChildPage welcome page="welcome.gogo", width=fill, height=fill,
        on:start_pressed=StartPressed
    Row bar valign=bottom, padding=16, spacing=8 {
        Button paint text="Paint"
        Button open text="Open"
    }
}
```

The child page's file says what it tells its parent, in its `page`
block:

```gogo
page {
    signal start_pressed
    View welcomeRoot {
        Button start text="Start"
    }
}
```

The parent page's code sets the child page into the box when it wants
it (in `loaded`, in a handler, when a timer runs out):

```rust
host.nav.set_child_page(NAMES.welcome, WelcomePage);
```

It takes the child page out when it is done with it. Here that is in
`handle`, where the box's `on:start_pressed=` line sends the signal:

```rust
// The splash's signal: the home page takes it away.
Handler::StartPressed => host.nav.remove_child_page(NAMES.welcome),
```

The child page's code raises its signal. It names no page it sits in:

```rust
Handler::Start => host.emit(Signal::StartPressed),
```

What TurboDot does:

- It lays the child page out in the box's rectangle and draws it at the
  box's place in the file: over what the file writes before the box,
  under what it writes after. Here the bar's two buttons stay on top of
  the splash. A press on one of them is the button's; a press beside
  them is the child page's.
- The child page shows and hides with its box, and moves and fades with
  it. A box that is gone or hidden draws no child page, and that page
  takes no touch, gets no `frame` and is not asked `needs_frames`. It
  hears `covered` when its box stops being drawn and `show` when it is
  drawn again, and it stays laid out: a dialog made ahead in a hidden
  box shows at once.
- `remove_child_page` calls the child page's `left`, then frees it. A
  field of the child page commits first, as on a page that leaves. A
  page set in a box that holds one takes its place the same way. A child
  page nobody takes out lives as long as its parent page.
- A run that sets no child page makes nothing of it: no nodes, no
  struct, no picture.

The two pages talk these ways:

- **The child page tells its parent** with a signal (`host.emit`). The
  parent's `handle` gets the handler its `ChildPage` line wires, once
  the child page's function has returned and before pages are laid out.
  A signal carries a value when its line says so:
  `signal picked(i32)` reaches the parent as `Handler::Picked(7)`. A
  signal the line does not wire goes nowhere.
- **The parent calls its child page** at once:
  `host.with_child_page(NAMES.welcome, |page: &mut WelcomePage, host| page.greet(host, "Hello"))`.
  It allocates nothing: a parent may do it every frame.
- **A child page in a row of a `repeat`** (an open file in a pane, a page
  a tab) has a box that wires no signal. It calls its parent at once:
  `host.with_parent_page(|desk: &mut DeskPage, host| desk.open_note(host, "Trip"))`.
- **Any page calls any other** at once, by its struct:
  `host.with_page::<ToastPage>(|toast, host| toast.say(host, "Saved"))`.
  A page whose own function is running is not reached: the call returns
  false.

`page=` types the box by its file: code that sets the page of another
file into it does not build. A `ChildPage` with no `page=` takes any
page, and so does any other node (`Panel splashBox`); such a box wires
no signal.

A box that shows one of several pages, a page a tab, keeps the others
asleep: "How do I show a page a tab, and keep each as it was left?".

Two boxes with nothing drawn between them have one place in the paint
order: the child page set first is under the one set later.

In `examples/notes` the footer is a child page of two pages: the home
page wires its `sample_added` signal, the edit page wires none.

<!-- question How do I open a page with no slow first frame? -->
A page's first open is its slowest. Its nodes are made, its text is
shaped and its letters are drawn for the first time, its pictures are
decoded. On an old phone that is a frame several times as long as the
others, and the page's slide starts late.

Do that work before the user asks for the page. It takes two lines.

**Make the page ahead.** A cached page (`CachedPage`) can be made
before its first open. The first page's `loaded` does it:

```rust
// Made now, opened later: that open finds its nodes built.
host.nav.preload_if_cache_enabled(HelpPage);
```

**Mark the page.** One line in the page's `impl` tells TurboDot to warm
the page while it waits:

```rust
impl CachedPage<AppState> for HelpPage {
    const PAGE: &'static BuiltPage = &PAGE;
    type Handler = Handler;
    // While the page waits unseen and the user rests, the engine
    // shapes its text and loads its pictures.
    const HINT_PRELOAD: bool = true;
```

The page opens as any page does, `host.nav.go(HelpPage)`: TurboDot
shows the one made ahead.

What TurboDot does with a marked page that is alive and not drawn:

- It lays the page out for the screen, as it does every live page.
- While nothing moves and the user does nothing, it shapes the page's
  texts, draws their letters and sends them to the GPU. It works in
  pieces of 2 ms, a few milliseconds apart, and stops at an input: a
  touch waits for one piece at most.
- It decodes the page's pictures on the decode thread, also the ones
  no line marks `loading=lazy`, and uploads them in the same 2 ms
  pieces. No frame decodes or uploads a picture of a marked page that
  is not drawn.
- When the page is laid out again (the language changed, the phone was
  turned, the page's code wrote to it), it warms what is new.

The page's first frame then finds its text and its pictures ready.
What the page's own code does when it shows still runs in that frame:
a text that `show` writes is new at each open.

A dialog that is a child page is warmed the same way. Set it ahead
into a box that keeps its room and draws nothing, and mark its page:

```gogo partial
// Not drawn until code shows the box. The dialog is laid out in the
// box's rectangle all the while.
ChildPage picker page="picker.gogo", width=fill, height=fill,
    visibility=space_only
```

A box that is `gone` gives its child page no room: that page is laid
out when the box first shows, and nothing of it is warmed before.

When to mark a page:

- Mark the pages a user opens often and expects at once. A page opened
  once a month can pay for its first open.
- A marked page costs memory while nobody sees it: its pictures are on
  the GPU, and its letters take room in the letters' texture. When
  that texture is full, warming stops for the page; what is left is
  drawn at its open.
- On a phone with little memory, say
  `host.nav.set_page_cache_enabled(false)` at the start. Then
  `preload_if_cache_enabled` makes no page, and nothing is warmed for
  it.
- A page that is not marked is never warmed, made ahead or not.
- A host with a loop of its own calls `program.warm_piece(..)` between
  its waits, until it returns false.

<!-- question How do I build a full-screen dialog? -->
Root children place freely (`View` is the root keyword — no wrapper, ever),
and input surfaces are DECLARED: the plate that blocks what's behind it says
`interactive=true`, and any region that must swallow stray taps gets an
invisible catcher. Nothing blocks by accident — the root and all passive
structure are input-transparent:

```gogo
View settingsSheet visibility=gone {
    // swallow taps beside the card (nothing behind may react):
    Rectangle catcher interactive=true, color=#00000000
    Panel card interactive=true, margin_left=40, margin_right=40,
            valign=center, background=#1F1F1FFF, padding=12 {
        Column spacing=8 {
            Label text="Settings", font_size=24
            Button closeButton text="Close", min_height=44
        }
    }
}
```

Skip the catcher when what's underneath SHOULD stay live (a sidebar next to
a still-tappable list); size it with margins when only a region must be
covered. The card's `interactive=true` keeps taps on the plate itself from
falling through between its controls.

<!-- question How do I draw custom visuals from code (fills, meters, charts)? -->
First check whether gogo can say it. A bar that follows a value is
`reveal_x=` or an `automatic=length` slot; a ring is an `Arc`; a fade is a
`Gradient`. For what gogo cannot say (a chart, a color wheel, the pieces
of a board game), put a `Surface` where it goes: a box that the program's
code draws. Its line says how the code fills it, and there is no default:

- `draw=commands`: the code writes gogo draw commands (rectangles,
  circles, arcs, text), and gogo keeps them. This recipe.
- `draw=picture`: the code hands over one picture. The next recipe.
- `draw=gpu`: the code makes GPU draw calls of its own (3D, a shader of
  its own) in the pass that draws the pages. The recipe after that.

```gogo
View scorePage {
    Layers width=fill, height=fill {
        Surface photo draw=picture, fit=cover, width=fill, height=fill
        Surface score draw=commands, width=120, height=32, halign=right, valign=top
    }
}
```

One owner per thing: the file owns the box (where it is, how big, what is
over it), the code owns what shows inside. A `Surface` has no size of its
own and holds no child: what goes over it is a node after it in the same
`Layers`.

gogo asks for a Surface's commands when it shows for the first time and
when its size changed. After each frame the host writes what gogo asks
for, in the Surface's own space: (0, 0) is its top left corner.

```rust
fn write_surfaces(host: &mut Hosted, points: u32) {
    while let Some(ask) = host.rt.next_surface_to_draw() {
        let mut out: SurfaceCommands = host.page.write_surface(ask);
        let whole: RectEpx = RectEpx { x: Epx::ZERO, y: Epx::ZERO, w: out.width(), h: out.height() };
        out.draw(Draw::Quad { rect: whole, color: Color_Straight_Srgb_4xU8_RGBA([0, 0, 0, 0x80]), corner: Epx(6.0), border: Epx(0.0), border_color: Color_Straight_Srgb_4xU8_RGBA::TRANSPARENT });
        let text: StrId = out.text(&format!("{points} points"));
        out.draw(Draw::Text { rect: whole, text, key: NO_KEY, font_size: Epx(16.0), color: Color_Straight_Srgb_4xU8_RGBA::opaque(0xFFFFFF), halign: TextAlign::Center, valign: TextAlign::Center, wrap: false, font: NO_STR, clip: gogo_ui::ClipText::NoClip });
    }
}
```

In every other frame gogo draws the commands it kept, and the code does
nothing. When what they show is out of date (here the points changed),
the code says so, and the next frame asks again:

```rust
    host.rt.surface_changed(&mut host.page, score);
    host.frame(0.016);
    write_surfaces(&mut host, 4);
```

`out.text(..)` gives the id a `Draw::Text` names its text by. A text that
changes with every write goes into the string the write before used, so
it adds no string to the page.

A page of a TurboDot program writes the same commands in
`Page::draw_surface` and says `host.ui.surface_changed(NAMES.score)`. The
engine does the asking.

To hear touches on a Surface, give it `interactive=true` and
`on:pointer=<name>`: every sample of a press arrives as a `Pointer` event
with the place inside the box, which finger it is, its pressure and the
buttons down. `on:pointer=` takes one finger at a time; write
`on:pointer_multi=<name>` in its place to take every finger that lands on
the box (the next recipe). Add `on:hover=<name>`
for a mouse that moves over the box with no button down (a brush outline
follows it), and `on:wheel=<name>` for its wheel (a zoom at the mouse):

```gogo
Surface pad draw=commands, width=200, height=200, interactive=true,
    on:pointer=drawn, on:hover=aimed, on:wheel=zoomed
```

<!-- question How do I let people zoom a list or a text with Ctrl and the wheel? -->
Someone with a large screen far away wants the letters of a list larger.
Give the list an `on:zoom=` line:

```gogo
View filesPage {
    Row width=fill, height=fill {
        List files width=240, height=fill, row_height=24,
            on:zoom=FilesZoomed {
            repeat names as $name by $name {
                ListItem width=fill, padding_left=8 {
                    Label text=$name, font_size=13, valign=center
                }
            }
            empty { }
        }
        Label text="A list beside it stays as it is", halign=center,
            valign=center
    }
}
```

Name the part once. Its zoom is then the same on every page that shows files,
and at the next start:

```rust
/// A part of the program with a zoom of its own, on every page.
const FILES: ZoomPart = ZoomPart::new("files");
```

The levels are in your settings, as `zoom: ZoomLevels` ("How do I keep settings
for the next start?"). The page has a `zoom: PageZoom`, made with
`PageZoom::new(FILES)`. It takes the wheel into the levels, and writes them
on its list:

```rust
fn handle(&mut self, host: &mut Host<AppState>, event: PageEvent<Handler>) {
    match event.handler {
        Handler::FilesZoomed => host.app.settings.zoom.take(FILES, event.kind, WheelStep::default()),
    };
}

fn frame(&mut self, host: &mut Host<AppState>, _dt_sec: f32) {
    self.zoom.apply(host.ui, &host.app.settings.zoom, &[NAMES.files]);
}
```

In `show`, `apply_at_once` writes them with no glide:

```rust
self.zoom.apply_at_once(host.ui, &host.app.settings.zoom, &[NAMES.files]);
```

The rows get taller, the letters and the padding larger, and the row under
the mouse stays there. Ctrl+0 brings back the size the file writes.

- **A settings page** sets it with "+" and "−":
  `zoom.set(FILES, FILES.larger(zoom.of(FILES)))` goes up by ten percent.
- **How far a notch of the wheel goes**: `WheelStep::default()` is 4 %. Keep
  one in your settings to let the person pick it.
- **How far it zooms**: from half to three times, or
  `ZoomPart::new("picture").between(0.25, 8.0)`.
- `zoom=1.25` on a box's line makes it larger with no code.
- **With no levels to keep**, `EventKind::Zoom { to, .. }` says the zoom to
  write: `host.ui.runtime.set_prop(NAMES.files, prop::ZOOM, to)`.

<!-- question How do I take two fingers at once (a pinch, a zoom)? -->
A box with `on:pointer=` takes one finger at a time: a second finger on
it does nothing. Someone writes a crop page that way, pinches the
picture, and nothing zooms. (A debug build says so once, and names the
word below.)

Write `on:pointer_multi=` in its place. The box then takes every finger
that lands on it, and each finger has a press of its own, from its
landing to its lift:

```gogo
View page {
    Layers width=fill, height=fill {
        Panel ground width=fill, height=fill, background=panel, interactive=true,
            on:pointer_multi=ground_fingers
    }
}
```

Every sample of every finger arrives as a `Pointer` event under the one
handler name, `ground_fingers`. The sample's `finger` is the same number
from a finger's landing to its lift, so the code keeps the fingers that
are down by it. Two of them moving apart or together is the zoom:

```rust
impl Fingers {
    /// Takes one `Pointer` event of a box with `on:pointer_multi=`.
    pub fn sample(&mut self, phase: Phase, sample: PointerSample) {
        let spread_before: Option<Epx> = self.spread();
        match phase {
            Phase::Down => self.down.push((sample.finger, sample.at)),
            Phase::Move => {
                if let Some(finger) = self.down.iter_mut().find(|finger| finger.0 == sample.finger) {
                    *finger = (sample.finger, sample.at);
                }
            }
            Phase::Up | Phase::Cancel => self.down.retain(|finger| finger.0 != sample.finger),
        }
        // Two fingers that moved apart or together: a zoom.
        if let (Phase::Move, Some(before), Some(now)) = (phase, spread_before, self.spread()) {
            self.zoom *= now / before;
        }
    }

    /// Distance between the fingers, while exactly two are down.
    fn spread(&self) -> Option<Epx> {
        match self.down[..] {
            [(_, a), (_, b)] => Some(a.distance_to(b)),
            _ => None,
        }
    }
}
```

- One finger on a Button or Slider inside the box (a Button on the
  ground) is that node's. Once a second finger comes down on the box or
  inside it,
  both are the box's: the Button lets go with no tap, and the box gets a
  `Down` for its finger at the place it is now, with the sample's
  `started_on_descendant` true. A photo with handles drawn on it needs
  that: one finger on a handle turns it, two fingers zoom the photo. A
  node that must keep its finger while two others zoom (a slider in a
  panel) goes beside the box in the file, not inside it.
- A mouse is one pointer on either wire. The box hears its primary
  button alone; `mouse_buttons=any` lets the right and the middle button
  in too (a painting that pans with the middle one).
- A node writes `on:pointer=` or `on:pointer_multi=`, never both (G0086).
- A `Surface` follows the same rule: `on:pointer_multi=` for a painting
  that zooms with two fingers.

<!-- question How do I show a picture my code renders (a live preview, the canvas)? -->
Put a `Surface` with `draw=picture` where the picture goes. The file owns
the box (size, place, `fit=`), the code owns the picture:

```gogo
Panel previewStrip background=#000000FF {
    Surface preview 240x80, draw=picture, halign=center, fit=distort
}
```

A Surface's name has a type by its `draw=`: a built page has it in
`NAMES` as a `PictureSurface`, and a page compiled while the program runs
finds it by name. A picture cannot be handed to a box the file fills
another way: that does not compile.

```rust
    let photo: PictureSurface = PictureSurface::find(&host.page, "photo").expect("photo");
    let score: CommandSurface = CommandSurface::find(&host.page, "score").expect("score");
```

The code hands the Surface a key of the host's picture table:

```rust
    let picture: ImageKey = ImageKey::new(7);
    host.rt.set_picture(photo, picture);
```

and hands its renderer the texture under the same key:

```rust partial
// once: a handle on the renderer for that key
let on = ui.external_image(picture);
// whenever the picture is another texture, or you drew into it: say so
ui.set_external_image(&device, on, Tex_Image_Straight_Srgb_4xU8_RGBA::new(&texture), Pixels::Changed);
```

(`ui` here is the host's renderer, `gogo-wgpu`'s `UiRenderer`. It is not
part of `gogo-ui`, so the tests do not compile this example. `gogo-ui`
hands the renderer the picture's key in the draw list; showing the pixels
is the renderer's job.)

The Surface shows nothing until the code hands it a picture. It draws the
picture as an `Image` draws a file: `fit=`, `window=` and `sampling=`
mean the same. It has no size of its own, so its line writes one, or
`fill`. A canvas made of tiles is a `repeat` whose row is a Surface: each
row gets its own key.

A page of a TurboDot program keeps no key. It hands the Surface a texture
in `Page::before_draw`
(`host.ui.set_picture_texture(NAMES.preview, texture, Pixels::Changed)`),
or pixels from anywhere (`host.ui.set_picture(NAMES.preview, size, rgba)`).
`host.ui.clear_picture(NAMES.preview)` takes the picture off again: the
Surface shows nothing, and the page and the renderer let go of it. A
Surface holds its picture until then, or until its page is freed, so a
page with a big photo calls it when it starts to leave.

`Pixels::Changed` says that the page drew into the texture, `Pixels::Same`
that it did not. gogo repaints only the parts of the window that changed,
and cannot see into a texture. **Draw into it again, hand it over again**:
until then the window shows the old pixels.

Many small pictures can share one texture: a page draws ten thumbnails
into one texture in one pass, and hands each Surface its own rectangle
(`texture.slice([0, 64, 80, 45])`, left, top, width and height in the
texture's pixels). The rectangle is
the Surface's `window=`, so `aspect=natural` takes its shape. A smoothed
picture drawn bigger, or between two pixels, reads one pixel past its
rectangle: leave a gap between rectangles, or repeat each rectangle's
edge pixels into it.

An `Image` names a picture file and nothing else: `source="preview://brush"`
on an Image is an error (G2023) that names the Surface to write.

<!-- question How do I place something from where layout put a node? -->
A picture fitted into the room the file leaves it, a bar seated over a
node: the code needs the node's rectangle of THIS frame. In
`Page::frame` it reads the rectangle of the frame before, because
`frame` runs before layout. So after the phone is turned, the picture
would sit in the old place for one frame.

A page of a TurboDot program writes it in `Page::after_layout`, which
gets the layout of this frame as `layout`:

```rust
fn after_layout(&mut self, host: &mut Host<'_, AppState>, layout: &Layout<'_>) {
    let room: RectEpx = layout.rect(NAMES.room);
    if room != self.fitted_for {
        self.fitted_for = room;
        host.ui.runtime.set_prop(NAMES.picture, prop::WIDTH, room.w.min(room.h));
    }
}
```

- It is called after the page was laid out, and only in a frame that
  laid it out. A still page is not called.
- What the page writes there is laid out once more before the draw. No
  frame shows the old place.
- Write only what changed, as above. A page that writes at every call is
  laid out twice in every frame that lays it out.
- Anywhere else, a page asks `host.ui.layout()` for its last layout.
  The answer is `None` until the page was laid out once: in `loaded`,
  in `show`, in its first `frame`. So no code reads a rectangle that
  does not exist yet.

<!-- question How do I draw part of a page into a texture? -->
A text burned into a painting, a share card, a label a game puts on a
quad in its world: nodes of a page, kept as a picture.

A page of a TurboDot program draws one of its nodes, with everything
inside it, in `Page::before_draw`:

```rust
fn before_draw(&mut self, host: &mut Host<'_, AppState>, gpu: &mut PageGpu<'_>) {
    if !self.is_card_wanted {
        return;
    }
    let Some(layout) = host.ui.layout() else { return };
    self.is_card_wanted = false;
    let card: RectEpx = layout.rect(NAMES.card);
    let place = TexturePlacement {
        px_per_epx: PxPerEpx(3.0),
        origin_epx: card.origin(),
        size_px: (card.size() * PxPerEpx(3.0)).to_whole(),
        turn: None,
    };
    self.card = Some(host.ui.draw_to_texture(gpu, NAMES.card, place));
}
```

- The walk, the text shaping and the shader are the screen's, so the
  texture holds what the user sees. `px_per_epx` is the texture's own
  scale: here three pixels per epx, whatever the screen has.
- `before_draw` is the one call that has a `PageGpu`. A tap that wants
  the texture sets a flag in `handle`, as `is_card_wanted` here.
- The texture's colors are multiplied by alpha, and it is transparent
  where nothing was drawn. Its type says so.
- Each call makes a texture and a pass. Draw at a change, not in every
  frame.

Nodes that no screen shows (art for a file to save, a panel for a wall
of a world) go into a page of their own, kept off screen:

```rust
fn loaded(&mut self, host: &mut Host<'_, AppState>) {
    self.art = Some(host.nav.keep_off_screen(ArtPage, SizeEpx::new(1024.0, 960.0)));
}

fn before_draw(&mut self, _host: &mut Host<'_, AppState>, gpu: &mut PageGpu<'_>) {
    let Some(tile) = self.art.and_then(|art| gpu.draw_to_texture(art, ART.frame, self.art_place)) else { return };
    self.art_tile = Some(tile);
}
```

- The kept page is a page like any other: a file, a struct, `show`,
  `frame`, the program's language. It is laid out for the size named,
  at one pixel per epx: the window's size and scale do not reach it.
- It lives with the page that keeps it. Another page writes into it
  with `host.with_page`.
- It is laid out at the frame after it was kept. Drawn before that, it
  draws nothing (`None`).

<!-- question How do I draw 3D, or with a shader of my own, inside a page? -->
Put a `Surface` with `draw=gpu` where it goes:

```gogo
View shop {
    Layers width=fill, height=fill {
        Surface model draw=gpu, width=fill, height=300, valign=top
        Panel buyBar valign=bottom, height=56 { }
    }
}
```

The code's GPU draw calls run inside the pass that draws the pages, at
the Surface's place: over what comes before it in the file, under what
comes after. No pass of its own, and no copy.

gogo sets the viewport to the Surface's rectangle and the scissor to the
part of it that shows. So the code draws as if the Surface were its
whole screen (clip space -1 to 1 is the Surface), and does nothing for a
page that slides in or a box that clips the Surface: the drawing moves
and is cut with it.

A page of a TurboDot program makes its pipeline in `Page::before_draw`,
for the format the pass has (`host.ui.target_format()`), and its calls
in `Page::draw_surface_gpu`:

```rust
fn draw_surface_gpu(&self, _app: &AppState, _surface: GpuSurface, target: &mut turbodot::SurfaceTarget<'_, '_>, place: &SurfacePlace) {
    let Some((made_for, pipeline)) = &self.pipeline else { return };
    if *made_for != (place.target_format, place.depth_format) {
        return;
    }
    let pass: &mut wgpu::RenderPass<'_> = target.pass();
    pass.set_pipeline(pipeline);
    pass.draw(0..3, 0..1);
}
```

gogo repaints only the parts of the window that changed, and cannot see
what your code draws. So the page says whether its drawing changed, in a
trait the build writes for this file, with one function for each `Surface
draw=gpu`:

```rust
impl SurfaceChanges<AppState> for ShopPage {
    fn has_model_changed(&mut self, _app: &AppState) -> bool {
        false
    }
}
```

The shop's model is the same in every frame. A world with a camera keeps
what it drew last, and compares:

```rust
impl SurfaceChanges<AppState> for WorldPage {
    fn has_world_changed(&mut self, app: &AppState) -> bool {
        let now: (f32, f32) = (app.yaw_rad, app.pitch_rad);
        std::mem::replace(&mut self.drawn, now) != now
    }
}
```

A page that leaves this out does not build, and the compiler names the
Surfaces it does not speak of. Return `true` when in doubt: that costs
time, a wrong `false` leaves an old picture on the screen. gogo sees by
itself that a Surface came into view, moved or has another size. And
after a `false` your code may still be called, where a label over the
world changed: draw the same again.

The page asks for the pass (`target.pass()`) once it knows it has
something to draw. A page that returns without it costs nothing.

The page keeps the pipeline with the formats of the pass it was made
for, and draws nothing in a pass that has others: a window and a picture
of the program (`Gpu::draw_program`) may differ, and `before_draw` makes
the pipeline again for the pass at hand.
(`examples/notes/src/paper_page.rs` is a whole page of this kind, drawn
and read back pixel by pixel in that example's tests.) A host with its
own frame loop calls `UiRenderer::render_with` in place of `render` and
makes the calls in the closure it hands over.

`place` says the rectangle and the part that shows in device pixels, the
pixels per epx and the target's format. After the calls gogo sets its
own state again, so the code leaves the pass in any state.

The Surface turns, fades and darkens as any box: `rotate=`, a
`page_transition` that turns its page, `opacity=`, `brightness=`. Your
code draws as it does at rest. In a frame where the Surface is turned,
faded or darkened, gogo has the code draw into a texture of the
Surface's size and shows that: one more pass in such a frame, none at
rest. The texture and that pass are made when the code asks for the
pass, so a Surface whose code has nothing to draw costs neither. What
your code writes as alpha is how see-through the picture is.

### A 3D world needs a depth buffer: `depth=true`

Without one, the triangle drawn last covers the ones drawn before it,
also the ones in front of it. Say `depth=true` on the Surface:

```gogo
View game {
    Layers width=fill, height=fill {
        Surface world draw=gpu, depth=true, width=fill, height=fill
        Label score text="0", font_size=24, halign=right, valign=top
    }
}
```

Now the pass has a depth buffer, and the code's pipeline tests against
it. The depth is 1.0, the far end, when the code is called, so a
pipeline that keeps what is `Less` is the one to make:

```rust
depth_stencil: host.ui.depth_format().map(|format| wgpu::DepthStencilState {
    format,
    depth_write_enabled: Some(true),
    depth_compare: Some(wgpu::CompareFunction::Less),
    stencil: wgpu::StencilState::default(),
    bias: wgpu::DepthBiasState::default(),
}),
```

(`examples/world` is the whole of it: a cube that spins under a label
and a button, read back pixel by pixel in its tests.)

Three things to know:

- **gogo's own drawing takes no part.** The label is drawn over the
  world, however near the code drew. Nothing of the page is ever hidden
  by the world's depth.
- **One such Surface gives every frame of the program a depth buffer**;
  a program with none never makes one. On a phone it costs memory (about
  10 MB at 1080 x 2400) and nearly no time. That is why the word cannot
  be in a `when` (G7018).
- **With a depth buffer in the pass, every pipeline you draw with in a
  `draw=gpu` Surface names its format**, also in a Surface without
  `depth=true`: `host.ui.depth_format()` in `before_draw`,
  `place.depth_format` at the draw call. The GPU refuses a pipeline with
  no depth format there. A Surface without `depth=true` leaves depth
  alone: no depth write, compare `Always`.

A host with its own frame loop does two things when the build's
`ui::HAS_DEPTH_SURFACE` is true: it hands `UiRenderer::new` the depth
buffer's format, and gives its pass a depth buffer of that format,
cleared to 1.0. TurboDot does both by itself.

No stencil, and no smoothing of edges for the whole pass (MSAA): a
world that needs them draws into a texture of its own and shows it with
`draw=picture`. That is also the way to draw a world at a lower
resolution than the UI.

<!-- question How do I open a menu beside a button? -->
Write a `Popup` inside the node that opens it, and show it while
that Check is checked:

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

- The Popup is drawn above the whole page and is as big as what it
  holds. `side=top, align=end` puts it above the Check with their right
  edges in line; gogo moves it back inside the page when it would reach
  past an edge.
- A tap on the Check opens it, a second tap closes it: `when selected`
  ties the two, and no code runs.
- Back closes it before it leaves the page. In a TurboDot program that
  needs no code either.
- A line of the menu is a Button of the page like any other: its
  handler is the page's. To close the menu after a pick, the handler
  unchecks the Check:

```rust
Handler::About => {
    host.ui.set_checked(NAMES.more, false);
    host.with_page::<ToastPage>(|toast, host| toast.say(host, "Notes, a TurboDot example"));
}
```

A dialog is something else: any page can open it and it blocks what is
under it. That is a page (`PageKind::Overlay`), opened with
`host.nav.go`.

(`examples/notes` has this menu on its first page, under "More".)

<!-- question How do I let a person pick one of many? -->
Two to four that fit in a row: a `choice` of `Radio`s, all in view. More,
or where the room is short: a `DropDown`, which shows the one picked and
opens the rest.

```gogo
View page {
    Column spacing=8, width=fill, height=fill {
        DropDown textSize value=normal, halign=left, on:change=TextSizePicked {
            Radio small text="Small letters"
            Radio normal text="Normal letters"
            Radio large text="Large letters"
        }
        Document sample width=fill, height=fill,
            text=rich"Pick a size: **these words** follow."
    }
}
```

```rust
                Handler::TextSizePicked(size) => {
                    let letters: Epx = match size {
                        TextSize::Small => Epx(13.0),
                        TextSize::Normal => Epx(16.0),
                        TextSize::Large => Epx(20.0),
                    };
                    host.ui.runtime.set_prop(NAMES.sample, prop::FONT_SIZE, letters);
                }
```

- Code picks one with
  `host.ui.runtime.pick(NAMES.text_size, TextSize::Large)`, which reports
  nothing.
- Going from one to the other is one word in the file: `DropDown` in place
  of `choice`. The handler and the enum stay.
- Rows your code knows (printers, files) are a `repeat` of `Radio`s, each
  with `selected=$item.is_picked` and its own `on:activate=`: the handler
  gets the row.

The tour's text page (`examples/tour/ui/text_page.gogo`) has this one.

<!-- question How do I open a menu with a right click? -->
Write a `Menu` inside what it is about. Each kind of row has its own, in
its template:

```gogo
View page {
    Tree files width=240, height=fill {
        template TreeItem for_type=folder, $title="" {
            Label text=$title, height=24
            Menu {
                MenuItem text="New file", on:activate=NewFile
            }
        }
        template TreeItem for_type=file, $title="" {
            Label text=$title, height=24
            Menu {
                MenuItem text="Rename", keys=F2, on:activate=RenameFile
                MenuItem text="Copy path", on:activate=CopyPath
            }
        }
        empty { Label text="No files" }
        repeat rows by $item.path {
            TreeItem type=$item.type, leaf=$item.is_file, title=$item.title
        }
    }
}
```

The handler gets the key of the row that was clicked, whichever is
picked:

```rust
                Handler::CopyPath(ItemKey::Str(path)) => host.platform.copy_text(&path),
```

- `keys=` shows at the right of the words, and works on the picked row
  without the menu: F2 renames it.
- An item that only some rows have reads a field of the row:
  `visibility=$can_rename`, with `gone` or `visible` in the item.
- Two kinds of row with the same menu: make the Menu a widget's body, and
  place the widget in both templates.
- Items your code knows: a `repeat` of `MenuItem`s in the Menu, filled
  when the Menu's `on:open=` is heard.
- The row has a line around it while its menu is open. For a look of your
  own, write `when menu_opened background=#2C2F38` on the `TreeItem`.
- A finger held still on the row, the keyboard's menu key and Shift+F10
  open it too, with no word in the file.

A button opens a menu too: see the next answer. The tour's tree page (`examples/tour/ui/tree_page.gogo`) has a row's menu.

<!-- question How do I open a menu from a button? -->
Write the `Menu` in the Button, and open it where the press is heard:

```gogo
View page {
    Button sort text="Sort", on:activate=SortPressed {
        Menu {
            repeat orders by $item.name {
                MenuItem text=$item.name, selected=$item.is_picked, on:activate=SortPicked
            }
        }
    }
}
```

`Handler::SortPressed` fills the rows (`host.ui.set_items(NAMES.orders, …)`)
and calls `host.ui.open_menu(NAMES.sort)`. `Handler::SortPicked` gets the
picked row's key.

- It opens under the button, or over it where the page ends. A press beside
  it or on the button closes it, Escape too.
- `selected=` puts a check mark before the words. To pick one of a few, with
  the pick on the closed box, use a `DropDown`: it needs no code.

<!-- question How do I keep a title bar or a tab bar in reach while pages open? -->
`host.nav.go(SettingsPage)` opens Settings over the whole window: it covers
your tabs, and the window's buttons with them. Write `open_pages_inside=true`
on the `ChildPage` box beside the bar, and the pages opened from inside that
box open in it:

```gogo
Column width=fill, height=fill {
    Tabs tabs width=fill, height=hug, on:change=TabPicked, on:reselect=TabReselected {
        layout Row spacing=2 {
            Tab all padding=8 { Label text="All notes" }
            repeat notes by $item.id {
                Tab note padding=8 { Label text=$item.title }
            }
        }
    }
    ChildPage content width=fill, height=fill, open_pages_inside=true
}
```

The pages themselves stay as they are: the same `nav.go` covers the window
where no box says the word, on a phone for example. `on:show` and `on:hide`
play in the box, and `nav.back()`, Esc and a phone's back go to the page under
it.

- **Each tab keeps its own opened pages.** Pick another tab, come back, and
  Settings is there as you left it. The page under it is asleep, as the page of
  a hidden tab is.
- **A press on the picked tab goes back to its first page**, as on a phone:

  ```rust
                // A press on the picked tab: back to the tab's first page,
                // from the pages opened over it.
                Handler::TabReselected(_) => host.nav.back_to_first(NAMES.content),
  ```

  Not in `on:activate=`: that one hears the press that picks a tab too, which
  leaves the tab as it was.
- **A button on the bar itself** opens a page under the bar with
  `host.nav.open_inside(NAMES.content, SettingsPage)`. The bar's page is not in
  the box, so its `nav.go` covers the window.
- **A question over everything** is a page with `KIND` `PageKind::Overlay`: it
  covers the bar too.
- **In a test** `program.child_page(NAMES.content)` is the page on top in the
  box, and `program.page()` is still the page with the bar.

The tour's tabs page (`examples/tour/ui/tabs_page.gogo`) keeps its strip this
way, and Storvald its title bar.

<!-- question How do I draw the window's title bar myself? -->
Put what you want at the top of the window in a `TitleBar`: a title, tabs, a
search field, and the window's buttons at its end, a `WindowButton` each. Its
free room, where nothing takes a press, then moves the window as a title bar
does, and each button does what its `action=` says. The page writes no code
for it.

```gogo
style WindowControl width=46, height=fill, background=#00000000, corner_radius=0 {
    when hovered background=#FFFFFF1A
    when held background=#FFFFFF33
}

View mainPage background=#17181C {
    Column width=fill, height=fill {
        TitleBar titleBar width=fill, height=36, show_under_system_title_bar_macos_linux=true {
            Label text="My game", padding_left=12, valign=center
            gap fill
            WindowButton minimize .WindowControl, action=minimize, text="–"
            WindowButton maximize .WindowControl, action=maximize {
                Label sign text="□", halign=center, valign=center
                when maximized sign.text="❐"
            }
            WindowButton closeWindow .WindowControl, action=close, text="×"
        }
        Panel content width=fill, height=fill
    }
}
```

(No program of the docs has this page: every page of the tour would need the
bar. Storvald's, named below, is built and tested.)

- **On Windows** the window is made with no title bar of the system's. Windows
  still does what it does with one: a drag moves the window and snaps it, a
  double click makes it as large as its screen, a right click opens its menu,
  its upper edge resizes it, and Windows 11 shows its choice of places (Snap
  Layouts) over the button that maximizes.
- **On macOS and Linux** the window keeps the system's title bar, and the
  `WindowButton`s are gone, so there is one set of buttons.
  `show_under_system_title_bar_macos_linux=` says whether your row shows
  there: `true` for a row with tabs or tools, `false` for one that holds a
  title and buttons alone, as a dialog's.

  | | Windows | macOS and Linux, `true` | macOS and Linux, `false` |
  |---|---|---|---|
  | The system's title bar | none | drawn | drawn |
  | Your `TitleBar` | the window's title bar | a row under the system's | takes no room |
  | Your `WindowButton`s | shown | gone | gone |
- **Another sign on the middle button** while the window is as large as its
  screen: a `when maximized` line in that button's block, as above.
- **Code before a button's action**: write `on:activate=` on the button. Its
  handler runs first, and `event.prevent_default()` in it keeps the window as
  it is.

  ```rust partial
            // The press is no update: forget that one was asked for.
            Handler::WindowClosed => self.is_update_asked = false,
  ```

  `action=close` asks every page first (`Page::may_close`), as the system's
  own close button does: a page that says no there needs no handler here.
- **Leave some room free**, also when tabs fill the row (`gap 48`), or there is
  nothing left to move the window by.
- **Open pages under the bar**: `ChildPage content open_pages_inside=true` in
  place of the `Panel`, above. A page over the whole window has no window
  buttons. The strip where the bar was still moves the window, but for what the
  page has there to press.
- **In a test**, `program.title_bar_part_at(at)` says what a press there does
  to the window.

Storvald's own window is made this way
(`crates/storvald/ui/shell_page.gogo`, `src/shell_page.rs`).

<!-- question How do I open a second window? -->
A page asks for it: `host.nav.show_window(name, options, make)`. The window
gets a page of its own, and the pages of both windows are in the one program.

```rust
    /// The palette's window: its name, the same at every start.
    pub const PALETTE_WINDOW: WindowName = WindowName::new("palette");
```

```rust
                windows_page::Handler::PaletteOpened => {
                    let options: WindowOptions = WindowOptions { title: "Palette".to_string(), size: SizeEpx::new(320.0, 200.0), stays_over: StaysOver::Opener, remembers_place: true, held_at: None };
                    // Opens the window with a new page, or brings the open one to the front.
                    host.nav.show_window(PALETTE_WINDOW, options, PalettePage::default);
                }
```

The window's page draws its title bar as the recipe above does:

```gogo
View palettePage background=#17181C {
    Column width=fill, height=fill {
        TitleBar bar width=fill, height=hug, background=#2C2F38, show_under_system_title_bar_macos_linux=false {
            Label barTitle text="Palette", width=fill, padding=8, padding_left=12, valign=center
            WindowButton closeWindow action=close, text="×"
        }
        Row spacing=8, padding=16 {
            Button red text="Red", on:activate=RedPicked
            Button green text="Green", on:activate=GreenPicked
        }
    }
}
```

Its code reaches the first window's page as it reaches any page:

```rust
            // The pages of every window are in the one program.
            host.with_page(|_: &mut WindowsPage, host| host.ui.set_text(windows_page::NAMES.picked, color));
```

- **A name, no handle.** A second `show_window` with the name of an open
  window brings that window to the front and makes no page. The window's
  place on the screen is kept under its name (`remembers_place: true`), so
  the name stays the same at every start.
- **A page's calls mean its own window.** `host.nav.go` and `host.nav.back`
  in it leave the other window's pages alone, `host.device.screen()` is its
  own window's, and `host.platform.close_window()` closes it. Back or Esc on a
  window's first page closes that window. Any page closes it by its name:
  `host.nav.close_window(&PALETTE_WINDOW)`.
- **`StaysOver::Opener`** keeps the window over the window that opened it, and
  it is minimized and closed with that one. On Windows only: on macOS and
  Linux it opens as any other window, as with `StaysOver::Nothing`.
- **Closing the first window** ends the program, and its other windows with
  it.
- **Where one window alone can show** (a phone, a PC whose graphics card
  TurboDot cannot use, a program shown inside another), the page opens over
  the page that asked, as `host.nav.go` opens one, and closing "its window" is
  a step back from it.
- **A window that rests is not drawn again** while the other one draws.
- **In a test** with no window, `program.take_windows_ask()` gives
  `WindowsAsk::Open { id, .. }`, and `program.in_window(id, |program| …)` runs
  a frame (`frame_window_pages`), a tap or a read in that window.

The tour's "Windows" page is this recipe (`examples/tour/ui/windows_page.gogo`,
`palette_page.gogo`).

<!-- question How do I show another program inside mine? -->
Any TurboDot program runs in a box of your page, with no change to its code. It
stays a process of its own: a crash there leaves your program running.

```gogo
Surface app draw=picture, width=fill, height=fill, interactive=true, mouse_buttons=any,
    on:pointer=App, on:hover=App, on:wheel=App, on:key=App
```

Keep a `GuestBox` in the page, `app: GuestBox::new(NAMES.app)`
(`turbodot::inside`), and call it in three places:

```rust
        fn show(&mut self, host: &mut Host<AppState>) {
            if let Err(why) = self.app.start(Command::new(&self.file), host.waker()) {
                host.ui.set_text(NAMES.news, &why);
            }
        }
```

```rust
                Handler::App => self.app.handle(event.kind),
```

```rust
        fn before_draw(&mut self, host: &mut Host<'_, AppState>, gpu: &mut PageGpu<'_>) {
            self.app.before_draw(host, gpu);
        }
```

- **Where it is**: `self.app.guest()` has `place()`: `Starting`, `Inside`,
  `InOwnWindow`, `Waiting`, `Ended`.
- **Move it into a window of its own**: `detach()`. `attach()` brings it back. It
  goes on as it is.
- **It ends with your page.** It has three seconds to save. To let it ask
  "Save?" first, call `close()` and wait for `Ended`.
- **To start it again after `stop()`**, wait for the `GuestEnd` that returns:
  `has_saved()` before the next one reads what this one saved, `is_over()` before a
  build writes over its file, or Windows refuses.
- **A tool may start it** (`cargo run`), and start it again later: the box keeps
  the last picture meanwhile (`Waiting`). WARNING: such a tool must end when its
  standard input does (`Stdio::piped()`), or it stays when your program crashes.
- **Show a phone's screen**: `set_guest_size` gives it a size of its own, and the
  box shows it as large as fits.
- A screen reader does not read what is in the box.

(`examples/inside` is a whole program: a list of two programs, and the one you
pick runs beside it.)

<!-- question How do I turn a camera with the mouse (hide the cursor, like a game)? -->
Say `capture_mouse=true` on the `Surface` that shows the world:

```gogo
View game {
    Layers width=fill, height=fill {
        Surface world draw=gpu, depth=true, width=fill, height=fill,
            interactive=true, on:pointer=turn, on:hover=turn, on:wheel=zoom,
            capture_mouse=true
        Label score text="0", font_size=24, halign=right, valign=top
    }
}
```

While the word is in effect the cursor is hidden and held, and
everything the mouse does goes to that Surface, with no search for the
node under it:

| The mouse | Goes to | As |
|---|---|---|
| moves, no button down | `on:hover=` | `Over`, with the move in `mouse_counts` |
| moves, a button down | `on:pointer=` | `Move`, with the move in `mouse_counts` |
| a button goes down or lifts | `on:pointer=` | `Down`, `Up`; `Move` for a second button |
| the wheel turns | `on:wheel=` | the notches |

`mouse_counts` are the mouse's own counts, before the system speeds a
cursor up: multiply them by your own sensitivity. The sample's `step`,
a free pointer's move in epx, is zero meanwhile. Every move the mouse
reports is one event; none is summed.

```rust
Handler::Turn => match event.kind {
    EventKind::Hover(HoverPhase::Over, sample) | EventKind::Pointer(Phase::Move, sample) => {
        // A captured mouse moves in its own counts, a free
        // pointer in epx: the other of the two is zero.
        host.app.yaw_rad += (sample.mouse_counts.0 + sample.step.x / DRAG_EPX_PER_COUNT) * TURN_RAD_PER_COUNT;
        host.app.pitch_rad += (sample.mouse_counts.1 + sample.step.y / DRAG_EPX_PER_COUNT) * TURN_RAD_PER_COUNT;
    }
    _ => {}
},
```

Most programs do not start captured. The code writes the word when play
starts and when it stops:

```rust
host.ui.set_capture_mouse(NAMES.world, true);
```

(`examples/world` is the whole of it: "Look around" captures the mouse,
Esc opens a pause page.)

Three things to know:

- **The word is in effect only while its page is the top page and the
  window has the keyboard.** Open a pause menu over the world and the
  user has their cursor for its buttons, with nothing done in your
  code; leave it, and the world has the mouse again. The same when the
  user goes to another window and comes back.
- **With no cursor the user can press no button of the page.** Give
  them a key: Esc is the back request (`Page::back`), and the page
  answers it by opening its pause page or by writing the word false.
- **One Surface of a page at a time.** When two say true, the first in
  the file has the mouse.

A host with its own window also shows the cursor's shape: it reads
`Program::mouse_cursor()` after each move of the mouse and each frame,
and shows the system's hand for `MouseCursor::Hand` (the mouse is over a
link's words, a `Tab`, a `Button`, a `Radio` or a `DropDown`), its text
cursor for `MouseCursor::Text` (over the words of an `Input` or a `Document`,
which a drag selects), its two resize cursors for `MouseCursor::ResizeColumn` and
`MouseCursor::ResizeRow` (over a `Splitter`), and its arrow for
`MouseCursor::Arrow`.

A host with its own window reads `Program::is_mouse_captured()` after
each frame: on true it hides and holds the cursor and hands the device's
own moves to `Program::captured_mouse_moved`; it tells the program when
its window gains or loses the keyboard (`set_window_focused`). TurboDot's
own window does all of it.

<!-- question How do I show text in a font the user picks? -->
A font a page's file names (`theme { font = ".." }`, `font=`) is built
into the program. A font that is in no file, such as one the user picks
from a list, is added by the page's code through `host.fonts`, under a
key of your choice. `add_face` hands back that key as a `FontKey`, and
a node shows its text in the font once the key is written on it:

```rust
Handler::PickFont => {
    if let Some(key) = host.fonts.add_face("picked://daniel", DANIEL_TTF) {
        host.ui.set_font(NAMES.caption, &key);
    }
}
```

The text shows in the new font in the frame of the tap.

- **Add a font when it is first needed.** `add_face` parses the file
  then; 28 files at start took about a second on a phone. A key that
  already names a face keeps it. `host.fonts.face_key(key)` asks first
  and answers the `FontKey` when the face is there, so a second pick of
  the same font reads no file.
- **The bytes are not copied.** `add_face` takes bytes compiled into
  the program (`include_bytes!`, as above) or a `Vec<u8>` (a file read
  at run time), and keeps them as they are.
- **The fonts are the program's.** A face one page adds, every page can
  name, and it stays until the program ends.
- **Arrows and signs** (→ ✓ ★) need no font of yours on a PC: TurboDot
  takes the ones your fonts lack from the system's.
- **The device's own fonts** come in two steps:
  `host.fonts.load_system_fonts()` reads them once (hundreds of
  milliseconds on a phone: call it when the list first opens),
  `host.fonts.system_families()` gives their names, and
  `host.fonts.add_system_face(key, family)` puts one under a key.
- **`set_font` takes a `FontKey`, never a text.** Only `host.fonts`
  hands one out, and only for a face it has, so a mistyped key does
  not reach a node: `add_face` and `face_key` answer `None`, and your
  code says what happens then.
- **Bold and italic:** `key.styled(true, false)` is the same face in
  bold; `(false, true)` italic. A variable font file brings its own
  bold, and the text is laid out in it. For any other file the engine
  thickens and skews the regular letters, so any font takes it.
- **Back to the file's font:** `host.ui.clear_font(node)`.
- **A row's font from its item** (`Label text=$item.name, font=$item.font`
  in a `repeat`): hand the field `ItemValue::Font(Some(key))`, or
  `ItemValue::Font(None)` for the font the row's file says. Text in a
  `font=` field is refused by `set_items`.

<!-- question How do I make a tab's words bold when it is picked? -->
(Two buttons stand for tabs here. A real strip of tabs is a `Tabs`:
"How do I show tabs?". The rule below holds for a `Tab` too.)

Write `font_weight=bold` under a `when` of the tab, or of its style:

```gogo
style Tab font="res://assets/Sora.ttf", padding=8 {
    when selected font_weight=bold
}

View tabsPage {
    Row tabs valign=top, halign=left, spacing=4 {
        Button files .Tab text="Files", toggle=true
        Button notes .Tab text="Notes", toggle=true
    }
}
```

The picked tab's words turn bold, and no tab moves.

- **Each tab keeps the room of its bold words.** A bold font has wider
  letters. A tab sized by the words it shows now would grow when
  picked and push the tabs after it. So a box whose `when` writes
  `font_weight=` or `italic=` is always as wide as its words in bold, picked
  or not, in a family of fonts too. You write no word for it.
- **No word changes line, and a link pushes no word.** The same rule
  holds inside a text. A wrapped Label that turns bold ends each line
  where its bold words end it, in both looks. A link in a sentence
  (`Run docs { when hovered { font_weight=bold } }`) keeps each word the room
  of its bold letters, so the words after it stay put under the mouse.
- **Where the bold comes from.** A family
  (`$body = font_family { regular = "…", bold = "…" }`, `font=$body`)
  has a file for it: the letters a type designer drew. With one file
  in `font=`: a variable font file (Sora, Inter, Roboto Flex) holds
  every weight, so its bold is its own too. Any other file has one
  weight, and gogo draws its bold: the regular letters, thicker. Drawn
  bold takes the room of the regular words, so nothing is kept.
- **Any box that shows text takes `font_weight=` and `italic=`**: a Label, a
  Button, an Input, a Check, a Radio, a Toggle. The words are the box's
  own: a Label inside a bold Button writes its own.
- **From code**: `host.ui.runtime.set_prop(NAMES.files, prop::FONT_WEIGHT, gogo_ui::FontWeight::BOLD)`. No
  room is kept for a bold code writes: the box grows, as it does when
  its text changes.
- **A bold word inside a sentence** is `**word**` in a rich text: the
  next recipe.

<!-- question How do I put a bold word or a link in a sentence? -->
Write the Label's text as a **sentence**: `rich` before its string. The
words wrap as one text, and Markdown's marks give words their looks:

```gogo
style Link font_color=#8AB4F8, underline=true

View helpPage {
    Label helpBody wrap=true, width=fill, text=rich"""
            Add a note with the **first button**.
            Pick a language in the [settings](settings).
            Read the [guide](guide) on the web.
        """ {
        Run settings .Link, on:activate=openSettings
        Run guide .Link, url="https://example.com/guide", on:activate=openGuide
    }
}
```

- `**words**` is bold, `*words*` italic.
- `[words](settings)` gives the words the look of the Label's `Run`
  named `settings`. A `Run` takes no room: it holds a look, the
  `hovered` and `held` states, a press and an address.
- `on:activate=openSettings` runs a handler when the words are tapped
  or clicked:

```rust
// A tap on the words "settings" in the sentence.
Handler::OpenSettings => host.nav.go(SettingsPage),
```

- `url="https://…"` opens the address in the system's browser, with no
  code; `mailto:` opens the mail program. No other address opens by
  itself. A handler on the same `Run` runs first, and can keep it closed
  with `event.prevent_default()`.
- The sentence is translated as one text, marks and all, so a language
  with another word order keeps the link on the right words.

The help page of the tour (`examples/tour/ui/help_page.gogo`) is this
recipe. REFERENCE.md, "Rich text in a `.gogo` file", has every mark,
pictures between the words, and values (`{$file_name}`).

<!-- question How do I show Markdown on a Label? -->
A text your code has at run time (a note, a short reply, a quote) is
Markdown: `set_markdown` shows it on any Label, its stars and hashes
read as marks.

```gogo
View textPage {
    Label quoted wrap=true, width=fill,
        text="Select words in the text, then quote them."
}
```

The tour's text page quotes what the reader selected:

```rust
host.ui.set_markdown(NAMES.quoted, &self.quote);
```

- The file's `text=` shows until code writes.
- **Each part takes the Label's text theme's look** (next recipe), or
  gogo's, made from the Label's own size and color.
- **Markdown code writes runs nothing.** Its links open their addresses;
  `[words](name)` never reaches a `Run`, and `{$name}` shows as written.
  A reply from a server cannot press your buttons.
- `set_text` after it shows plain text again.
- A long text belongs on a `Document` (below): a Label lays its whole
  text out at once.

<!-- question How do I give Markdown my app's look? -->
A **text theme** gives each part of a rich text its look, once for the
whole page: headings, code, links, quotes, and on a Document its blocks
of code, rules, lists, pictures and tables. The dark variant of the
theme can pick its own:

```gogo
$accent = #2060FF
$tint = #EEF0F4

// Every part of a Markdown text, in the page's colors.
text_theme Reader spacing=12 {
    h1 font_size=28, font_color=$accent
    // Letters all one width: code's columns line up.
    code font="res://assets/Roboto Mono Regular.ttf"
    h2 font_size=20
    link font_color=$accent
    quote italic=true
    code_block background=$tint, corner_radius=6, padding=10
    quote_bar color=$accent, width=4
    rule color=border, height=2
    list indent=28, bullet="–"
    picture max_width=320, corner_radius=8, halign=center
    table border_color=border, header_background=$tint, padding=6
}

// The dark look's own: warm headings, quotes upright.
text_theme Night .Reader {
    h1 font_color=#FFD27A
    h2 font_color=#FFD27A
    quote italic=false
}

theme {
    text_theme = Reader
}

theme dark {
    $accent = #8AB4F8
    $tint = #2C2F38
    text_theme = Night
}

View textPage background=surface {
    Column width=fill, height=fill {
        Toggle darkLook on:change=darkChanged
        Document sample width=fill, height=fill, font_color=text, text=rich"""
                # A day at the lake
                > Bring a warm coat.

                - [The map](https://example.com/map)
                - The boat leaves at `9:15`

                | Day      | Weather |
                |----------|---------|
                | Saturday | Sun     |
            """
    }
}
```

- **A part it writes nothing for keeps gogo's look**, made from the
  text's own size and color: a heading 1 twice the size and bold.
- **A task is a `Check`** in its line (`- [ ] to do`, `- [x] done`), 0.8
  of the text's size unless `task size=14` says otherwise. It wears the
  page's `theme { Check … }` look, as every Check does; `task
  .TaskCheck` gives a text theme's tasks a style of their own. A copy
  gives "☐" or "☑".
- **`code font=` names a font whose letters are all one width**, so a
  table or a drawing in a block of code lines up. The build puts the
  file into the program. The tour uses Roboto Mono (SIL Open Font
  License 1.1: ship its `OFL.txt` with it).
- **`.Reader`** after the name starts from Reader's words; the nearer block's
  word wins.
- **The nearest pick wins**: the page's `theme { text_theme = … }`, a
  box's `theme text_theme=…` line, a Label's or a Document's own
  `text_theme=`.
- `surface`, `text` and `border` are gogo's colors that turn with the
  `dark` variant; `$accent` turns because `theme dark` writes it again.

The whole program turns dark when the user flips the switch. Its
`on:change=darkChanged` hands the new side to `Handler::DarkChanged`:

```rust
// The switch's new side turns the whole program: every
// page's colors and text theme, and the pages opened later.
Handler::DarkChanged(is_dark) => host.nav.set_theme_variant(if is_dark { "dark" } else { "" }),
```

- **Every page turns at the next frame**, the ones alive and the ones
  opened later: its colors, and every text built again in Night's looks.
  `program.set_theme_variant("dark")` does the same at start, for a
  dark mode the app saved with its settings.
- **A page shows the program's variant** on a control of its own with
  `host.nav.theme_variant()`; the tour's page sets its switch in `show`,
  which runs at each open and when a page above it leaves:

```rust
// At each open, and when a page above it leaves: the switch shows
// the program's theme variant, which another page may have turned.
fn show(&mut self, host: &mut Host<AppState>) {
    host.ui.set_value(NAMES.dark_look, if host.nav.theme_variant() == "dark" { 1.0 } else { 0.0 });
}
```

- **A page that differs** (a dark photo viewer in a light app) picks its
  own with `host.ui.set_theme_variant("dark")`, and keeps it when the
  program's changes.

<!-- question How do I let a person pick the accent color? -->
Write `accent` in your files where the accent color goes, and give the
program another with `host.nav.set_accent(color)`. Every page shows it at the
next frame, the ones opened later too, and so do gogo's own switches, sliders
and marks.

In the tour's lab ("Transitions") the tiles, the links and the slider say
`$accent`, which is gogo's `accent` in the color the lab starts in
(`examples/tour/ui/lab_look.gogo`):

```gogo
theme {
    // The color the lab starts in. The person picks another on the accent
    // page, and all that says `accent` follows (`AccentPage` in
    // `src/transitions.rs`).
    accent = #1BA1E2
}
$accent = accent
```

A press on a square of its accent page picks that color
(`examples/tour/src/transitions.rs`):

```rust
// All that says `accent` in the pages' files has the color from
// the next frame on, in the pages behind this one too.
host.nav.set_accent(ACCENTS[at].1);
```

- **A paler accent follows too**: `alpha(accent, 0.3)` for a picked row, `alpha(accent, 0.8)`
  for a button under the mouse.
- **Save the pick with your app's settings**, and set it at start with
  `program.set_accent(color)`. `host.nav.accent()` says which one is set.
- **`None` goes back** to the color each file says.
- **Pick colors that words read on**: a button in the accent has white words, and
  a link in the accent stands on your background.
- **A page that differs** picks its own with `host.ui.set_accent(color)`, and
  keeps it when the program's changes.

<!-- question How do I show a long text or a file? -->
A **Document** shows a long text: a help page, a Markdown file, a log. It
lays out only the blocks near its view, so a file of megabytes shows its
first lines at the next frame. A help page stands on the Document's own
line, as Markdown:

```gogo
View helpPage {
    Document help width=fill, height=fill, padding=12, text=rich"""
            # Saving

            Your notes are saved as you type.

            - **Ctrl+S** saves a copy.
            - [The guide](https://example.com/guide) has the rest.
        """
}
```

A file, and a text that the program makes, come from code, which writes
over the text of the line. The tour's text page shows a Markdown file that
is built into the program:

```rust
/// A Markdown file with every part a text shows (`ui/text_sample.md`).
pub const SAMPLE: &str = include_str!("../ui/text_sample.md");
```

```rust
// The text shows from the page's first frame.
fn loaded(&mut self, host: &mut Host<AppState>) {
    host.ui.set_markdown(NAMES.sample, SAMPLE);
}
```

- **It scrolls itself**, with the wheel, a finger and its bar. Never put
  it in a `Scroll`.
- **A text of many pages** belongs in a `.md` file, as the tour's: an
  editor shows it as Markdown, and a translator gets one file a language.
- `set_text` shows plain text, a block a line: a log, a file of code. A long
  line goes on past the edge; `wrap=true` on the Document folds it.
- **A file with pictures beside it**: `set_markdown_in(NAMES.sample,
  &text, folder)` reads `![Our lake](lake.jpg)` from that folder.
- **A long file**: read it into blocks on the thread that reads it from
  the disk, and the window does not stop for it.
  `host.ui.text_reader(NAMES.sample)` gives the reader the thread takes,
  `reader.read_markdown(text)` reads there, and
  `host.ui.set_read_text(NAMES.sample, read)` shows it.
- Nodes written inside the Document (a title) stack above its text and
  scroll with it.
- `host.ui.source_of(NAMES.sample)` gives back the text code wrote.

<!-- question How do I show a reply as it arrives? -->
An AI's reply comes a few words at a time. `append_markdown` adds the
new words to the end of a Document: only the last block is laid out
again, however long the text above it.

The tour's text page plays a reply a word at a time. The button starts
it with an empty text:

```rust
// The reply starts empty and grows in `frame`.
Handler::StreamReply => {
    host.ui.set_markdown(NAMES.sample, "");
    self.reply_left = REPLY;
}
```

Each frame adds the next piece:

```rust
// Once a frame while the page is drawn: adds the reply's next
// piece, up to the next space, every `PIECE_SEC`.
fn frame(&mut self, host: &mut Host<AppState>, dt_sec: f32) {
    if self.reply_left.is_empty() {
        return;
    }
    self.until_piece_sec -= dt_sec;
    if self.until_piece_sec > 0.0 {
        return;
    }
    self.until_piece_sec = PIECE_SEC;
    let end: usize = self.reply_left.find(' ').map_or(self.reply_left.len(), |space| space + 1);
    let (piece, rest) = self.reply_left.split_at(end);
    host.ui.append_markdown(NAMES.sample, piece);
    self.reply_left = rest;
}
```

- **The reader's selection stays** while the reply grows.
- **A last line that changes**, such as a command that runs and then ended:
  `host.ui.replace_markdown_end(NAMES.sample, old.len(), new)` writes the
  text's last bytes anew. What the reader selected stays selected, in those
  bytes too: a time that counts in a line does not take the selection away.
- `needs_frames` keeps frames coming while the reply arrives; the page
  asks for none once it is whole.

<!-- question How do I let the reader select, copy and quote? -->
A Document lets the reader select its words, with nothing to write:

- **With the mouse**: a press and a drag. A double click selects a word,
  a triple click its block, a shift click moves the selection's end.
- **With a finger**: hold a word for half a second. Handles show at the
  ends of the selection, and the edit bar offers Copy and All.
- **On the keyboard**: Ctrl+A selects the whole text, Ctrl+C copies it.
  A copy gives the words as they show: no stars, no bullets, a tab
  between a table's cells.

Code reads the selection. `selected_source` gives it as written, marks
and all; `selected_words` gives the words a copy gives. The tour's text
page quotes it on a Label:

```rust
/// Shows the reader's selection on the quote Label as a Markdown
/// quote, with its marks: a bold word stays bold.
fn quote_selection(&mut self, host: &mut Host<AppState>) {
    let Some(source) = host.ui.selected_source(NAMES.sample) else {
        host.ui.set_text(NAMES.quoted, "Select words in the text first.");
        return;
    };
    self.quote.clear();
    for line in source.lines() {
        self.quote.push_str("> ");
        self.quote.push_str(line);
        self.quote.push('\n');
    }
    host.ui.set_markdown(NAMES.quoted, &self.quote);
}
```

- `selection_color=` on the Document paints the highlight.
- A Label's words cannot be selected yet: a text to select belongs on a
  Document.

<!-- question How do I let a person edit a file? -->
Write `editable=true` on the `Document` that shows it:

```gogo
View filePage {
    Document file width=fill, height=fill, padding=12, line_numbers=true,
        editable=true, scroll_past_end=true, on:edit=fileChanged,
        on:change=saveFile, text="lives = 3\nspeed = 12"
}
```

That is a code editor: carets, undo, lines that move with Alt and an arrow
(REFERENCE.md, "A text to type in", lists the keys). Code writes the file's
text once, and then reads and changes it beside the person:

```rust partial
// The text of the file, when it opens.
host.ui.set_text(NAMES.file, &text);
// Saving, at Ctrl+S and at `on:change=` (the keyboard left a text that
// changed): the text as it is now, and from here on it counts as saved.
std::fs::write(&path, host.ui.source_of(NAMES.file).unwrap_or_default())?;
host.ui.runtime.mark_saved(NAMES.file);
// `on:edit=`: a dot on the tab while something is not saved.
let is_unsaved: bool = host.ui.runtime.is_changed(NAMES.file);
```

- **Change the text with `edit_text`, not with `set_text`**, while someone
  may be typing: it is one step of undo, and the caret stays at its letter.
  `set_text` is another text: its undo is gone.
- **Your page's shortcuts come first.** A `Page::shortcut` that takes Ctrl+S
  gets it while the text has the keyboard.
- **Keep what is not saved** a moment after it was typed, in your program's own
  folder: a program that is ended by force loses nothing then. At the next
  start show the file as it was with `set_text`, and put the typing back with
  `edit_text`: Ctrl+Z still takes it out.
- Ctrl+Tab still goes to the next tab; Tab indents.
- **`caret_line_color=#FFFFFF0C`** marks the line the caret is on.
- **Long lines go on past the edge**, and the text scrolls sideways. `wrap=true`
  folds them. To let the person choose, turn it from code, and keep their pick:
  `host.ui.runtime.set_prop(NAMES.file, prop::WRAP, wraps)`.
- **`scroll_past_end=true`** lets the last line come up to the top of the
  view, as VS Code does. Leave it out for a log or a chat, whose newest
  words belong at the bottom.

<!-- question How do I show pictures and tables in Markdown? -->
Write them as Markdown writes them. The tour's sample
(`examples/tour/ui/text_sample.md`) ends with both:

```markdown
| Part | Its line in a text theme | Shown on |
|:---|:---:|---:|
| a heading | `h1` to `h6` | a Label, a Document |
| a block of code | `code_block` | a Document |

![Hills at dawn](res://ui/pictures/hills.png)
```

- **`res://…` is built into the program**: every `.md` file under the
  crate's folder puts the pictures it names into the build, so they
  show in the text's first frame.
- **A file's picture** (`lake.jpg`) is read from the folder
  `set_markdown_in` names. **A web picture** (`https://…`) is fetched by
  TurboDot on a thread (its `web_pictures` feature, on by default). Its
  words show until it lands; then the text shows the picture, and what
  the reader looks at stays still.
- A picture is never made bigger than its file; the text theme's
  `picture max_width=` and `max_height=` make it smaller.
- **A table on a Document is a grid**: `:---:` centers a column, `---:`
  puts it at the right. Its head row is bold. A copy gives a tab between
  cells, so a spreadsheet takes it pasted.
- `~~words~~` draws a line through the words.

<!-- question How do I handle a link in Markdown myself? -->
A link in Markdown to a web page opens in the browser, and one to a mail
(`mailto:`) in the mail program, with no code. TurboDot opens no other
address by itself. A link that should open a page of your program gets an
address of your own, `[settings](tour:settings)`, and the Document's
`on:run_activate=` handler opens it:

```gogo
View textPage {
    Document sample width=fill, height=fill, on:run_activate=linkPressed,
        text=rich"Pick a language in the [settings](tour:settings)."
}
```

```rust
// A link whose address names a page of the program opens
// it here. A web page's opens in the browser.
Handler::LinkPressed(link) => {
    if host.ui.link_url(NAMES.sample, link) == Some("tour:settings") {
        host.nav.go(SettingsPage);
    }
}
```

- The handler hears the link's id: its place among the text's links,
  from `LinkId(0)`. `link_url` reads its address.
- `event.prevent_default()` keeps TurboDot from opening a web page's or
  a mail's address. Without it the address opens after the handler.
- Any other address (`file:`, `tel:`, an app's own) opens nothing by
  itself: a Markdown file from elsewhere could name a program on the disk,
  and the OS would run it. A handler that knows the address is safe opens
  it with `host.platform.open_url(address)`.
- The same works on a Label that shows Markdown.
- A block of code can be one link: put it on the line that opens the block,
  `` ```diff [48 more lines](tour:changes) ``. The words show as the block's
  last line, and a press anywhere on the block goes to the handler. To unfold
  the block in its place, write the longer text and call
  `host.ui.runtime.keep_view_still(NAMES.sample)`: what the reader pressed stays
  where it is.

<!-- question How do I put a Copy button on a block of code? -->
Write a `template CodeBlock` in the Document that shows the text. It holds what
each block of code shows: `CodeLines` is where the code's lines go, and a
handler in it gets the block:

```gogo
View chatPage {
    Document reply width=fill, height=fill, padding=12, text=rich"""
            Run the tests:

            ```sh
            cargo test
            ```

            Then change the speed:

            ```rust
            let speed = 12.5;
            ```
        """ {
        template CodeBlock for_type=sh {
            Row spacing=6 {
                CodeLines
                Button copy valign=top, text="Copy", on:activate=CopyCode
                Button run valign=top, text="Run", on:activate=RunCode
            }
        }
        template CodeBlock {
            Row spacing=6 {
                CodeLines
                Button copy valign=top, text="Copy", on:activate=CopyCode
            }
        }
    }
}
```

```rust partial
Handler::CopyCode(code) => {
    host.platform.copy_text(&code.text);
    // The button that was pressed, in the boxes of that block.
    host.ui.set_text(NAMES.reply_code.at(code.row).copy, "Copied");
}
// `run_in_shell`: your program's own.
Handler::RunCode(code) => self.run_in_shell(&code.text),
```

- **`for_type=sh`** is for the blocks that open with three backticks and
  `sh`, `bash` or `zsh`. The template with no `for_type=` is for every other
  block of code.
- **The lines fold beside the buttons**: `CodeLines` has the room that they
  leave.
- **`NAMES.reply_code`** is the template with no `for_type=` of the Document
  `reply`, `NAMES.reply_sh_code` the one for `sh`.
- **Run only what the person pressed.** The text may come from elsewhere, and
  a command can delete files: show it, and let the person start it.

<!-- question How do I draw a block of code my own way, as a chart? -->
Leave `CodeLines` out of the template: the block then shows your boxes in place
of its lines. `on:change=` hands your code each block that comes into view, and
again when its text grows:

```gogo
View chatPage {
    Document reply width=fill, height=fill, padding=12, text=rich"""
            Seconds a build takes:

            ```chart
            before 21
            after 9
            ```
        """ {
        template CodeBlock for_type=chart, on:change=ChartChanged {
            Surface bars draw=commands, width=fill, height=120
        }
    }
}
```

```rust partial
// A line of the block is a name and a number: `before 21`.
Handler::ChartChanged(code) => self.draw_bars(host, NAMES.reply_chart_code.at(code.row).bars, &code.text),
```

- **The text stays readable** where nobody draws it: GitHub shows the lines.
- **Under the lines, not in their place**: a `Column` with `CodeLines` and your
  box. A box that starts with `visibility=gone` opens when a button's handler
  shows it, and its block gets as tall as it needs.
- **What your handler writes shows in the same frame.** A block keeps its boxes,
  so it is asked for once, not at each scroll.

<!-- question How do I show a colored dot or my own icon as a bullet? -->
Write a `template Bullet` for each sort of item in the Document that shows
the text, with any boxes in it:

```gogo
View chatPage {
    Document steps width=fill, height=fill, padding=12, text=rich"""
            - [worked] Build it
            - [failed] Run the tests
            - [running] Publish it
        """ {
        template Bullet for_type=running {
            Image 12x12, source="res://ring.svg", is_playing=true, halign=right, valign=center
        }
        template Bullet for_type=worked {
            Circle 8x8, color=#3FB950, halign=right, valign=center
        }
        template Bullet for_type=failed {
            Circle 8x8, color=#FF7B72, halign=right, valign=center
        }
    }
}
```

An item that starts with such a name in square brackets has those boxes where
its bullet would be: `- [worked] Run the tests`. The build makes a type of the
names, so the code that writes the text can't misspell one:

```rust partial
// "- [worked] Run the tests"
let step: String = format!("- {} {title}", if has_failed { Bullet::Failed } else { Bullet::Worked });
host.ui.append_markdown(NAMES.steps, &step);
```

- **`halign=right, valign=center`** puts a small box where a bullet stands.
- **Wider than a bullet**, as a small chart: write how wide it is on the
  template's line, `template Bullet for_type=running, width=72 { … }`, and the
  item's words start right of it.
- **A name that no template has shows as words**, and so does the whole text
  on GitHub: `[worked] Run the tests`, after a plain bullet.
- **One sort turns into another** when code writes the text again. For the last
  line of a long text, use `replace_markdown_end`.
- **A template with no `for_type=`** is every other bullet of the text.

<!-- question How do I let the reader tick a task? -->
A task in Markdown (`- [ ] buy milk`) shows as a `Check`. With no
handler it only shows what the text says: a tap on it does nothing.
Give the Label or the Document an `on:task_toggle=` handler, and a tap
on the Check or on the task's words ticks the task:

```gogo
View textPage {
    Document sample width=fill, height=fill, on:task_toggle=taskTicked, text=rich"""
            - [ ] Buy milk
            - [x] Call Anna
        """
}
```

```rust
// A tap on a task's Check: the text code wrote gets the
// task's new side, so it says what the reader sees.
Handler::TaskTicked(task) => {
    let mut text: String = host.ui.source_of(NAMES.sample).unwrap_or_default().to_string();
    if task.write_into(&mut text) {
        host.ui.set_markdown(NAMES.sample, &text);
    }
}
```

- **The tap flips the Check at once.** The handler hears a
  `TaskToggle`: `index`, the task's place among the text's tasks, from
  0; `is_done`, its new side; and `at`, the byte of its `[` in the
  Markdown code wrote.
- **`write_into` writes `[x]` or `[ ]` at that byte.** It writes nothing
  and returns false when the text holds no task's mark there: a text
  other than the one the reader tapped.
- **gogo never edits the text code wrote.** Code writes it again, so a
  copy and the next `set_markdown` say what the reader sees. An app that
  keeps its tasks elsewhere ticks them there instead, by `index`.
- The tap is the text's: the Check sends no `change` of its own.
- A test taps a task with `program.tap_task(NAMES.sample, 1, t)`;
  `task_check` finds the Check that shows a task.

<!-- question How do I pin something to a screen corner or edge? -->
Say *where* with `halign`/`valign`, push off the edge with margins — on a
free layer that is all it takes:

```gogo
Layers screen {
    Button fab halign=right, valign=bottom, margin=16, text="+"       // corner
    Panel banner valign=top, width=fill, margin_left=12, margin_right=12,
            margin_top=20 {                                           // edge, inset both sides
        Label text="pinned to the top edge", font_size=15
    }
    Column hud halign=left, valign=top, margin_left=30, margin_top=20 { ... }
}
```

Margins are **signed** — positive sits inside, negative hangs past the
edge — and they carve whatever box the axis already has: an inset of a
filled/default axis (the unnamed edge stays at the parent's edge), an
offset of the pinned edge under alignment, and a pin of a natural-size box
on a `hug` axis.

```gogo
// a bar whose bottom 30 epx (its labels) hang below the screen edge:
Layers bar width=fill, valign=bottom, height=80, margin_bottom=-30
// parked fully past the bottom (off-screen until a state lifts it):
Layers tray valign=bottom, height=50, margin_bottom=-90
// two per-edge keys with no alignment pin BOTH edges — the box spans:
Rectangle rule margin_left=20, margin_right=20
```

A per-edge key on the far edge of an aligned axis moves nothing, and the
build says nothing. On a centered axis one margin shifts the box by half
of it: the box is centered in the room the margins leave. Two margins
beside an exact size for that side (`margin_left` with `margin_right`
beside `width=200`, or the pair for the height) are a build error
(G1006). The `margin=N` shorthand writes all four sides, so beside an
exact size on a side with no alignment it is the same error: give that
side an alignment, or drop the size. For poses that *change* at runtime
(drawer open/closed), declare an `arrangement` (two recipes down); for
transient motion, animate `translate` (next recipe).

<!-- question How do I keep content out of the notch (safe area)? -->
Give the element `safe` margins or padding — `safe` is a length value that
reads the screen's inset for that edge. The host program writes the four
insets (in epx) whenever they change, on rotation for example:

```rust
    // The screen's insets in epx: left, top, right, bottom.
    host.rt.safe = EdgesEpx::new(0.0, 24.0, 0.0, 0.0);
    host.rt.dirty = true; // a plain field: say that the page must lay out again
```

In the file:

```gogo
Layers screen {
    Image photo width=fill, height=fill      // full-bleed: under the cutout
    Layers content margin=safe {             // carved clear of every inset
        Column menu halign=left, valign=top, margin_left=30, margin_top=20 { ... }
        Button back halign=left, valign=bottom, text="back"
    }
}
```

Opt-in, per edge: name only the edges the element actually reaches
(`margin=safe` / `padding=safe` are the all-four sugar — right for a
full-screen frame like this one; a docked panel names its edges, next
recipe). Design offsets compose structurally: the safe layer supplies the
cutout inset, `margin_top=20` stays the pure design value — no arithmetic,
no code-behind re-deriving offsets. Full-bleed layers (backdrops, canvases,
scrims) simply name no safe edges. See REFERENCE "Safe-area insets". For
lists that should scroll UNDER the cutout, the padding goes on the scroll
content — next recipe.

<!-- question How do I let a list scroll under the notch? -->
Put the `safe` padding on the scroll CONTENT, not around the Scroll.
Around it the insets frame the viewport, and scrolling rows cut off at the
safe line in mid-air — looks broken. On the content they pad the scrolling
block instead: at rest the first row sits clear of the cutout, and scrolled
rows glide under it and clip at the physical screen edge:

```gogo
// a left-docked sidebar: only left and top can ever meet a cutout
Scroll gallery allow=vertical, bars=never {
    Panel rows padding_left=safe, padding_top=safe, padding_bottom=20 {
        Column list spacing=0 { ... }
    }
}
```

Name only the edges the element actually REACHES: `safe` knows the
screen's insets, not where your panel sits, so a left-docked sidebar takes
left/top — naming the right would widen it with dead space on the far side
(user-caught, D73). Design values go on the remaining edges of the same
element (`padding_bottom=20` = scroll room after the last row). WHERE the
padding sits in the tree says WHETHER the inset scrolls.

<!-- question How do I make a fixed-width panel's plate reach under the cutout? -->
The safe-inset SPACER. A right-docked 320-wide panel whose smoke should
run to the physical screen edge is "320 + the right inset" — a sum the
language deliberately can't write. Say it structurally instead: an EMPTY
panel is exactly as wide as its padding, so a box with `padding_right=safe`
IS the inset — zero on every device without a side cutout. Give it the
same background and the two plates read as one:

```gogo
Row dock width=fill, valign=bottom, spacing=0 {
    Panel push width=fill                          // the star: docks the pair right
    Panel pane width=320, background=#222222EE { ... }
    Panel edge background=#222222EE, padding_right=safe   // the `+ inset` term
}
```

Content stays in the honest 320 box, the plate reaches the edge, and no
value was computed anywhere — the WPF star trick plus a box whose width
is the inset itself.

<!-- question How do I slide a panel off-screen? -->
Pick the leg that matches what "off-screen" means:

**It's hidden when off** (a gallery, a toast): declare the VISIBLE position in
layout, start `visibility=gone`, and let show/hide play transient motion — the
slide is a visual-only offset transform, so layout never moves and the
transform disarms itself at rest:

```gogo
anim appear duration_each=0.5, easing=cubic_out {
    panel.translate.x from=-60, to=0
    and panel.opacity from=0,   to=1
}
anim disappear duration_each=0.25, easing=cubic_out {
    panel.translate.x to=-60
    and panel.opacity to=0
}

Panel panel visibility=gone, halign=left, height=fill,
        on:show=play(appear), on:hide=play(disappear) { ... }
```

Flipping the visibility runs the pair (the hide plays first, then hides and
restores the base look). Played mid-flight, the opposite anim starts each
line from the current value unless the line names a `from=`: `disappear`
turns around where the panel is, `appear` jumps back to its `from=`.

**It stays off-screen as a standing pose** (a parked tile, a collapsed
drawer): that's an `arrangement`, not an anim — next recipe.

<!-- question How do I make a two-position panel (drawer, toolbar, parked tile)? -->
Declare the base pose in layout, declare the other pose as an `arrangement`
with a `when` block, and time the flip with a `transition`:

```gogo
arrangement expanded

transition duration=0.3, easing=cubic_out

when expanded {
    bar.margin_bottom = 0
    tile.margin_right = 0
}

Layers chrome {
    // base pose: the bar hangs 30 below the edge, the tile parks past the corner
    Layers bar width=fill, valign=bottom, height=80, margin_bottom=-30, background=panel { ... }
    Button tile 60x60, halign=right, valign=bottom,
            margin_right=-80, margin_bottom=200, text="fullscreen"
}
```

From code, `Runtime::go` tweens both nodes there with the matching rule,
and going back to `BASE` tweens home (going home mirrors the entering
rule). On a page compiled while the program runs, the arrangement is found
by its name:

```rust
    let expanded = ArrangementId::from_index(host.page.arrangements.iter().position(|a| host.page.str(*a) == "expanded").expect("arrangement expanded"));
    host.rt.go_id(expanded);
```

```rust
    host.rt.go_id(gogo_ui::BASE); // back to what the page declares
```

A build generates an `enum Arrangement` per page, and the calls are then
`rt.go(Arrangement::Expanded)` and `rt.go(Arrangement::Base)`. Or flip
straight from markup: `on:activate=go(expanded)`. The active pose holds
across rotation and hot reload — that's what makes an arrangement the right
home for a standing pose, where an anim's end value is only where the anim
happened to stop. `Runtime::arrangement_is` asks which pose is in force.

Scope rules to EXACT pairs and the other flips snap declaratively — a
switch whose option poses glide into each other while entering or leaving
Off seats instantly needs no code flag:

```gogo partial
transition option1 -> option2 duration=0.5, easing=cubic_out
transition option2 -> option1 duration=0.5, easing=cubic_out
// no rules touching base — those flips snap
```

Pose tweens run current seat -> new seat, so a mid-flight re-flip glides
from wherever the node visually is (WPF To-animation feel) — never a snap
back to the full offset. When one node needs its own pace inside the same
flip — a plate sliding slower than the tiles it backs, or a toast that must
snap to its seat while only its opacity fades — give THAT node an exact
pair rule; `duration=0` means "this node snaps":

```gogo partial
Rectangle plate 60x120 {
    transition option2 -> option1 duration=0.6, easing=cubic_out
    transition option1 -> option2 duration=0.4, easing=cubic_out
}
```

To place such a switch twice on one page, write it as a `widget` and move
its `arrangement` lines, its rules and its `when` blocks inside, beside
the body: each instance is then in an arrangement of its own, and code
sets one with `rt.go_in(&NAMES.<instance>, …)` (REFERENCE, "Arrangements
inside a widget"). Written as the page's arrangements, the two would flip
together.

The switch's `anim` blocks move inside too. Each instance then has its
own copy, and code plays one with `rt.play_in(&page, &NAMES.<instance>,
<Widget>Anim::<Name>, …)` (REFERENCE, "Playing").

<!-- question How do I slide a box my code moves (a floating bar, a tab underline)? -->
When the code picks the spot (above the tapped photo, under the picked
tab), there is no fixed pose to name. Give the properties their own
timing, then just write them:

```gogo
transition commandBar.{margin_left, margin_top, opacity} duration=0.4, easing=expo_in_out
transition underline.margin_left duration=0.4, easing=expo_in_out

View page {
    Layers area {
        Panel commandBar overlay=true, halign=left, valign=top, width=108, height=57,
                visibility=gone { … }
    }
    Rectangle underline halign=left, valign=bottom, width=53, height=3, color=accent
}
```

```rust partial
// Every write slides from where the box shows now; a write mid-slide
// turns around. `tab_x` and `y` are lengths (`Epx`).
rt.set_prop(NAMES.underline, prop::MARGIN_LEFT, tab_x);

// Show the bar floating in: land the start values at once, then write
// the end values.
rt.set_prop_instant(NAMES.command_bar, prop::MARGIN_TOP, y - Epx(28.0));
rt.set_prop_instant(NAMES.command_bar, prop::OPACITY, 0.0);
rt.set_visible(page, NAMES.command_bar, true);
rt.set_prop(NAMES.command_bar, prop::MARGIN_TOP, y);
rt.set_prop(NAMES.command_bar, prop::OPACITY, 1.0);
```

A re-layout (rotation, a new size) that re-seats the bar should use
`set_prop_instant` so it doesn't drift. Writes to a hidden box land at
once. `visibility` itself never slides — fade `opacity`.

<!-- question How do I lay a view out differently in landscape? -->
`when screen.<class>` blocks — a second pose axis the HOST drives, not a
button. The host program names the screen's size class and orientation
whenever the screen changes size (five fixed classes: portraitSmall /
portraitMedium / portraitLarge / landscapeSmall / lotsOfSpace):

```rust
        // Tell the page which `when screen.*` words hold.
        hosted.rt.set_screen(&hosted.page, Orientation::from_view(hosted.screen.size()), ScreenClass::from_view(hosted.screen.size()));
```

The page's matching block applies, instantly:

```gogo partial
when screen.landscapeSmall {
    optionsPane.halign = left     // docked at the left edge,
    optionsPane.width = 280       // 280 wide,
    optionsPane.margin_left = 60  // 60 in from that edge
    hint.opacity = 0.5
}
```

Pose keys are margins, `width`/`height`, `halign`/`valign` and any style
prop. A posed alignment replaces the declared alignment word and nothing
else: the declared margins and size stay unless the pose writes them too.
That's how a stretch-with-margins portrait panel becomes a docked
fixed-width landscape one. (An arrangement can re-anchor too: its flip
glides the box to the new seat.)

It composes with arrangements: a dialog holding its `expanded` pose on a
rotated screen keeps BOTH — a key both set goes to the block written later
in the file, each keeps the rest, and closing the pose lands back on the
landscape seat, not on the portrait base. No transition rules here: a
rotation is the OS snapping the window, and the pose snaps with it.

When the layout question is "is the screen SIDEWAYS?" — not "how much
room is there?" — key the ORIENTATION axis instead (the same
`set_screen` call names it; two fixed values):

```gogo partial
when screen.landscape {          // wider than tall, any size
    bodyStack.visibility = gone
    wideRow.visibility = visible
}
```

Don't spell "landscape" by enumerating the landscape-ish classes
(`landscapeSmall` + `lotsOfSpace`): `lotsOfSpace` also covers big
PORTRAIT screens, so an upright tablet would wear the sideways layout —
and the duplicated blocks drift apart over time. One target never takes a
class pose AND an orientation pose (G3005 — both can hold at once);
when you mean the intersection, compose them, orientation first:
`when screen.landscape screen.lotsOfSpace { ... }`.

When a pose only makes sense with an arrangement open ON a certain screen
— say the expanded panel needs a second column just in landscape — compose
the conditions in one block, arrangement first (the second slot takes a
class or an orientation):

```gogo partial
when expanded screen.landscapeSmall {
    optionsPane.margin_left = 300   // only while BOTH hold; wins any key
    hint.opacity = 0.25             // the single-axis blocks also set
}
```

Either half dropping releases the block back to whichever single-axis pose
still holds.

When landscape needs a node in a DIFFERENT PARENT — a stack that becomes a
second column, a panel that joins the app bar — declare a `seat` where it
goes and move it from the when (a pose can't reparent, but the seat
response can):

```gogo
Row {
    Column mainColumn {
        ...recents...
        Column savedStack { ... }   // rests here, below the recents
    }
    seat sideSeat                   // hugs to zero until occupied
}

when screen.landscapeSmall {
    savedStack.seat = sideSeat      // beside the recents, instantly
}
```

Dropping the condition returns the stack to its declared spot. When a
MORE specific condition needs the node back where the class alone moved
it FROM — the panel leaves the app bar again while a dialog is open —
`home` is the reserved return target:

```gogo partial
when expanded screen.landscapeSmall {
    savedStack.seat = home          // back at its declared spot while BOTH hold
}
```

See the seat card for the full rules.

A pose may also RESIZE any child in place — a `width`/`height`/
`min_width`/`min_height` written in a `when` block behaves exactly as if
the file had declared it, for as long as the condition applies (D249).
On a flow child a posed `width`/`height` takes the child out of the
leftover-space split (the star space moves to whoever still fills — how
an app bar's back column narrows to make room); on a free child it moves
the box AND the minimum it reports, so a pose can shrink a node below
its declared size:

```gogo partial
when screen.landscapeSmall {
    backColumn.width = 60           // pinned; the slot column takes the star
}
when screen.portraitSmall {
    sideRail.width = 50             // below the declared 60 — and it shows 50
}
```

A declared `min_width`/`min_height` floor still clamps every posed size
(declare `min_width=30` and a posed `width=20` renders 30 — the floor
rule), and a posed `min_*` replaces the declared floor for as long as
its block applies. Margins on container children stay build errors (G1014)
— the parent seats its children; a pose may write the SIZE and the
alignment a child may write there (`halign` in a `Column`).

<!-- question How do I make one button expand AND collapse a panel? -->
`toggle(pose)` — the disclosure button. The press goes to the pose when
base is active and comes home when the pose is: `go(active == pose ? base
: pose)` in one word. Style the button THROUGH the pose (the `when` block
reaches it like any node — numbers, booleans, colors and the motion words),
so its look can never disagree with the panel:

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

Keep the button **momentary** — don't add `toggle=true`. A toggle-MODE
button holds its own selected state next to the pose's, and the two drift
apart the moment anything else flips the pose (a second button, code,
`go(base)` anywhere), and the build says nothing. The pose IS the state.

<!-- question How do I slide content open smoothly (animated expand)? -->
`reveal_y=` — the node's layout SPACE as a 0..1 fraction. `visibility` is a
word and words snap; a fraction is a float, and floats tween under the
`transition` rule — so the label below slides open and the panel border
grows WITH it, no magic heights to maintain:

```gogo
arrangement expanded

transition duration=0.2, easing=cubic_out

when expanded {
    hello.reveal_y = 1     // grant the label its space — the slide
    hello.opacity = 1      // and fade it in on the way
}

Panel border_color=red, border_thickness=1, padding=5, corner_radius=9 {
    Column {
        Button more text="v", 50x50, on:activate=toggle(expanded)
        Label hello text="Hello, Gogo", reveal_y=0, opacity=0
    }
}
```

Collapsed, the label earns no height (clipped past its top edge, taps
included) but stays alive; expanding tweens the fraction to 1 and every
sibling reflows each frame. The resting value on the node's line is what
DECLARES the channel — a `when` or anim driving `hello.reveal_y` without it
is a build error. `reveal_x=` slides horizontally the same way. It works
under any parent: in a `Column`/`Row`/`Grid` the siblings close up as the
box shrinks; under `Layers` the box shows its fraction from the edge its
alignment names.

<!-- question How does the user make a pane wider, and find it so next time? -->
Write a `Splitter` between the two panes:

```gogo
View panesPage {
    Row width=fill, height=fill {
        Column names width=160, min_width=100, max_width=300 {
            Label heading text="Notes", width=fill, clip_text=end
        }
        Splitter
        Panel note width=fill, min_width=120 { Label trip text="Trip" }
    }
}
```

That is all of it: the line lights under the mouse, the mouse shows the
resize cursor, the bar stops at the limits of both panes, and the arrow
keys move it.

The bar moves the pane whose size is a number. The other one is `fill`
and takes what is left, so a wider window gives it all the new room. Two
editors side by side want their shares instead: write `width=fill` on
both, and the bar trades the one's share for the other's. In a `Column`
the bar moves up and down, and it is all `height=`.

To find it so next time, keep the page's layout with what your program
saves:

```rust
fn loaded(&mut self, host: &mut Host<AppState>) {
    // Before the first frame: the page opens as it was left.
    host.ui.restore_layout(&host.app.panes_layout);
    host.nav.set_child_page(NAMES.note, NotePage::new("Trip".to_string()));
}

fn left(&mut self, host: &mut Host<AppState>) {
    host.app.panes_layout = host.ui.save_layout();
}
```

- **One value is the whole page's.** A `SavedLayout` holds every pane the
  person sized, by its name in the file. A second `Splitter` is saved
  with no new code.
- **It holds what they changed and nothing else.** A size you change in
  the file later reaches everyone who never touched that pane.
- **On disk** it is yours to write: it is `serde`'s, so
  `serde_json::to_string(&layout)` gives `{"names":{"width":300.0}}`.
- **"Reset layout"** is `host.ui.reset_layout()`.
- **Name the panes.** One with no name cannot be saved; the build warns
  (G7027).
- **A pane may be a page of its own**: `ChildPage note page="note_page.gogo",
  width=fill` beside the `Splitter` (the tour's panes page).

<!-- question How does the person arrange the panes of a page? -->
Put the panes in a `Dock`. The person drags a pane by its tab to any
other place, moves the bars between them and picks their tabs; the file
says where everything is at the start. This is
the tour's desk page (`examples/tour/ui/desk_page.gogo`), a list of notes
with the open ones beside it:

```gogo
View deskPage {
    Dock desk width=fill, height=fill, on:close=PaneClosed, on:pane_from_outside=NoteArrived {
        // What each pane's tab shows.
        template Tab $title="", $close_button=visible {
            Row spacing=8, padding=8 {
                Label title text=$title
                Button close text="x", visibility=$close_button, on:activate=PaneClosed
            }
            when selected background=#2C2F38
        }
        // Where the panes are until the person moves them.
        layout Row {
            Pane list title="Notes", close_button=gone, width=140, min_width=100 {
                Column width=fill, height=fill {
                    List titles width=fill, height=fill, select=off, on:activate=NotePressed, on:drag_out=NoteDraggedOut {
                        empty { }
                        repeat shelf by $item.title {
                            ListItem title padding=8 { Label words text=$item.title }
                        }
                    }
                    Button toggle text="Summary", on:activate=ToggleSummary
                }
            }
            Tabs editors {
                repeat notes by $item.title {
                    Pane note title=$item.title, min_width=120 {
                        ChildPage paper width=fill, height=fill
                    }
                }
                empty { Label hint text="Open a note" }
            }
            Pane summary title="Summary", width=120 {
                Label count text=""
            }
        }
    }
}
```

Read the `layout` block as a picture: a list 140 wide, the open notes in
what is left, a summary 120 wide. The bars between them need no line.

The open notes are data, as in any `repeat`. Hand the Dock an item a note
and it has a pane a note. Each pane here holds a page of its own:

```rust
        /// Hands the Dock a pane a note, and each new pane its page.
        fn show_notes(&self, host: &mut Host<AppState>) {
            let items: Vec<Item> = self.open.iter().map(|title| Item::Record(vec![("title".to_string(), ItemValue::Str(title.clone()))])).collect();
            host.ui.set_items(NAMES.notes, &items).expect("a title a note");
            host.ui.set_text(NAMES.count, &format!("{} open", self.open.len()));
            for title in self.open.clone() {
                let key: ItemKey = ItemKey::from(title.as_str());
                let Some(pane) = host.ui.row_for_key(NAMES.desk, &key) else { continue };
                // Made at the first call for this key; the page is there as
                // it was left when its pane moves or its tab is picked.
                host.nav.show_child_page(NAMES.notes.at(pane).paper, key, move || NotePage::new(title));
            }
        }
```

The build writes the panes as an enum, named from the Dock's name (`Dock
desk` gives `DeskPane`): `DeskPane::List`, `DeskPane::Summary`, and
`DeskPane::Note(key)` for a note's. To open a note, add it and pick its
pane:

```rust
        /// Opens `title`, or picks its pane when it is open.
        fn open_note(&mut self, host: &mut Host<AppState>, title: &str) {
            if !self.open.iter().any(|open| open == title) {
                self.open.push(title.to_string());
                self.show_notes(host);
            }
            host.ui.pick_tab(NAMES.desk, &DeskPane::Note(title.into()));
        }
```

A press on a title opens its note behind the tab in use. To let the person
say where it opens, let them drag the title there: `on:drag_out=` on the
List hears the drag, `on:pane_from_outside=` on the Dock hears where the
title was let go.

```rust
                // Dragged out of the list: its name follows the pointer, and
                // the Dock shows where the note will open.
                Handler::NoteDraggedOut(ItemKey::Str(title), _) => _ = host.drag_as_pane(ItemKey::from(title.as_str()), DragLabel { name: &title, icon: None, hint: "Esc to cancel" }),
                // Let go over the Dock: the note opens where the mark was.
                Handler::NoteArrived => {
                    for pane in host.panes_from_outside() {
                        let OutsidePane::Row(ItemKey::Str(title)) = pane else { continue };
                        self.open_note(host, &title);
                        if let Some(pane) = host.ui.row_for_key(NAMES.desk, &ItemKey::from(title.as_str())) {
                            host.ui.land_panes_from_outside(&[pane]);
                        }
                    }
                }
```

Esc ends the drag, and a title let go over the list stays there. A list in
a page of its own works the same: the Dock's page then asks
`host.with_page_of_outside_panes` which row came.

No pane closes by itself. The close button and Ctrl+W ask, and the page
takes the note out of its list:

```rust
                // A tab's own button, Ctrl+W. No pane closes by itself: the
                // page takes the note out of its list.
                Handler::PaneClosed(DeskPane::Note(key)) => {
                    if let Some(pane) = host.ui.row_for_key(NAMES.desk, &key) {
                        host.nav.close_child_page(NAMES.notes.at(pane).paper, key.clone());
                    }
                    self.open.retain(|title| ItemKey::from(title.as_str()) != key);
                    self.show_notes(host);
                }
```

The summary is written in the file, so there is no item to take out. Its
close button hides it, and the list's button shows it again:

```rust
                // Written in the file, so it is hidden: it keeps its place.
                Handler::PaneClosed(DeskPane::Summary) => host.ui.set_visible(NAMES.summary, false),
                Handler::PaneClosed(DeskPane::List) => {}
                Handler::ToggleSummary => {
                    let is_hidden: bool = host.ui.is_pane_hidden(NAMES.summary);
                    host.ui.set_visible(NAMES.summary, is_hidden);
                }
```

The notes get the room while it is hidden, and it comes back where it was,
as wide as it was. Keep no `bool` of your own: the saved layout has it.

To find it all as it was left, keep the layout with what your program
saves:

```rust
        fn loaded(&mut self, host: &mut Host<AppState>) {
            // Before the first frame: the page opens as it was left.
            host.ui.restore_layout(&host.app.desk_layout);
            self.open = host.app.desk_notes.clone();
            self.show_notes(host);
            // The list: each title opens its note.
            let titles: Vec<Item> = ["Trip", "Ideas"].map(|title| Item::Record(vec![("title".to_string(), ItemValue::Str(title.to_string()))])).into();
            host.ui.set_items(NAMES.shelf, &titles).expect("a title a note");
        }

        fn left(&mut self, host: &mut Host<AppState>) {
            host.app.desk_layout = host.ui.save_layout();
            host.app.desk_notes = self.open.clone();
        }
```

- **The layout may come before the notes.** A saved pane whose note is
  not there yet keeps its place until `set_items` brings it, so the page
  is laid out once.
- **On disk** the layout is plain words, by the panes' names:
  `{"desk":{"row":[{"width":180.0,"tabs":["list"]},{"fill":1.0,"name":"editors","tabs":["note:Trip"]},{"width":120.0,"tabs":["summary"]}]}}`.
- **A pane you add to the file later** shows for everyone, at the place
  the file gives it, also for a person with a saved layout.
- **"Reset layout"** is `host.ui.reset_layout()`.
- **Nothing to write for the drag.** A tint shows where the pane will go,
  Escape puts it back, and `save_layout` has the new place.
- **The strips and the bars** take their looks from two more lines in the
  Dock: `template TabBar height=34, background=#24262E` and `template
  Splitter color=#3A3D46`.
- **A button after the last tab**, as "+" in a browser, goes in the block of
  `template TabBar`. Around it, `when selected` says that the person is in
  that group of tabs:

  ```gogo partial
  template TabBar height=34, background=#24262E {
      Row newNoteRoom visibility=gone {
          Button newNote text="+", accessibility_name="New note", valign=center, on:activate=NewNote
      }
      when selected newNoteRoom.visibility = visible
  }
  ```

  At the strip's right end instead, as in VS Code: a line `gap fill` before
  the `Row`.
- **The same panes in more than one place?** Write the Dock in a widget.
  Each copy has its own panes and layout, and a widget with code opens and
  closes them itself: the tour's `examples/tour/ui/workbench.gogo`, placed
  twice by `benches_page.gogo`.
- **Only two panes, and they stay where they are?** A `Splitter` between
  them is less to write: the recipe above.

<!-- question How do I make something fill the leftover space? -->
`width=fill`. In a container:

```gogo
Row spacing=8 {
    Label label text="Size", font_size=15, valign=center
    Slider sizeSlider width=fill, min=1, max=100   // WPF "*"
}
```

On a `Layers` free layer, the same words — the filler fills, a margin skips
past the fixed part:

```gogo
Layers row min_height=48 {
    Image icon source="res://icon.png", size=32x32, valign=center, margin_left=8
    Label title width=fill, height=fill, margin_left=48,
        font_size=15, vertical_alignment=center
}
```

Filling siblings split the space by weight — `width=fill(2)` takes twice a
plain `fill`'s share (WPF `2*`). Weights divide the *leftover*, not the
parent: fixed and `hug` siblings take their sizes first.

<!-- question How do I line up a form (label / control / value columns)? -->
Stacks can't share tracks across rows — that's `Grid`. Declare the columns
once, then each `row { }` is one line of the form; placement IS the
structure, no coordinates:

```gogo
Grid cols=[hug, fill, 60] {        // label hugs, control stretches, value 60
    row { Label a text="Size";     Slider s;  Label sv }
    row { Label b text="Hardness"; Slider h;  Label hv }
    row height=fill {
        Layers preview col_span=3      // one cell spanning all three tracks
    }
}
```

Moving a form row is cut/pasting one block. An empty cell is `skip`; a row
may end early (trailing tracks stay empty). A cell spanning DOWN
(`row_span=2`) owns the covered tracks — write `skip` under it, the error
will walk you through. The keypad shape shows everything at once:

```gogo
Grid cols=[hug, hug, hug, hug] {
    row { Button k7; Button k8; Button k9; Button plus row_span=2 }
    row { Button k4; Button k5; Button k6; skip }
    row { Button k1; Button k2; Button k3; Button enter row_span=2 }
    row { Button k0 col_span=2; Button dot; skip }
}
```

For a page shell, place by NAME instead — the areas form (one string per
row, `.` for holes, a REQUIRED `: height` riding each row):

```gogo
$bar = #34495E

Grid cols=[hug, fill],
     areas=["header header : 60",
            "nav    body   : fill",
            "footer footer : 40"] {
    Panel header background=$bar { ... }    // binds to the area named "header"
    Column nav { ... }
    Label body text="The page"
    Rectangle footer color=$bar
}
```

One Grid uses one form, never both. WPF habits that route with an error:
whole-grid overlay spans (`RowSpan=99` scrims) are a `Layers` sibling here;
`Grid.Row="2"` coordinates don't exist; `auto` is spelled `hug`; weights
live on tracks (`cols=[fill(2), fill]`), not on cells.

<!-- question How do I make a tile mosaic (photo gallery, launcher grid)? -->
`Tiles` — equal columns, cells flow in order and wrap. Nothing is addressed:
add a tile, everything after it re-packs. Give each tile's Image
`aspect=natural` and the bitmap's ratio sizes the tile
(square photos make square tiles); headers sit in the same list with
`full_row=true`, and a featured tile takes `span=2`:

```gogo
Scroll {
    Tiles gallery cols=2 {
        Label t1 text="top picks", full_row=true, font_size=24
        Panel p1 { Image source="res://a.jpg", aspect=natural }
        Panel featured span=2 {
            Image source="res://wide.jpg", aspect=natural
        }
        Panel p2 { Image source="res://b.jpg", aspect=natural }
        Label t2 text="more", full_row=true, font_size=24
        Panel p3 { Image source="res://c.jpg", aspect=natural }
    }
}
```

A span that can't fit the row's remainder wraps whole to the next row (the
tail stays empty — first-fit, no reshuffling). `cols=` is live: set it from
code (`rt.set_prop(tiles, prop::COLS, 3)`) and the mosaic
re-packs — a switch between small and large tiles
is that one write. Air between tiles is `spacing=` on the Tiles
(`Tiles cols=3, spacing=6`): the gap between the columns and between the
rows. Padding inside a tile (a `Panel padding=6` around the content)
keeps the whole cell one hit rect. A caption Label
on a tile needs `clip_text=end` (plus `width=fill` to keep it stretched):
without it, a long name's minimum makes the tile OVERLAP its neighbors —
cells never shrink content, and nothing warns when one outgrows its cell.

**A names-only view of the same mosaic.** Give each tile a second look — its
name in a bordered `Panel` — hidden under pictures, and let one arrangement
hide the picture parts, show the names and pack the cells at their own
width. The list is written once; nothing is duplicated:

```gogo
arrangement names
style PictureOnly { when names visibility=gone }
widget NameChip $text="" {
    Panel box border_color=#FFFFFFFF, border_thickness=1.5, padding_left=10,
            padding_right=10, min_height=40, visibility=gone {
        when names visibility=visible
        Label text=$text, wrap=true, vertical_alignment=center   // a long name folds, never clips
    }
}
when names { gallery.cells = natural }      // chips pack at their own width

Tiles gallery cols=2, cells=lattice {
    Label t1 .PictureOnly text="top picks", full_row=true, font_size=24
    Panel p1 { Image .PictureOnly source="res://a.jpg", aspect=natural; NameChip text="Autumn" }
    Panel p2 { Image .PictureOnly source="res://b.jpg", aspect=natural; NameChip text="Beach" }
}
```

Code flips it with `rt.go(Arrangement::Names)` and back with
`rt.go(Arrangement::Base)`.

<!-- question How do I open an image-heavy page fast (lazy images)? -->
By default every `source=` decodes before the first frame that shows it —
fine for a few icons, a frozen first frame for a catalog of 70 photos (a
fifth of a second on an old phone). `loading=lazy` moves the decode to a
background thread: the page shows at once, never waiting for a picture, and
each image fills in the moment its pixels are ready, in declaration order —
the top of the page first:

```gogo
Scroll {
    Tiles catalog cols=2 {
        Panel p1 { Image a source="res://a.jpg", loading=lazy,
            aspect=natural }
        Panel p2 { Image b source="res://b.jpg", loading=lazy,
            aspect=natural }
    }
}
```

- The file's existence is still checked at build time — a typo'd path fails
  the build loudly, lazy or not. Only the decode moves off the main thread.
- A lazy image draws EMPTY until its pixels land, usually a few frames
  later. TurboDot uploads decoded pictures for 4 ms a frame, and only
  ones that frame draws: a page full of them fills in over several
  frames and holds none. Its size is read from the file header before
  the page first shows, so `aspect=natural` tiles have their final size
  from the start —
  nothing moves when the pixels arrive. Decoding is the host program's
  work (gogo-ui only carries the `loading=lazy` word to it), so code that
  needs the pixels themselves (a screenshot, a reveal gate) asks the host
  whether any decode is still out.
- Reserve it for the image-heavy pages. `eager` stays the default: a
  toolbar icon that pops in a frame late looks broken; a catalog thumbnail
  that streams in behind the page slide looks fast.
- The biggest win pairs it with a KEPT page: keep the page and its
  `Runtime` when it closes, and every reopen is instant with the scroll
  position still set — lazy loading makes the first open cheap, keeping
  the page makes it the only one.

<!-- question How do I show many small pictures from one file (an atlas)? -->
A sticker picker shows 54 animals. Written as 54 `Image` lines over 54
PNG files, the page decodes 54 files — 25 MB of pixels for thumbnails
the size of a fingertip — and every one stays in memory. Artists solve
this with a **sheet**: one picture with all 54 thumbnails laid out in
a grid. An `atlas` line tells gogo how to cut that picture, and each
Image shows one piece of it:

```gogo partial
// 480x720 picture, 80x80 squares: 6 across, 9 down, cells 0 to 53.
atlas animals source="res://assets/stickers/animals.jpg", cell=80x80

View v {
    Flow sheet {
        Image a 57x57, source=animals[0], loading=lazy
        Image b 57x57, source=animals[1], loading=lazy
        Image c 57x57, source=animals[2], loading=lazy
    }
}
```

That one line does three things for you:

- **One decode.** The sheet decodes once; every cell draws from it.
- **Numbered pieces.** `animals[12]` is row 2, first column. gogo counts
  the cells from the picture's real size, so a sheet redrawn with one
  more row needs no edit.
- **Build-time checks.** A cell past the end, or squares that do not
  tile the picture, fail the build:

```text
ui/stickers.gogo:5: error G2016: `animals` has 54 cells — `animals[0]` to `animals[53]`
```

When code picks the cell (a picker filled from a table), write the
tiles once and let the page's code set each one:
`rt.set_prop(tile, prop::SOURCE, atlas::ANIMALS[i])`.
Every atlas is a typed constant in the build's `atlas` module.

- Pieces of different sizes? Name them instead of numbering them:
  `atlas toolbar source="…" { slice play x=0, y=0, size=48x48 }`, shown
  as `source=toolbar.play`.
- A smoothed, scaled slice reads one pixel past its edge: leave space
  between slices (a contact sheet's own margins are enough).

<!-- question How do I stretch a picture without blurring its corners (9-slice)? -->
A speech-bubble picture is 64x32 with rounded corners. Stretch it to
fit a long caption and the corners stretch too — fat, blurry, lopsided.
A **9-slice** keeps the corners at their own size: `edge=` says how many
picture pixels on each side must not stretch.

```gogo partial
atlas bubble source="res://assets/ui/bubble.png", edge=10

View v {
    Image caption width=fill, height=80, source=bubble
}
```

gogo cuts the picture into nine parts along those bands:

- **Corners** draw at their own size, one epx per picture pixel.
- **Edges** stretch one way — the top and bottom edges get wider, the
  left and right edges get taller.
- **The middle** stretches both ways.

Sides can differ — the bubble's tail sits at the bottom:
`edge=10, edge_bottom=18` (the later word wins, like `padding`). If
the Image gets smaller than two corners, all bands shrink together
instead of overlapping. A 9-slice always fills its Image, so `fit=` on
it is an error (G2018). In an atlas of named slices, `edge=` goes on
each `slice` line that stretches.

<!-- question How do I use a TexturePacker or Aseprite export? -->
Point `from=` at the exported JSON ("JSON (Hash)" or "JSON (Array)" —
Free Texture Packer and ShoeBox write the same). The JSON names its own
picture; every frame becomes a named slice:

```gogo partial
atlas ui from="res://assets/ui/ui.json" {
    slice panel edge=16     // make the imported `panel` a 9-slice
}

View v {
    Image play 32x32, source=ui.buttons_play   // "buttons/play.png"
    Image back 200x120, source=ui.panel
}
```

- **Names**: the file name without its extension, lowercased, every
  other character turned into `_` — `buttons/Play-Hover.png` becomes
  `ui.buttons_play_hover`; a leading digit gets a `_` (`01.png` →
  `ui._01`).
- **Trimmed sprites** keep their original size for layout, so turning
  trimming on in the packer never moves your page. They cannot take
  `edge=` — turn trimming off for a sprite you 9-slice.
- **Rotated sprites** are refused: turn rotation off in the packer.
- **A stale export** — the picture's size no longer matching the JSON —
  fails the build with "export the atlas again".

<!-- question How do I paint a gradient (fade a color)? -->
`Gradient` with a `stops=` list — colors in order, evenly spaced unless you
pin them with `@position`:

```gogo
Gradient veil  120x40, fill=radial, stops=[accent, alpha(accent, 0)]      // fade to clear
Gradient sky   120x40, angle=90, stops=[#0F1B2B, #4A6FA5]         // aimed linear (90 = to right)
Gradient wheel 40x40, fill=conic, stops=[red, yellow, green, blue, red]
Gradient flash 120x40, fill=radial,
    stops=[#FFFFFF6B@0, #FFFFFF6B@0.94, alpha(#FFFFFF6B, 0)@1]    // hold, then fade
```

- Positions are all-or-none, never decrease (equal = a hard step), and
  under `repeat=mirror` stop at 0.5. Any entry may be an `alpha(…)`.
- Fade out with `C/0` (first example). Stops mix premultiplied, so the RGB
  under alpha 0 adds nothing to the blend: `alpha(accent, 0)` and `#00000000` both
  fade clean. Bare `transparent` is still refused in `stops=` (G2006):
  write `alpha(white, 0)` or `alpha(black, 0)`.
- A **solid color is a `Rectangle`**, not a one-stop gradient — the build
  says so (G2003) and offers the rewrite. The reverse trap: two stacked
  `Rectangle`s do NOT make a fade — there is no interpolation between
  siblings; a fade is one `Gradient` with two stops (the first example).
- Stops stay live: `flash.stop_1_color.a from=0, to=0.42` animates a stop
  like any property. Numbered from 1 in declaration order — `stop_1` is
  the first stop in `stops=[...]`, not an array index.

<!-- question How do I draw a circle or a ring? -->
`Circle` — size the box, get the disc; the radius derives from the short
side. A ring is a transparent fill with a stroked rim:

```gogo
Circle dot 24x24, color=accent                     // a filled disc
Circle ring width=50, height=50,                   // the classic icon ring
    border_color=accent, border_thickness=1.5
```

Like every gogo panel, a bare `Circle` draws nothing until `color=` or a
border says so. All three properties are anim/when-drivable
(`when hovered color=#FF0000FF`).

<!-- question How do I make an on/off switch (toggle)? -->
`Toggle` is gogo's switch:

```gogo
Toggle mute value=1, on:change=OnMuteChange
```

One number is the truth: `value` runs 0..1, the thumb follows it, and
`selected` flips as it crosses the middle — live while a finger drags
(state is presentation). Taps
glide to the other end; drags settle on the side they land — `change(bool)`
fires on settle, and only when the settled side differs from where the
gesture began (wiggling across the middle is zero changes). The handler
`on:change=OnMuteChange` names carries the new side:
`Handler::OnMuteChange(bool)`.

The knob takes 0.12 s to the other end. A `transition` line in the
Toggle's block sets another time, and `duration=0` makes it jump:

```gogo
Toggle slowSwitch text="Slow" {
    transition duration=0.3, easing=cubic_out
}
```

A Toggle answers to the states like any control, so a style can respond to
`selected`, `held`, `focused` and `disabled`:

```gogo
style DimWhenOff for=Toggle {
    when selected opacity=1
    when disabled opacity=0.3
}
Toggle wifi .DimWhenOff opacity=0.7
```

Its drawn parts (the pill and the knob) take no restyle today: a
`slot.` path on a Toggle is build error G3002. A switch with its own look
is a widget with `behavior toggle` over a `slot track` holding a
`slot thumb` ("How do I build a slider or a knob of my own?").

For an independent checkbox look use `Check`; for one-of-N use `choice`
with `Radio`s (below).

<!-- question How do I make radio buttons (one-of-N)? -->
Wrap `Radio`s in a `choice`. The choice is structure (erased at build — the
radios parent flat where the choice sits), and every Radio inside joins one
exclusive group, whatever layout nests between:

```gogo
choice size value=medium {
    Radio small text="Small"
    Radio medium text="Medium"
    Radio large text="Large"
}
```

The same set in two columns:

```gogo
choice size value=medium {
    Row {
        Column { Radio small text="Small";  Radio medium text="Medium" }
        Column { Radio large text="Large" }
    }
}
```

- `value=` pre-presses one Radio by name; omit it for none-selected.
- A named choice reports its pick to a handler: the choice's own name
  (`choice size ...` names `size`), or the one you write:
  `on:change=Handler`. The handler carries the pick as the choice's
  enum, one variant per Radio in the file's order: `Handler::Size(Size::Large)`
  on a page; in a widget the enum is the widget's name and the choice's
  (`choice mode` in `PaintModeRow` gives `PaintModeRowMode`). The event
  lives on the GROUP — items refuse `on:change` (a Radio's rows expose
  `when selected`).
- In code, write a pick with the enum: `rt.pick(NAMES.size, Size::Large)`
  (it reports nothing). Say what each Radio means with a `match` on the
  enum: a Radio added to the file then stops the build until the code
  says what it means.
- Radios need names — each is a variant of the choice's enum. An
  independent toggle (no group) is `Check`:

```gogo
Check newStroke text="new stroke", on:change=OnNewStrokeChange
```

<!-- question How do I make a radio that doesn't look like a checkbox? -->
Give the `Radio` a body. A bodied Radio draws NONE of the default radio
visuals — the body is the whole look (the same blank overlay canvas as
Button content), while exclusivity, `value=` seating and the change
report still come from the `choice`. `selected` is how the body shows the
selection:

```gogo
choice paintMode value=color {
    Radio color 52x50 {
        Circle colorRing 35x35, halign=center, valign=top,
            border_color=#FFFFFFFF, border_thickness=1.5
        Image 32x32, halign=center, valign=top,
            source="res://assets/icons/color.png"
        Label text="color", font_size=11, valign=top, margin_top=36,
            width=fill, horizontal_alignment=center
        when selected colorRing.color=accent
    }
    Radio rainbow 52x50 { ... }
}
```

- The body replaces ALL default visuals, the Button plate included (D144):
  the plates come blank — no style needed for a plateless radio, and the
  focus ring stays so keyboard focus indicates. `background=`/`when`
  responses recolor the blank slate when you DO want a plate.
- `text=` on a bodied Radio errors — letters live in the body's own
  Labels.
- Re-tapping the current pick keeps it selected and does NOT re-report:
  changed means CHANGED.
- An independent toggle takes the same body spelling: `Check name { ... }`
  is the bodied Radio's twin — same blank canvas and `selected` responses,
  no group, and a `Change` event carrying a bool.

<!-- question How do I share one radio look across many radios? -->
Factor the body into a **host widget** (D276): `for=Radio` announces that
the widget fills a Radio's body, and a `when selected` at WIDGET scope —
beside the body root, not inside it — responds on the hosting Radio:

```gogo
widget OptionLook for=Radio, $label="" {
    Row width=fill {
        Circle dot 10x10, color=accent, opacity=0
        Label text=$label
    }
    when selected dot.opacity=1     // the HOSTING Radio's selected
}
choice saveLocation {
    Radio btnDefault { OptionLook label="Default album" }
    Radio btnCustom  { OptionLook label="Custom location" }
}
```

- Keep the `when` at widget scope. Written on a body node's own line
  (`Circle dot ... { when selected opacity=1 }`) it answers that node's own
  never-raised `selected`, and the build does not refuse it (the dead-when
  trap: the app builds, the dots just never fill).
- A `for=` widget only instantiates as the direct body of its host type
  (`Radio` here; `Check` and `Button` work the same way).
- The host can add its own `when selected`, inline or in a style: both show.
  `Radio btnDefault .Plate { ... }`, where `Plate` has
  `when selected background=accent`, colors its plate and fills the dot.
  Where both write one property, the host's stands (nearer scope wins).

<!-- question How do I hide something without collapsing the layout? -->
`visibility=gone` releases the space — siblings reflow over it. The
keeps-space form is `visibility=space_only` (WPF `Hidden`): invisible,
hit-inert, unfocusable, but the node still holds its layout slot, so
toggling it never moves a neighbor:

```gogo
Layers strip width=hug, height=hug {
    Label note text="saved", halign=left, valign=top
    // away right now — the strip still hugs this seat, so the note
    // doesn't jump when the banner returns
    Rectangle banner color=#E51400FF, width=240, height=40,
        visibility=space_only
}
```

It holds its slot under any parent, a `Column` or `Row` included:

```gogo
Column spacing=8 {
    Button ghostButton text="soon", visibility=space_only
    Button saveButton  text="save"
}
```

<!-- question How do I split my UI into files? -->
One view per file; shared themes/styles/widgets in their own files, imported with
`uses` (paths relative to the current file):

```gogo partial
uses "styles/theme.gogo"
uses "widgets/cards.gogo"
```

<!-- question How do I translate my UI (and switch language at runtime)? -->
Suffix any displayed string with a translation key — the literal stays the
English text, the key names the term:

```gogo
Label tip text="new stroke"/newStroke
Button ok   text="keep changes"/keepChanges
```

The host program builds one table per language and hands it to the page —
every keyed string on the page shows the new language at the next frame:

```rust
    // One language: (key, translated text). A key the list leaves out
    // shows its English.
    let title_key: KeyId = keys.get("appTitle").expect("the page names /appTitle");
    let german: Locale = Locale::build(MENU_KEYS, &[(title_key, "Malen")]);
    host.rt.set_locale(Some(Arc::new(german)));
```

```rust
    host.rt.set_locale(None); // the literals as the file wrote them
```

`MENU_KEYS` is the list of every key with its English, in id order. A
build generates it as `KEYS`, with an `enum Key` beside it (`Key::from_name`
turns a translation file's key into its id).

- No table / missing key → the literal shows, so an untranslated app is just
  the English one. Your `.gogo` files ARE the English strings file.
- Reuse a key by repeating it with the SAME literal; a different literal
  under a known key is a build error (G8001) — that's the net that catches
  "edited one copy of the string, forgot the other".
- Dynamic strings from code use the same rule:
  `rt.translate("PaintingSaved", "Your painting has been saved")` (the key,
  then the English to show when the language has no entry).
- Make sure nothing ships untranslated: turn on
  `CompileOptions::require_keys` and every displayed string with no key
  fails the build (G8002). Mark a string that must stay English with `/_`
  (`text="Leon Shaw"/_`), and a whole dev or release-notes file with an
  `allow untranslated` line at its top.

<!-- question How do I debug a tap that misses? -->
The model first: **interactive controls answer input by default, everything
else is transparent, and `interactive=true/false` overrides per control**
(REFERENCE "Input"). Then check, in order:

1. **Is the surface declared?** A drag row, a blocking plate, a catcher —
   anything passive that should respond needs `interactive=true`.
2. **Ask who is under the finger.** `gogo_ui::hit` answers with the node a
   touch at that point lands on, or none:

   ```rust
       // Which node would a touch at this point land on? `false`: only
       // nodes that take input count.
       let r: RectEpx = host.kept.rects()[start.index()];
       assert_eq!(gogo_ui::hit(&host.page, host.kept.frame(), PointEpx { x: r.x + Epx(5.0), y: r.y + Epx(5.0) }, false), Some(start));
   ```
3. **Is something eating it?** An `interactive=true` catcher (or another
   button) drawn ABOVE the target claims the tap first — later (higher)
   layers hit-test first.
4. **Is the hit rect as big as the visuals?** Content can DRAW outside its
   control's rect while taps land by rect. gogo buttons derive their minimum
   from their content (REFERENCE "Button content sizing"), but a plain
   container can still be smaller than what it shows: check the control's
   rect (`frame.rects()[node.index()]`), not the pixels.

<!-- question How do I see my edits without rebuilding? (hot reload) -->
Turn on the cargo feature `hot-reload` for your development builds and
make one `Reloader`. From then on a saved `.gogo` file shows in the
running program within a quarter of a second, and the page keeps its
state: where it was scrolled to, its arrangement, what your code wrote,
its list rows.

```rust partial
// Cargo.toml, development builds only:
//     gogo-ui = { version = "0.5", features = ["hot-reload"] }
use gogo_ui::reload::{Reloader, Sources};

// Once, at start. `ui::BUILD` is generated by `build_pages`.
let mut reload = Reloader::new(&ui::BUILD, Sources::dir("ui"));

// When a page opens: the page as its file says now.
let mut page = reload.open(&ui::menu::PAGE);

// Before the page's frame.
match reload.refresh(&mut page, &mut runtime) {
    Ok(true) => { /* a new page is in: lay it out again */ }
    Ok(false) => {}
    Err(why) => eprintln!("{why}"), // the page on screen stays
}
```

(Nothing compiles this example: it needs the `ui` module a build script
generates.)

- **The build you ship leaves the feature off.** The same code then does
  nothing: `open` hands the page as built, `refresh` returns at once,
  and the program does not carry the compiler.
- **A save that cannot be shown changes nothing.** `refresh` returns
  why, with the file and the line. Fix the file and save again.
- **Nodes added, removed and moved show too**, and your code finds each
  by its name as before. A button whose handler your code has no match
  for yet does nothing until you rebuild.
- **Some changes need a rebuild:** a node of a list's row added or
  taken away, a list or a control your code uses taken away, a Tab or a
  Radio added to the ones your code knows, a new picture, a new
  translation key, a changed `atlas` line, another English text under a
  key the program was built with, and another `by` on a repeat: your code
  and the program's tables were made by the build. The rest of the file
  reloads: nodes, sizes, colors, text, layout words, `when` blocks,
  styles, themes, anims.
- **On a phone** the files are not there: copy the `ui` folder to the
  device and point `Sources::dir` at the copy. Empty the copy when you
  install a new build, or its old files show in place of the new pages.
- **A program with no build step**, which compiles its page when it
  starts, makes `Reloader::files(Sources::dir("ui"))` and hands the page
  over with `reload.follow(&mut page, "menu.gogo")`. `examples/window`
  does this. A program that compiles with behaviors of its own makes
  `Reloader::files_with(sources, options)` with the same options, so a
  reload knows them too. A page with an `atlas` line is
  still refused at its first edit: the picture reader is not kept.

REFERENCE "Host API" lists what a reload keeps and what it refuses.

<!-- question How do I see what my page repaints? -->
A window paints only the parts that changed since its last frame. A small
change that repaints the whole window costs battery, and makes a graphics card
work for nothing. Start your program with a flag that shows it:

```sh
cargo run -- --debug-flash-repaints
```

Each part that a frame paints anew flashes pink for half a
second. A ring that turns should flash where the ring is. When the whole window
flashes, look for:

- a page that leaves a pixel free, in a program whose
  `StartOptions::background` is see-through: give the page's root a
  `background=` with no transparency;
- a large box that changes: a picture behind everything that moves, an
  `opacity` on the root;
- a `Surface` whose code answers `true` in `has_<name>_changed`, or hands over
  `Pixels::Changed`, in frames where nothing changed.

A change of more than half of the window paints all of it: that is cheaper than
many parts.

A pixel that is wrong, and right with `--debug-repaint-everything`, was left out
by a frame that should have painted it. That is a mistake in gogo or in a
`has_<name>_changed`, not in your page.

Both can be switched while the program runs, for a debug key of your own:
`host.nav.set_debug_painting(DebugPainting { flash_repaints: true, ..Default::default() })`.

<!-- question How do I find out what's wrong? -->
Build. An error reports the file, the line, a code and the message, which
usually names the fix:

```text
ui/toolbar.gogo:9: error G7011: unknown node type `Buttn` — did you mean 'Button'? (or: List, empty, seat, slot)
```

Node types, properties, style names, states, easings, and `$values` are all
known sets — most typos come back with a suggestion. The code (`G7011`) is
a search key: `docs/gogo-errors.md` has one entry per code, saying what the
message means and how to fix it. With hot reload, a file with an error is
refused and the last good version of the page stays on screen.

<!-- question Where does my wrapping text get its width? -->
WPF's measure pass hands *available size* down to every element — even a
size-to-content one. A left-aligned `CheckBox` in a 640-wide panel is
measured with 640 available, its `TextBlock TextWrapping="Wrap"` wraps
there, and the checkbox still hugs the wrapped result. gogo hands the room
down the same way through a hugging `Panel`, `Column`, `Button` or `Check`,
but not through a `Row`, and not to a Label that hugs: there wrap-text
only wraps where a .gogo width **binds** it (D254). Porting XAML text means
deciding, per shape, where that bound comes from:

| XAML shape | gogo spelling |
|---|---|
| `<TextBlock TextWrapping="Wrap"/>` stretching in a panel | `Label wrap=true, width=fill` |
| Left-aligned content control holding wrap text (`<CheckBox HorizontalAlignment="Left">`) | bind the chain: `width=fill` on the control, the row AND the label — a `Row` in a hug chain hands no width down, and a `fill` label inside one gets the leftover of a content-sized row: the width of its longest word (linted, G1004) |
| `MaxWidth` hug — size to text, wrap at the screen (a toast) | `width=hug, max_width=fill` on the box (a number caps at a fixed width) |
| Wrap text inside a floored button (`MinWidth` guarantees the line) | `min_width` on the BUTTON + `width=fill` down to the label — the floor is the width the wrap binds at, and G1004 credits it |
| `TextTrimming` / no wrapping | plain `Label` — no `wrap=`, no width decision needed |

The trade the left-aligned row makes: with the chain bound `fill`, the
control's hit area spans the row instead of hugging the text. If the hug
tap target matters, keep the control hugging and cap the label instead
(`max_width=` a number) — a *fixed* cap needs no parent frame, so it works
under a hug chain where `max_width=fill` has nothing to read.

A box that must sit on its parent without making the parent bigger (a
badge, a touch plate larger than its button) is `overlay=true`.
