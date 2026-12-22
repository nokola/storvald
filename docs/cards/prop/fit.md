How an `Image` puts its picture into a box of another shape.

```gogo
Row spacing=8 {
    Image a source="res://icon.svg", width=96, height=48
    Image b source="res://icon.svg", width=96, height=48, fit=cover
    Image c source="res://icon.svg", width=96, height=48, fit=distort
}
```

- **`contain`**, the default: all of the picture shows, in the middle, with room at two sides.
- **`cover`**: the box is full, and what is over the edge is cut.
- **`distort`**: the picture is pulled to the box's shape.

The box is the Image's own, not the Panel around it. When both have the same shape the three look alike. To give the box the picture's shape, write `aspect=natural`.
