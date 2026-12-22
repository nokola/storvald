How wide a box is at least. It can still grow, with what is in it or with the room there is.

```gogo
Column spacing=8 {
    Button okButton     text="OK",     min_width=120
    Button cancelButton text="Cancel", min_width=120
}
```

`min_width=` counts more than a `width=` that comes from a `when` or a style, and more than `max_width=`. On one line with a number as `width=` it does not build. `width=hug, min_width=100, max_width=300` is as wide as what is in it, from 100 to 300.
