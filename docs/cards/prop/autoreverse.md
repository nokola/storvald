In an `anim`: `autoreverse=true` plays a step there and back again. On a `group` or on the `anim` line it is for every step in it.

```gogo
anim pulse repeat=forever {
    dot.scale to=1.25, duration=0.5, autoreverse=true
}
Circle dot width=24, height=24, color=accent, on:show=play(pulse)
```

What waits for the step waits for the way back too. With `repeat=forever` on the `anim` line it goes on and on.
