How wide a box is.

```gogo
Row spacing=8, height=40 {
    Rectangle fixed color=teal,   width=90
    Rectangle rest  color=purple, width=fill
    Rectangle twice color=orange, width=fill(2)
}
```

- **A number**: exactly that wide. What is in it and wider is cut.
- **`hug`**: as wide as what is in it.
- **`fill`**: takes the room that is left by the others. `fill(2)` takes twice as much of it as `fill`.
- **Without it** the box takes what the box around it gives.

For "at least" and "at most" take `min_width=` and `max_width=`: `width=fill, max_width=380, halign=center` fills a phone and stays in the middle of a tablet.
