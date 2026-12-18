A reusable part: `$params` with defaults, one body root, `slot`s where an
instance's children go, and a `signal` line for what it tells the page
that places it. A node inside raises a signal with `emit`; the line that
places the widget wires it to a handler with `on:<signal>=`.

```gogo
widget LabeledSlider $label="", $min=0, $max=100 {
    signal changed(f64)
    Column spacing=4 {
        Label text=$label, font_size=14
        Slider min=$min, max=$max, on:change=emit(changed)
    }
}

LabeledSlider sizeSlider label="Size", min=1, max=300,
    on:changed=SizeChanged
```

Lines beside the root say what else a widget does: `behavior` (a finger
moves its value), `state_builtin` and `state` (its states), `keys` (the
keys it takes), `code` (a Rust struct of its own). A `$value` on the
`widget` line is a live value: a behavior, the widget's code or the
page's code moves it, and every property that reads it follows. Scoped
`anim` and `style` directives sit beside the root too.

A signal no placement wires goes nowhere. A Button, Check, Toggle,
Slider or Input in a widget with no `on:` line sends nothing, and the
build warns (G5009).
