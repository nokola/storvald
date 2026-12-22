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
