How deep a row of a `Tree` is, from 0. The row belongs to the one above it that is less deep: it shows while that one is open.

```gogo
Tree files width=240, height=120 {
    template TreeItem $title="" {
        Label words text=$title, padding=4
    }
    TreeItem art title="art"
    TreeItem heroes level=1, title="heroes"
    TreeItem ann level=2, leaf=true, title="Ann"
}
```

A row from the code takes it from its item: `level=$item.level`.
