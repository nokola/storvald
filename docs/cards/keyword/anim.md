A movement that plays and is over. Each step says what moves, `from=` where, `to=` where, and for how long. `and` starts a step together with the one before it, `then` after it.

```gogo
// the side pane comes in and the content appears, then the title grows a little
anim appear {
    sidebar.translate.x from=-60, to=0, duration=0.5, easing=cubic_out
    and  content.opacity from=0,   to=1, duration=0.5
    then contentText.scale to=1.03, duration=0.08, autoreverse=true
}
Row strip spacing=8, on:show=play(appear) {
    Rectangle sidebar color=charcoal, width=60, height=80
    Panel content background=panel, padding=10, width=fill {
        Label contentText text="content", font_size=14
    }
}
```

**To play it**: `on:show=play(appear)` as the page shows, `on:activate=play(nudge)` at a press, `anim=` in a `transition` as a state changes, or `Runtime::play` from code.

`each .MenuButton` moves every box with that style, one after the other:

```gogo
// each button slides in, a little too far and back, then grows a little
style MenuButton min_width=160, min_height=48
anim enter duration_each=0.4 {
    each .MenuButton stagger_by=0.1 {
        translate.x from=140, to=0, easing=back_out   // too far, and back
        and opacity from=0,   to=1
        then scale.x to=1.05, duration=0.08, autoreverse=true
    }
}
Column menu spacing=12, on:show=play(enter) {
    Button newGameButton .MenuButton text="New Game"
    Button settingsButton .MenuButton text="Settings"
    Button quitButton     .MenuButton text="Quit"
}
```

`autoreverse=true` goes there and back:

```gogo
// a button that asks to be seen
anim nudge {
    saveButton.scale to=1.1, duration=0.12, autoreverse=true
}
Button saveButton text="Save", on:activate=play(nudge)
```

- **What can move**: the place (`translate`), the size (`scale`), the turn (`rotate`), `opacity`, and the numbers and colors of a box.
- **On the `anim` line**, for all steps: `duration_each=`, `easing=`, `autoreverse=true`. What a step says itself counts more. `repeat=forever` and `speed=` are for the whole.
- **More steps**: `group { }` holds some that belong together, `play other` plays another anim, `delay=` waits.
- **In a widget** each one placed has its own: `play(x)` in it plays that one, `Runtime::play_in` does it from code. So has each row of a `repeat`.
