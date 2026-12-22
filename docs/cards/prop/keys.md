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
