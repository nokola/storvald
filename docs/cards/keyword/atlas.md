<!-- also: line slice -->
One picture file that holds many small ones: a sheet of icons, of stickers. The picture is read once, however many of its parts show.

```gogo partial
// Squares of one size, counted from 0, left to right, then down.
atlas animals source="res://art/animals.png", cell=80x80

// Parts with a name each, in the picture's own pixels.
atlas tools source="res://art/tools.png" {
    slice play x=0, y=0, size=48x48
    slice pause x=48, y=0, size=48x48
}

View page {
    Image cat 40x40, source=animals[12]
    Image play 24x24, source=tools.play
}
```

`from="res://art/ui.json"` in place of `source=` takes the list that a packing program wrote. `edge=12` keeps the outer 12 pixels as they are when the picture is stretched: a frame, a speech bubble.
