<!-- also: line TreeItem -->
Rows that open and close, as folders do. The rows are flat: each says how deep it is with `level=`, and belongs to the row above it that is less deep. A row that never opens says `leaf=true`.

```gogo
Tree settings width=240, height=160, indent=18 {
    template TreeItem $title="" {
        Row spacing=6, padding=4 {
            Label arrow text=">", width=14
            Label words text=$title
        }
        when opened arrow.text="v"
        when leaf arrow.visibility=space_only
    }
    TreeItem fonts title="Fonts"
    TreeItem size level=1, leaf=true, title="Size"
    TreeItem about leaf=true, title="About"
}
```

The arrow is the file's own: gogo draws none. For rows from the code, write a `repeat` with `by` in place of the `TreeItem` lines.

A press on a row picks it, opens or closes it, and then raises `activate`. The events carry the row's key, not its number, which changes as a row above it opens. `on:drag_out=` hears a row that the person drags away, as in a `List`. A Tree scrolls by itself: never put it in a `Scroll`.
