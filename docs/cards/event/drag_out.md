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
