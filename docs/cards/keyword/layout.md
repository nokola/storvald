How the rows of a List lie. What its line says is for the rows alone: `spacing=` is the room between them.

```gogo
List bag select=one {
    Label text="Inventory"
    empty { Label text="your bag is empty" }
    layout Flow spacing=6 {
        repeat loot by $item.id {
            ListItem padding=6 {
                Column spacing=2 {
                    Rectangle 48x48
                    Label text=$item.name
                }
            }
        }
    }
}
```

| Word | How the rows lie | The List scrolls |
|---|---|---|
| `layout Column` | one below the other, as without the block | down |
| `layout Row` | side by side | sideways |
| `layout Flow` | side by side, then on in the next row | down |
| `layout Tiles` | in `cols=` columns that are all as wide | down |

The arrow keys go the way the rows lie. In the block stands the `repeat` alone: `empty` and all else stand beside the block. With `layout Row`, `width=hug` makes the List as wide as its rows, up to `max_width=`.
