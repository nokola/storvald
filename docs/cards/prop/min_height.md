How high a box is at least. It can still grow, with what is in it or with the room there is.

```gogo
style ToolButton min_height=36
Row spacing=10 {
    Button paintButton .ToolButton text="Paint"
    Button undoButton  .ToolButton text="Undo"
}
```

A finger needs about 44 to hit a button. `min_height=` counts more than a `height=` that comes from a `when` or a style, and more than `max_height=`. On one line with a number as `height=` it does not build.
