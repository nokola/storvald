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
