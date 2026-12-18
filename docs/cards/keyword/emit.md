Inside a widget, `on:<event>=emit(<signal>)` raises one of the widget's
signals (its `signal` line declares them). The line that places the
widget wires the signal: to the page's handler (`on:saved=Save`), or on
to a signal of the widget around it (`on:saved=emit(saved)`).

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
        EditBar tools on:saved=emit(saved)   // passed on as the Editor's own
        Label text="Draft"
    }
}

Editor editor on:saved=Save
```

`emit` takes the signal's name alone. A signal with a value takes it
from the event (the `signal` card says which). In a widget with a `code`
line, a node's `emit` goes straight out to the placement, past the code;
the code's handlers are the lines that name one (`on:activate=StepUp`).

On a page there is no widget around a node: write the handler's name,
`on:activate=Save`. `emit` there is refused (G5014).
