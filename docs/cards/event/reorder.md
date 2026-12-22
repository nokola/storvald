When the person drags a tab to another place. With this line, the tabs of a `repeat` can be dragged. Nothing has moved yet: the code puts the tab at its new place in its own list.

```gogo
Tabs tabs width=fill, height=hug, on:reorder=TabMoved {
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

The handler carries the tab and its new place, from 0: `Handler::TabMoved(tab, place)`.
