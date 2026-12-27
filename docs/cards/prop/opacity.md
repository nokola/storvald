How solid a box is, with all in it: 1 as it is, 0 not to be seen.

```gogo
Row spacing=10 {
    Rectangle solid color=accent, size=60x28
    Rectangle faded color=accent, size=60x28, opacity=0.35
}
```

An `anim`, a `when` and a `transition` can change it. For one color alone, write it with the color: `alpha(black, 0.5)`. To darken a box and keep it solid, write [`brightness=`](brightness.md).
