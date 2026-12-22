Boxes in rows and columns that line up. `cols=` says how wide the columns are: a number, `hug` for as wide as the widest cell, `fill` for the room that is left. The boxes of each `row` go into them from left to right.

```gogo
Grid cols=[20, fill, 30] {
    row height=30 {
        Panel background=green
        Panel background=purple
        Panel background=yellow
    }
    row {
        Label text="hello"
    }
    row {
        Label text="world"
    }
}
```

Or give each cell a name. Each text of `areas=` is a row: names, then the row's height. A box goes where its name is, and a name written twice makes it that much wider.

```gogo
Grid cols=[200, fill], height=fill,
    areas = ["header header : 50",
            "sidebar body : fill",
            "footer footer : 80"] {
    Panel header background=red
    Panel sidebar background=blue
    Panel body background=green
    Panel footer background=purple
}
```

One Grid takes one of the two ways.
