On a `key` of an `anim`: the value at that moment. `easing=` says how it gets there.

```gogo
anim blink {
    dot.opacity {
        key t=0,   v=1
        key t=0.2, v=0.3, easing=cubic_out
        key t=0.4, v=1,   easing=cubic_in
    }
}
Circle dot width=24, height=24, color=accent, on:show=play(blink)
```

It is a number. For colors take steps, one after the other: `then box.background to=red, duration=0.2`.
