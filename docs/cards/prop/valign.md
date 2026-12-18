WHERE the control sits on y: `top` / `center` / `bottom`, and in a Row
`baseline` — position only, sizing stays with `height=`. The classic Row use: `valign=center` on a
label next to a taller control. `valign=center` on a `height=fill` axis
is an error (`top`/`bottom` there are accepted and move nothing) — unless
the fill is capped (`max_height=`), where the side places the box and no
side means centered (D245, see `max_width`). Don't confuse with `vertical_alignment`,
which places TEXT inside a Label's own box.

```gogo
Row spacing=8, height=44 {
    Label sizeLabel text="Size", font_size=15, valign=center
    Slider sizeSlider min=1, max=100, value=40, width=fill, valign=center
}
```

`baseline` stands the letters of a Row's or a Toolbar's boxes on one line,
whatever their font sizes. Write it on each box that shares the line: a text,
a button or a field stands with its first line of letters, a picture with its
bottom. No other word lines up two sizes: each text stands on a pixel of its
own. Out of both, and on a box that holds boxes, it does not build (G1022).

```gogo
Row spacing=8 {
    Label title text="Boss fight", font_size=20, valign=baseline
    Label status text="busy", font_size=12, valign=baseline
}
```
