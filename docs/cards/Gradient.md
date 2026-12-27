Colors that run into each other. `stops=` lists them. After a color, `/0.5` says how solid it is and `@0.24` where it is, from 0 to 1.

```gogo
Gradient fade fill=linear, angle=90, stops=[white@0, alpha(blue, 0.5)@0.24, accent@1],
    height=40, width=100
```

- **`fill=`** says how they run: `linear` along a line, `radial` from the middle out, `conic` around the middle.
- **`angle=`** turns a linear one: at 0 it runs up, at 90 to the right.
- Give it a size: it has none of its own.

```gogo
Gradient flash fill=radial, stops=[#FFFFFF6B@0, #FFFFFF6B@0.94, alpha(#FFFFFF6B, 0)@1],
    width=100, height=40
```
