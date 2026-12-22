Where a Label's text is cut when it is too long for its box. `end` cuts it at the edge. `path` keeps the name of a file and takes folders out of the middle: `art/…/hero.png`.

```gogo
Column width=160, spacing=6 {
    Label title text="A very long name for a level", width=fill, clip_text=end
    Label file text="res://art/people/heroes/hero.png", width=fill,
        clip_text=path
}
```

A cut Label asks for no width, so a long name doesn't push its neighbors away. In a `Row` it is as wide as its words while there is room.

For a text that goes on in the next line, write `wrap=true`. `clip_text=none` is for a `when` that ends the cut.
