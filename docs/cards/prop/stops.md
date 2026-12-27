The colors of a `Gradient`, one after the other, at least two.

```gogo
Gradient fade fill=linear, angle=90,
    stops=[white@0, alpha(blue, 0.5)@0.24, accent@1], height=40, width=100
```

- **`@0.24`** after a color says where it is, from 0 to 1. Write it for all of them, or for none: then they are as far from each other. Two at one place make a hard edge.
- **`/0.5`** says how solid it is. It comes before the `@`. To let a color fade out, end with `alpha(white, 0)`.
- **To change one** in a `when` or an `anim`: `stop_1_color` and `stop_1_offset` are those of the first one, `stop_2_color` of the second.
