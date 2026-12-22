Gone: gogo has one word, `widget`. A widget that is dragged or pressed says so with `behavior`, `state_builtin`, `state` and `keys`.

```gogo
widget Fader $value=0, $min=0, $max=100, $step=0 {
    behavior slider by $value in $min..$max, step=$step
    state_builtin hovered, focused, disabled, held   // held: during the drag
    signal value_changed(f64), drag_started, drag_ended
    transition duration=0.12, easing=cubic_out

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

A widget's own Rust can hear the mouse and the finger instead: write a `code` line, `on:pointer=` on a box in it, and `keys`.
