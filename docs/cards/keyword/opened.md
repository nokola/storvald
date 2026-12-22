The state of a Tree's row that is open. `when opened` turns its arrow, or shows another icon. A row that never opens is in the state `leaf` instead.

```gogo
Tree files width=240, height=120 {
    template TreeItem $title="" {
        Row spacing=6 {
            Label arrow text=">", width=14
            Label words text=$title
        }
        when opened arrow.text="v"
        when leaf arrow.visibility=space_only
    }
    TreeItem art title="art"
    TreeItem hero level=1, leaf=true, title="Hero"
}
```

Write what it changes in the file. A text that the code or the row gives wins over every `when`.
