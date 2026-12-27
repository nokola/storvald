While the keyboard is on the box, after Tab or an arrow. A press puts it there too but shows nothing, so no ring stays behind after a click. A text field always shows it.

```gogo
// a menu: the row the keyboard is on is larger, in place of the ring
style MenuEntry min_height=44 {
    transition duration=0.1, easing=cubic_out
    when focused background=alpha(accent, 0.3), scale=1.05
}
Column spacing=8 {
    Button startButton .MenuEntry text="Start"
    Button optionsButton .MenuEntry text="Options"
    Button quitButton .MenuEntry text="Quit"
}
```

A Button has a ring by itself. A `when focused` of yours takes its place. To light up the row around a control, take `focus_within`.

From code, `Input::focused()` says which box has the keyboard.
