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
