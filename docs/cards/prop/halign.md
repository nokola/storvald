Where a box is from left to right: `left`, `center` or `right`. How wide it is, `width=` says.

```gogo
Column spacing=8, width=220 {
    Button leftButton   text="left",   halign=left
    Button centerButton text="center", halign=center
    Button rightButton  text="right",  halign=right
}
```

A box with `width=fill` has no room to move in, unless it has a `max_width=`: then `halign=` says where it is in the room that is left.

For the words in a Label's box take `horizontal_alignment=`.
