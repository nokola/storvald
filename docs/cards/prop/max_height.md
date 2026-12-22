How high a box is at most. With `height=hug` it is as high as what is in it, up to there. With `height=fill` it takes the room there is, up to there.

```gogo
Column menu {
    Button newGame text="New Game"
    List picker height=hug, max_height=400 {
        empty { Label text="nothing yet" }
        repeat tasks by $item.id {
            ListItem { Label text=$item.title }
        }
    }
}
```

- **What is higher is cut**, but a `Scroll`, a `List` and a `Document` scroll then. That makes a menu that grows with its rows and scrolls only when it must.
- **`max_height=fill`** is as much as `fill` would take.
- **A `min_height=`** that is more counts more.
- **In a `Column`** a box can't have `height=fill` with a limit, nor `max_height=fill`: write the limit on the Column.

A List takes it with `height=hug` alone: without that it has the room it is given.
