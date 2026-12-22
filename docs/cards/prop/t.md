On a `key` of an `anim`: the moment of its value, in seconds from the start of the step, not from the key before.

```gogo
anim nod {
    dot.translate.y {
        key t=0,   v=0
        key t=0.1, v=6, easing=cubic_out
        key t=0.2, v=0, easing=cubic_in
    }
}
Circle dot width=24, height=24, color=accent, on:show=play(nod)
```

The last key ends the step, so the step has no `duration=`. Two keys with the same `t=` jump.
