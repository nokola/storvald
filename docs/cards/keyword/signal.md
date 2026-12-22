What a widget tells the page that uses it. A box in the widget raises it with `emit(saved)`, and the page hears it with `on:saved=`.

```gogo
widget EditBar {
    signal saved, undone
    Row spacing=8 {
        Button save text="Save", on:activate=emit(saved)
        Button undo text="Undo", on:activate=emit(undone)
    }
}

EditBar tools on:saved=Save, on:undone=Undo
```

- **It can carry one value**, with its type: `signal value_changed(f64)`. The value comes from what raises it: a number from a Slider, `bool` from a Check or a Toggle, none from a Button. A value of another type comes from the widget's code (`cx.emit`).
- **In code** it is `Handler::VolumeChanged(0.5)`. `on:saved=go(…)`, `toggle(…)` and `play(…)` need no code.
- **A widget in a widget** passes it on: `on:changed=emit(stepped)`.
- **Its name** says what happened, in the widget's words: `value_changed`, `undo_pressed`. gogo's own events, such as `change`, are taken.
