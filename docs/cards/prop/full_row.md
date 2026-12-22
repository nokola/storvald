`full_row=true`: the tile is as wide as the whole row of its `Tiles`, however many columns there are. For a title or a banner among tiles.

```gogo
Tiles cols=2 {
    Label text="section", full_row=true, font_size=20
    Panel a background=teal, height=50
    Panel b background=purple, height=50
    Panel banner full_row=true, background=orange, height=32
}
```

It takes the place of `span=`.
