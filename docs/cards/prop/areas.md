The cells of a `Grid` by name, one text for each row: the names from left to right, then `:` and the row's height. A box goes where its name is.

```gogo
Grid cols=[90, fill], height=200,
    areas=["header header : 40",
           "nav    body   : fill"] {
    Rectangle header color=charcoal
    Rectangle nav    color=teal
    Rectangle body   color=purple
}
```

- A name in cells side by side, or in rows below each other, makes the box that large. Its cells must make a rectangle.
- `.` is a cell with nothing in it.
- Every row needs its height here: `row_height=` is for a Grid with `row` blocks.
