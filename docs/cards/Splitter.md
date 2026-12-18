The bar between two panes of a Row or a Column. Drag it to give one pane
more room and the other less.

```gogo
View page {
    Row width=fill, height=fill {
        Panel files width=260, min_width=160, max_width=480, background=#2C2F38 {
            Label one text="Files"
        }
        Splitter
        Panel preview width=fill, min_width=200 {
            Label two text="Preview"
        }
    }
}
```

- It moves the pane whose size is a number. Between two `fill` panes it
  trades their shares. Two numbers do not build: one pane must be `fill`.
- It stops at `min_width=` and `max_width=` of both panes; with no least
  size written a pane stops at 40.
- A pane cuts what does not fit it.
- The line is 1 thick and takes the page's `accent` under the mouse:
  `thickness=`, `color=`, `when hovered`, `when held`.
- Tab goes to it, and the arrow keys move it.
- `on:edit=` at each step, `on:change=` when it is let go, with the
  pane's new size.
- `host.ui.save_layout()` gives every size the person dragged on the
  page, by the panes' names; `host.ui.restore_layout(&saved)` puts them
  back.
