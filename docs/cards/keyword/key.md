In an `anim`: the value at one moment. `t=` is the moment, in seconds from the start of the step, `v=` the value then, and `easing=` how it gets there. The last key ends the step.

```gogo
anim bounce {
    dot.translate.y {
        key t=0,   v=0
        key t=0.15, v=-14, easing=cubic_out
        key t=0.3,  v=0,   easing=bounce_out
    }
}
Circle dot width=24, height=24, color=accent, on:show=play(bounce)
```

`jump=true` gets there at once. Two keys with the same `t=` do so too.
