How high a box is.

```gogo
Column spacing=8, width=120, height=200 {
    Rectangle top    color=teal,   height=40
    Rectangle spring color=purple, height=fill
    Label     tag text="hugged", font_size=14, height=hug
}
```

- **A number**: exactly that high. What is in it and higher is cut.
- **`hug`**: as high as what is in it.
- **`fill`**: takes the room that is left. `fill(2)` takes twice as much of it as `fill`.
- **Without it** the box takes what the box around it gives.

For "at least" and "at most" take `min_height=` and `max_height=`. A `Scroll` with `height=hug` shows all and scrolls only past its `max_height=`.
