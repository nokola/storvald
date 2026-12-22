How wide the columns of a `Grid` are, from left to right.

```gogo
Grid cols=[hug, fill, 60] {
    row height=30 {
        Label nameLabel text="Size", font_size=14
        Rectangle bar color=accent
        Label valLabel text="80", font_size=14
    }
}
```

- A number is that wide.
- `hug` is as wide as the widest cell in it.
- `fill` takes the room that is left. `fill(2)` takes twice as much of it as `fill`.

Each `row` says how high it is. In a `Tiles`, `cols=` is how many columns there are.
