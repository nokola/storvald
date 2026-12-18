Declares what a widget tells the line that places it:
`signal <name>[(<type>)], …`. A node in the widget raises one with
`emit`, and the placement wires it to a handler of the page with
`on:<signal>=`.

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

A signal carries at most one value, its type in parentheses:
`signal value_changed(f64)`. In a widget with no code the value comes
from the event that raises it, so the signal carries what the event
does: a Slider's `change` and `edit` (and those of a `behavior` root) a
number (`f64`, `f32`), a Check's or a Toggle's `change` on or off
(`bool`). A Button's tap carries nothing. Any other type (`i32`, a
struct of the app written by its full path, `crate::model::Pick`) comes
from the widget's code (`cx.emit`), G5007.

The page hears each wired signal as a variant of its `Handler`, with the
value: `Handler::VolumeChanged(0.5)`. A signal no placement wires goes
nowhere; one wired to `go(…)`, `toggle(…)` or `play(…)` runs the action
with no handler. A widget inside a widget passes its signal on with `emit`:
`CustomStepperWithInt32 stepper on:changed=emit(stepped)`, and the value keeps
its type.

A signal's name says what happened, in the widget's words
(`value_changed`, `undo_pressed`). An event word (`change`, `press`) is
refused (G0077): `on:change=` on a placement could not say which it
means.
