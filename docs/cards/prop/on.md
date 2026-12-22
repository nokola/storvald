What happens at an event: `on:activate=SaveBrush` has your code hear a press, by the name `Handler::SaveBrush`.

```gogo
anim appear {
    panel.opacity from=0, to=1, duration=0.3, easing=cubic_out
}
Panel panel background=panel, padding=10, on:show=play(appear) {
    Button okButton text="OK", on:activate=OnConfirm
    Slider brushSize min=1, max=300, value=80, width=fill
    // no `on:` needed: Handler::BrushSize
}
```

**Without code**, in place of a name:

- `play(appear)` plays an anim. It is all that `on:show=`, `on:hide=` and `on:uncover=` take.
- `go(expanded)` changes the page to an arrangement, `toggle(expanded)` there and back.
- `emit(saved)`, in a widget, raises one of its signals.

**A name is enough** for what is on a page: `Button okButton` gives `Handler::OkButton`, `Toggle mute` gives `Handler::Mute(bool)`. Write `on:` for another name, or for one of the four above.

**In a widget** nothing is heard without an `on:` line. Where the widget is used, `on:value_changed=VolumeChanged` hears its signal.

Each event has its own page: `activate`, `change`, `edit`, `press`, `show`, `pointer` and the others.
