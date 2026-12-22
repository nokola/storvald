Tiles in columns that are all as wide, as on a phone's start page. `cols=` says how many columns. The tiles go in the order you write them, and on in the next row when one does not fit.

```gogo
Tiles cols=2 {
    Label text="top picks", full_row=true, font_size=24
    Panel a background=teal { Image source="res://icon.svg", aspect=natural }
    Panel b background=purple { Image source="res://icon.svg", aspect=natural }
    Panel wide span=2, background=orange, height=60
}
```

- `span=2` makes a tile two columns wide, `full_row=true` as wide as the row.
- `spacing=` is the room between tiles, both ways. Without it they touch.
- A tile is as high as what is in it. With `aspect=natural` an `Image` keeps its shape, so square pictures make square tiles.
- What is too wide for its tile lies over the next one. Cut it, with `clip_text=end` on a Label or `clip_contents=true` on a box, or make the tile wider.
