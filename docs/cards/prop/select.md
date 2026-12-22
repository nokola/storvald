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
