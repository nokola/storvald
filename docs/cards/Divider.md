A thin line between the boxes of a `Row`, a `Column` or a `Toolbar`. Its stack says which way it runs: down in a Row and a Toolbar, across in a Column. It is as long as the stack is across, unless `height=` (in a Row) or `width=` (in a Column) says less.

```gogo
Column width=200, spacing=8 {
    Label title text="Brushes"
    Divider
    Label hint text="Pick one"
    Divider thickness=2, color=accent, width=80
}
```

It has the same weight everywhere on the page, on every screen: its thickness is a whole number of pixels. A `Rectangle` one unit high may be one pixel or two, by where it lands.

A Divider in any other box doesn't build (G7030). Placed by its margins over other boxes, a line is a `Rectangle`.
