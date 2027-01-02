When the person lets go of a pane of another page over this `Dock`: a pane that was dragged out of its own Dock into a window, with that window let go here, or a row of a list that your code drags as a pane. With this line the Dock shows its mark under such a window and hears the drop, also where that window is held over a pane of this Dock that has a window of its own. Nothing has moved yet: the page's code takes what came.

```gogo
View page {
    Dock work can_drag_pane_to_new_window=true, width=fill, height=fill, on:pane_from_outside=PanesArrived {
        template Tab $title="" { Label title text=$title, padding=8 }
        layout Row {
            Tabs editors {
                repeat open by $item.path {
                    Pane file title=$item.path { Label body text=$item.path }
                }
                empty { Label nothing text="Nothing is open" }
            }
        }
    }
}
```

In the handler, with TurboDot:

- `host.with_page_of_outside_panes(|from: &mut NotesPage, host, panes| …)` calls the page the panes are of, with each pane as that page knows it: `OutsidePane::Row(key)` for a row of a `repeat`, `OutsidePane::Written(node)` for a pane its file writes by itself. That page takes a row out of its own list, and hides a pane it writes.
- This page adds them to its list (`set_items`). Then `host.ui.land_panes_from_outside(&panes)` puts the new panes where the mark was.

A pane the file writes by itself has no row to take away: its page gives what the pane shows, and hides it. Without the line, a pane let go over the Dock stays in its window. Windows only: no other system moves a window with the pointer.

**A row of a list**, on every system: its page calls `host.drag_as_pane(key, DragLabel { name: "main.rs", icon: None, hint: "Esc to cancel" })` in the handler of `on:drag_out=`. Let go here, the row comes as `OutsidePane::Row(key)`, and this page opens what the key stands for. For a list in this same page, `host.panes_from_outside()` gives it.
