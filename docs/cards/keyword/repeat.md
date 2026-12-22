Makes what is in it once for each item that the code gives. `$item` is the item, and `by $item.id` is what tells the items apart. The rows are boxes of what is around the `repeat`: in a `Column` they go down.

```gogo
Column spacing=8 {
    Label text="Today"
    repeat tasks by $item.id {
        empty { Label text="Nothing due today" }
        Label text=$item.title
    }
}
```

`as $brush` gives the item another name. It reads better, and is needed where `$item` is taken.

```gogo
Column spacing=4 {
    Label text="Brushes"
    repeat brushes as $brush by $brush.id {
        empty { Label text="no brushes yet" }
        Button text=$brush.name, on:activate=OnBrushActivate
    }
}
```

**In code**, give the `repeat` all of its items each time one changes, by its name (`NAMES.tasks`). An item is a record of fields. A row whose key is still there keeps its box, with the new data on it.

```rust
fn task(id: i64, title: &str, done: bool) -> Item {
    Item::Record(vec![("id".to_string(), ItemValue::Int(id)), ("title".to_string(), ItemValue::Str(title.to_string())), ("done".to_string(), ItemValue::Bool(done))])
}
```

```rust
    host.rt.set_items(&mut host.page, tasks, &[task(1, "Buy milk", false), task(2, "Call mom", true)]).expect("two rows with different keys");
```

- **An event in a row** tells which row: `on:activate=CellPicked` gives `Handler::CellPicked(row)`, and `Runtime::item_key(&page, event.node)` is its key.
- **Two items with the same key**: nothing changes, and `set_items` returns the error.
- **Without `by`**, code says how many rows there are (`Runtime::set_count`) and fills them itself.
- **For rows to pick, or that scroll**, put the `repeat` in a `List`, with a `ListItem` in it.
