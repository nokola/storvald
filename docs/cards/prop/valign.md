Where a box is from top to bottom: `top`, `center` or `bottom`. How high it is, `height=` says.

```gogo
Row spacing=8, height=44 {
    Label sizeLabel text="Size", font_size=15, valign=center
    Slider sizeSlider min=1, max=100, value=40, width=fill, valign=center
}
```

**`baseline`**, in a Row or a Toolbar, puts the letters of several boxes on one line, whatever their size. Write it on each of them. A picture stands on that line with its bottom.

```gogo
Row spacing=8 {
    Label title text="Boss fight", font_size=20, valign=baseline
    Label status text="busy", font_size=12, valign=baseline
}
```

A box with `height=fill` has no room to move in, unless it has a `max_height=`. For the words in a Label's box take `vertical_alignment=`.
