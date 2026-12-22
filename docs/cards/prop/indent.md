How far a row moves in for each level it is deep. On a `Tree`: 16 when not written. In a `text_theme`, on `list`: how far the items of a list stand in.

```gogo
Tree files width=240, height=100, indent=24 {
    template TreeItem $title="" {
        Label words text=$title, padding=4
    }
    TreeItem art title="art"
    TreeItem hero level=1, leaf=true, title="Hero"
}
```

What is in the row moves, not the row's own box: lit, it is lit from edge to edge.
