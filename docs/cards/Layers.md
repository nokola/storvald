Puts boxes over each other: the last one written is on top. `halign=`, `valign=` and margins say where each one is.

```gogo
Layers padding_left=10, padding_right=10 {
    Image photo source="res://icon.svg"
    Label caption text="on top", halign=center, valign=bottom, font_size=13
}
```

It is as big as its biggest box. A press goes through it to what is under it, except on a box in it that takes the press.

`padding=` keeps every box in it away from its edges. `background=` and a border are drawn behind them.
