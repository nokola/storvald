Where something ends.

**In an `anim`**: the value at the end of the step. Without `from=` the step starts at the value of that moment, so an anim that breaks into another one does not jump.

```gogo
anim fadeOut { veil.opacity to=0, duration=0.4 }
Rectangle veil color=charcoal, size=120x40, on:show=play(fadeOut)
```

**On a `Gradient`**: the point where its colors end, from `0x0`, the top left corner, to `1x1`, the bottom right. `from=` is where they start.
