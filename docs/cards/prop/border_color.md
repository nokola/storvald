The color of a box's border. It needs `border_thickness=` too: one alone draws nothing.

```gogo
Row spacing=10 {
    Panel framed background=panel, border_color=accent, border_thickness=2,
        padding=10 {
        Label framedText text="framed", font_size=14
    }
    Circle ring width=44, height=44, border_color=accent, border_thickness=2
}
```

A `Circle` with the two is a ring.
