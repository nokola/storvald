When the person drags a tab out of its strip: 24 epx or more away from it, with the pointer still down. Where the host moves a window with the pointer (TurboDot on Windows), the tab leaves at the strip's edge, 4 epx out of it with a mouse, so its window is under the pointer at once. With this line, the tabs of a `repeat` can leave the strip. Nothing has moved yet: the code takes the tab out of its own list, and gives what the tab showed another place, such as a window of its own.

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

The handler carries the tab and where the pointer is, in the page's epx: `Handler::TabDraggedOut(tab, at)`. It comes once, and the drag is over with it.
