When a row of a `Tree` opens or closes, or as a `Menu` opens. The place for the code to read a folder only once somebody looks into it.

```gogo
Tree files width=240, height=120, on:open=FolderOpened {
    template TreeItem $title="" {
        Label words text=$title, padding=4
    }
    TreeItem art title="art"
}
```

The handler carries the row's key and whether it is open now: `Handler::FolderOpened(key, true)`.
