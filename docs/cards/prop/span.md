How many columns of a `Tiles` a tile takes. Without it: 1.

```gogo
Tiles cols=3 {
    Panel a background=teal, height=40
    Panel b background=purple, height=40
    Panel wide span=2, background=orange, height=40
    Panel c background=yellow, height=40
}
```

A tile that does not fit into the row goes on in the next one, and the room it left stays empty. For a whole row take `full_row=true`.
