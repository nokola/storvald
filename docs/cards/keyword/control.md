RETIRED — `control` is gone (G5006). gogo has one word, `widget`, and a
widget takes input by its own lines: `behavior`, `state_builtin`,
`state`, `keys`.

```gogo
widget Fader $value=0, $min=0, $max=100, $step=0 {
    behavior slider by $value in $min..$max, step=$step
    state_builtin hovered, focused, disabled, held   // held: the drag IS a press
    signal value_changed(f64), drag_started, drag_ended
    transition duration=0.12, easing=cubic_out       // default feel

    Layers on:change=emit(value_changed), on:press=emit(drag_started),
        on:release=emit(drag_ended) {
        slot track width=fill, height=24 {
            slot progress automatic=length by $value in $min..$max { Rectangle color=$accent }
            slot thumb automatic=position by $value in $min..$max { Circle 12x12 }
        }
        slot label { Label text=$value }
    }
}

Fader gain value=25, on:value_changed=GainChanged
```

The behavior takes the finger on the whole body and moves `$value`. Its
events are the body root's: `press` when a drag begins, `edit` for each
changed value, `change` once on the release when the value differs, and
`release` last, once per press, a cancelled drag included. A widget can
take its input in code instead: a `code` line, `on:pointer=<Handler>` on
a node in its body, and `keys`.
