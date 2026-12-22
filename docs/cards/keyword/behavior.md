In a widget: what a drag, the keys and the mouse's wheel do to its value. gogo has two, `slider` and `toggle`.

```gogo partial
widget Switch $value=0, $min=0, $max=1 {
    behavior toggle by $value in $min..$max
    ...
}
widget Vol $value=5, $min=0, $max=10, $step=0 {
    behavior slider by $value in $min..$max, step=$step, key_unit=5%
    ...
}
```

- **`slider`**: a press or a drag on its `slot track` moves the value. The arrows, Home, End and the wheel step it.
- **`toggle`**: a tap, Enter or Space takes it to its other end, a drag to the end that is nearer. In it stand a `slot track` and a `slot thumb`.
- **`by $value in $min..$max`** says which value it moves, and from where to where. With `step=` it takes only those steps. Without it, `key_unit=` is how far a key goes: a number, or `5%` of the way.
- **The box of the widget hears it**: `on:edit=` during the drag, `on:change=` when it is let go at another value, `on:press=` and `on:release=` at the start and the end. `on:change=emit(value_changed)` tells the page.
- **States**: `held` holds during the drag. With `selected` in `state_builtin`, that holds while the value is past the middle.
- **One of your own**: a Rust type that is a `gogo_ui::Behavior`, named to the build (`CompileOptions::behaviors`) and given to the page's `Input` (`input.register`).
