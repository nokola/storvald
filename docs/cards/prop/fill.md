How the colors of a Gradient run: `linear` along a line, `radial` from the middle out, `conic` around the middle. Without it: `linear`.

```gogo
Row spacing=8 {
    Gradient lin fill=linear, stops=[teal, purple], width=70, height=40
    Gradient rad fill=radial, stops=[accent, alpha(accent, 0)], width=70, height=40
    Gradient con fill=conic,  stops=[red, yellow, green, blue, red],
        width=70, height=40
}
```

Which way a linear one runs, `angle=` says, or `from=` and `to=`.

The `fill` in `width=fill` is another word: it takes the room that is left.
