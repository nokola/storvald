What shows while a `repeat` has no rows, also at the start, before the code gave any. Write it first in the `repeat`.

```gogo
Column {
    repeat tasks by $item.id {
        empty {
            Label text="No tasks yet"
        }
        Label text=$item.title
    }
}
```

What is beside the `repeat` stays, such as a title. A `List` must have an `empty`, beside its `repeat` and not in it. `empty { }` says that nothing shows.
