What tells the items of a `repeat` apart. With it, a row keeps what it has when the items are sorted, added or taken out: its pick, what is typed in it.

```gogo
Column {
    Label text="three key shapes"
    repeat tasks by $item.id { empty { } Label text=$item.title }
    repeat names by $item { empty { } Label text=$item }
    repeat rows by $item.meta.uuid { empty { } Label text=$item.name }
}
```

- The key is a text or a whole number. `by $item` takes the item itself. `$item.meta.uuid` is one field, with the name `meta.uuid`.
- Two items with the same key: nothing changes, and `set_items` returns the error.
- Without `by`, code says how many rows there are (`Runtime::set_count`) and fills them itself.
