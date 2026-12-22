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
