The point of a box that stays in place while `scale=` and `rotate=` change it: `0x0` is its top left corner, `1x1` its bottom right, `0.5x0.5` its middle, which it is when not written.

```gogo
Panel door 60x90, background=accent, pivot=0x0.5 {
    when hovered scale.x=0.4
}
```

This door turns on its left edge.
