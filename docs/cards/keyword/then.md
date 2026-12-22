In an `anim`: starts this step when the one before it is over, and all that runs together with that one. `and` starts it at the same time instead.

```gogo
anim toast {
    plate.translate.y from=40, to=0, duration=0.25, easing=back_out
    then delay=2
    then plate.opacity to=0, duration=0.2
}
Panel plate background=panel, padding=10, on:show=play(toast) {
    Label plateText text="saved", font_size=14
}
```

- `offset=0.1` starts it that much later, `offset=-0.1` that much sooner.
- `then delay=2` waits.
- A group with `after=` is not in this order: a `then` that follows it waits for the step before the group.
