<!-- also: line Pane -->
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
