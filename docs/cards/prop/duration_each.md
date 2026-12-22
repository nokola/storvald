How many seconds each step of an `anim` or a `group` takes. A step's own `duration=` counts more.

```gogo
anim appear duration_each=0.3, easing=cubic_out {
    card.opacity from=0, to=1
    and card.translate.y from=12, to=0
    then card.scale to=1.02, duration=0.08, autoreverse=true
}
Panel card background=panel, padding=10, on:show=play(appear) {
    Label cardText text="three steps, one default", font_size=14
}
```

It is not the time of the whole: with 0.2, three steps one after the other take 0.6 seconds.
