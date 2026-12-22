<!-- also: property margin_left, property margin_top, property margin_right, property margin_bottom -->
The room around a box in a `Layers` or a `View`, measured from the edges of what it is in. `margin=12` is for all four sides. `margin_left=`, `margin_top=`, `margin_right=` and `margin_bottom=` are for one.

```gogo
Layers screen width=240, height=160 {
    Rectangle bg color=charcoal, width=fill, height=fill
    Panel toast background=panel, padding=8, halign=center, valign=top,
        margin_top=16 {
        Label toastText text="Saved", font_size=14
    }
}
```

- A number below 0 lets the box hang over the edge.
- In the middle, a margin on one side moves the box by half: `halign=center, margin_left=20` is 10 right of the middle.
- `margin=safe` keeps the box clear of a phone's camera and rounded corners.
- In a `Column`, a `Row`, a `Grid`, a `Tiles` or a List, boxes have no margins: take `spacing=`, `gap` or `padding=`. The one box in a `Scroll` can have them.
