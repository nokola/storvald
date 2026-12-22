When the person asks to close a tab: Ctrl+W, or the mouse's middle button on it. Nothing closes by itself: the code takes the tab out of its list, or asks first whether to save.

```gogo
Tabs tabs width=fill, height=hug, on:close=TabClosed {
    template Tab $title="" {
        Label words text=$title, padding=8
    }
    layout Row {
        Tab notes title="Notes"
        Tab links title="Links"
    }
}
```

The handler carries the tab: `Handler::TabClosed(Tab::Notes)`. A cross on the tab names the same handler: `Button text="x", on:activate=TabClosed`.
