<!-- also: state leaf -->
With `leaf=true` a row of a `Tree` never opens: a file among folders. It is a state too: `when leaf` hides the row's arrow.

```gogo
Tree files width=240, height=120 {
    template TreeItem $title="" {
        Row spacing=6 {
            Label arrow text=">", width=14
            Label words text=$title
        }
        when leaf arrow.visibility=space_only
    }
    TreeItem art title="art"
    TreeItem hero level=1, leaf=true, title="Hero"
}
```

A folder with nothing in it yet is no leaf: it can be opened, and the code then fills it (`on:open=`).
