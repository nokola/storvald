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
