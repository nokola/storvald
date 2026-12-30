With `can_drag=false` a pane of a `Dock` stays where the file has it: a person cannot drag its tab, and a tab let go before it lands after it. For a pane that is always there and always first, as a start page.

```gogo
View page {
    Dock work can_drag_pane_to_new_window=true, width=fill, height=fill {
        template Tab $title="" { Label title text=$title, padding=8 }
        layout Row {
            Tabs open {
                Pane home title="Home", can_drag=false { Label one text="Welcome" }
                Pane notes title="Notes" { Label two text="The notes" }
            }
        }
    }
}
```

- The empty room of its strip drags nothing either: the pane's whole group stays.
- Other panes come and go beside it as in any Dock.

Without the word, a pane goes wherever its tab is dragged.
