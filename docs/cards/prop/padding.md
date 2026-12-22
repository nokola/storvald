<!-- also: property padding_left, property padding_top, property padding_right, property padding_bottom -->
The room between the edge of a box and what is in it. `padding=12` is for all four sides. `padding_left=`, `padding_top=`, `padding_right=` and `padding_bottom=` are for one.

```gogo
Panel plate background=panel, corner_radius=6, padding=12 {
    Label plateText text="padded content", font_size=15
}
Label chip text="padded text", font_size=15, padding=8
```

- It comes after the border: with a border of 2 and a padding of 10, what is in the box starts at 12.
- A Label and an Input have it around their words, a Column, a Row and a Grid around their boxes, a Layers and a View around each box in them.
- `padding=safe` keeps clear of a phone's camera and rounded corners. In a `Scroll`, write it on what is in it, so that this goes under the camera as it scrolls.
- For the room between boxes take `spacing=` or `gap`, for the room around one `margin=`.
