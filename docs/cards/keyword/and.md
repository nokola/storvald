In an `anim`: starts this step together with the one before it. `then` starts it after that one instead. The first step has neither, and each later one needs one of the two.

```gogo
anim appear {
    card.translate.y from=40, to=0, duration=0.2
    and  card.opacity from=0, to=1, duration=0.3
    then card.scale.x to=1.05, duration=0.08, autoreverse=true
}
Panel card background=panel, padding=10, on:show=play(appear) {
    Label cardText text="slide and fade, then pop", font_size=14
}
```

A `then` after some `and`s waits for all of them.
