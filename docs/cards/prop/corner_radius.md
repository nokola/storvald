<!-- also: property corner_radius_top_left, property corner_radius_top_right, property corner_radius_bottom_right, property corner_radius_bottom_left -->
How round the corners of a box are.

```gogo
Panel card background=panel, corner_radius=10, padding=12 {
    Label cardText text="rounded card", font_size=15
}
```

Each corner has a word of its own: `corner_radius_top_left`, `corner_radius_top_right`, `corner_radius_bottom_right`, `corner_radius_bottom_left`. The later one on the line counts. A sheet at the bottom of the screen is round at the top only:

```gogo
Panel sheet background=panel, corner_radius=12,
        corner_radius_bottom_right=0, corner_radius_bottom_left=0,
        padding=12 {
    Label sheetText text="bottom sheet", font_size=15
}
```
