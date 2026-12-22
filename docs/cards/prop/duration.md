How many seconds a step of an `anim` takes. In a `transition`, how long the change takes.

```gogo
anim disappear duration_each=0.25, easing=cubic_in {
    card.translate.x to=-60
    and card.opacity to=0, duration=0.4
}
Panel card background=panel, padding=10, on:hide=play(disappear) {
    Label cardText text="fades out", font_size=15
}
```

On the `anim` line or a `group` write `duration_each=`, for each step in it. A step with `key` lines has none: its last key's `t=` ends it.
