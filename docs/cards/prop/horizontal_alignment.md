<!-- also: property vertical_alignment -->
Where the words are in their box: `left`, `center` or `right` across it with `horizontal_alignment=`, `top`, `center` or `bottom` with `vertical_alignment=`.

```gogo
Label title text="Level 3", width=200, height=60, background=panel,
    horizontal_alignment=center, vertical_alignment=center
```

They place the words in the box. `halign=` and `valign=` place the box itself. In a box as wide as its words there is nothing to see: give it a `width=`.
