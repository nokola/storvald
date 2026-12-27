Where something starts.

**In an `anim`**: the value at the start of the step. The first step that moves something shows it from the start of the anim, so nothing blinks while it waits. Without `from=` a step starts at the value of that moment.

```gogo
anim slideIn { card.translate.x from=-40, to=0, duration=0.25 }
Panel card background=panel, padding=10, on:show=play(slideIn) {
    Label cardText text="slides in", font_size=15
}
```

**On a `Gradient`**: the point where its colors start, from `0x0`, the top left corner, to `1x1`, the bottom right. `to=` is where they end.

```gogo
Gradient beam fill=linear, from=0x0.5, to=1x0.5,
    stops=[accent@0, alpha(accent, 0)@1], width=120, height=40
```

**On an `Arc`**: the degrees where it starts, clockwise from the top. `sweep=` says how far it goes. In `automatic=arc(…)` it is the same.
