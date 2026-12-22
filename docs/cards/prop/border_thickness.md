How thick a box's border is. It needs `border_color=` too: one alone draws nothing.

```gogo
Panel outlined background=panel, border_color=border, border_thickness=1.5,
    padding=10 {
    Label outlinedText text="outlined", font_size=14
}
```

The border lies inside the box. What is in the box starts after the border and its `padding=`. A number such as 1.5 is fine.
