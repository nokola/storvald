Puts boxes side by side. They touch, unless you write `spacing=`: the room between each two of them. `gap` makes room at one place.

```gogo
Row spacing=10 {
    Button paintButton text="Paint", min_height=36
    gap fill
    Button undoButton text="Undo", min_height=36
}
```
