Gives the item of a `repeat` a name of its own, in place of `$item`. It stands before `by`.

```gogo
Column {
    Label text="Brushes"
    repeat brushes as $brush by $brush.id {
        empty { Label text="no brushes yet" }
        Label text=$brush.name
    }
}
```

It reads better in a long row, and is needed where the file has another `$item`.

On an `each` line of an anim or a `page_transition`, `as` names the box each step moves, so a step can work out its number from it:

```gogo
style Card width=40, height=60, background=panel, corner_radius=4
anim fan {
    each .Card as $card {
        rotate to=6 * $card.index, duration=0.3
    }
}
Row hand on:show=play(fan) {
    Panel first .Card
    Panel second .Card
    Panel third .Card
}
```

- `$card.index` is the box's place, 0 for the first, and `$card.count` how many there are.
- In `each page_item as $item` of a `page_transition` the item has more: `$item.direction_from_tap.x` and `.y`, `$item.distance_from_tap`, `$item.x`, `$item.y`, `$item.random`.
- The calculation goes in a step's `from=`, `to=` and `offset=`.
