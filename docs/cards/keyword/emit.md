In a widget: raises one of its signals. `on:activate=emit(saved)` tells it to whatever the widget is in, which hears it with `on:saved=`. That is the page, or another widget that passes it on.

```gogo
widget EditBar {
    signal saved
    Row spacing=8 {
        Button save text="Save", min_width=88, min_height=36,
            on:activate=emit(saved)
    }
}
widget Editor {
    signal saved
    Column {
        EditBar tools on:saved=emit(saved)   // the Editor passes it on
        Label text="Draft"
    }
}

Editor editor on:saved=Save
```

- The widget names the signal on its `signal` line. A signal with a value takes it from the event.
- In a widget with a `code` line, `emit` goes past the code. A line that names a handler (`on:activate=StepUp`) goes to it.
- On a page there is no widget around the box: write the handler's name, `on:activate=Save`.
