The shape of a box: its width divided by its height. 1 is a square, 1.78 a wide screen. You write one side, and the other follows.

```gogo
Layers {
    Rectangle wide color=#4488CCFF, width=fill, aspect=1.78,
        margin_left=12, margin_right=12
    Rectangle square color=#CC8844FF, width=fill, height=fill, aspect=1
}
```

- With `fill` on both sides the box is the largest of that shape that fits, in the middle.
- With both sides written as numbers there is nothing left to follow: leave one out.
- **`aspect=natural`** is the shape of an `Image`'s own picture. A picture with `loading=lazy` has no shape until its size is known.

```gogo
Tiles cols=2 {
    Panel a background=#222222FF { Image source="res://icon.svg", aspect=natural }
    Panel b background=#444444FF { Image source="res://icon.svg", aspect=natural }
}
```

A number works in a `Layers`, a `View` or a `slot`, `natural` everywhere.
