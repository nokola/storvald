The color of the line inside a box's edge. It needs `outline_thickness=` too: one alone draws nothing.

```gogo
Panel picked width=120, height=80, background=panel,
    outline_color=accent, outline_thickness=2 {
    Label pickedText text="picked", font_size=14
}
```

The line is drawn over what is in the box and takes no room. Write the color in a `when` and the line shows only then: `when hovered outline_color=accent`.
