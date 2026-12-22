How wide and how high a box is at least: `min_size=44x36`. One number is both sides, `44x` and `x36` are one of them. The box can still grow.

```gogo
Row spacing=8 {
    Button aButton text="A", min_size=44x44
    Button bButton text="B", min_size=44x44
}
```

`Button b 44x36`, with no word, is exactly that size. See `min_width=` for what counts more.
