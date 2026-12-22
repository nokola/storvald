In an `anim`: a step that waits. `then delay=0.5` waits half a second more.

```gogo
anim reveal {
    veil.opacity to=0.4, duration=0.15
    then delay=0.5
    then card.translate.y from=-30, to=0, duration=0.25, easing=back_out
}
Layers stage width=200, height=120, on:show=play(reveal) {
    Rectangle veil color=charcoal, width=fill, height=fill
    Panel card background=panel, padding=10, halign=center, valign=center {
        Label cardText text="hello", font_size=15
    }
}
```

To start a step a little later or sooner, write `offset=` on that step.
