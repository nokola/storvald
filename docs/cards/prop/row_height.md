How high each `row` of a `Grid` is: a number, `hug` for as high as its cells, `fill` for an equal part of the room.

```gogo
Grid cols=[hug, fill], row_height=28 {
    row {
        Label aLabel text="Size", font_size=14
        Rectangle aBar color=accent
    }
    row {
        Label bLabel text="Flow", font_size=14
        Rectangle bBar color=teal
    }
}
```

A `row height=` counts more, for that row. With `areas=` each row says its own height.
