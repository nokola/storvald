When the person lets go of a pane of another page over this `Dock`: a pane that was dragged out of its own Dock into a window, with that window let go here. With this line the Dock shows its mark under such a window and hears the drop, also where that window is held over a pane of this Dock that has a window of its own. Nothing has moved yet: the page's code takes what came.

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

- `host.with_page_of_outside_panes(|from: &mut NotesPage, host, keys| …)` calls the page the panes are of, with the keys of their rows there. That page takes them out of its own list.
- This page adds them to its list (`set_items`). Then `host.ui.land_panes_from_outside(&panes)` puts the new panes where the mark was.

Only a pane that is a row of a `repeat` comes from outside: a pane the file writes by itself stays in its page. Without the line, a pane let go over the Dock stays in its window. Windows only: no other system moves a window with the pointer.
