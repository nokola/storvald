How wide and how high a box is, both at once: `size=220x110`. Without the word it is the same: `Button b 44x36`. `220x` and `x110` are one of the two.

```gogo
Column spacing=8 {
    Rectangle chip color=teal, size=120x28
    Rectangle tall color=purple, size=60x44
}
```

The box is exactly that size. For one that can grow, take `min_size=`.
