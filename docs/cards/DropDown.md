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
