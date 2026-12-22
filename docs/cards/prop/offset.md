In an `anim`: starts a step later (`offset=0.1`) or sooner (`offset=-0.05`) than its `and`, `then` or `after=` says, in seconds.

```gogo
anim landing {
    card.translate.y from=30, to=0, duration=0.3, easing=back_out
    then card.scale to=1.03, duration=0.08, autoreverse=true, offset=-0.05
}
Panel card background=panel, padding=10, on:show=play(landing) {
    Label cardText text="lands, pops early", font_size=14
}
```

A step never starts before its anim does. To wait between two steps, write `then delay=0.5`.
