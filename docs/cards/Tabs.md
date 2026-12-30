<!-- also: line Tab -->
A row of tabs with one of them picked, always. `template Tab` says what a tab looks like, the `layout` block holds the tabs: written out, or a `repeat` over what the code gives.

```gogo
View page {
    Column width=fill, spacing=8 {
        Tabs side width=fill, height=hug, on:change=SidePicked {
            template Tab $title="" {
                Label words text=$title, padding=8
                when selected background=#2C2F38
            }
            layout Row spacing=2 {
                Tab files title="Files"
                Tab search title="Search"
            }
        }
    }
}
```

What belongs to a tab is written beside the Tabs, not in it. The code hears which tab is picked: `Handler::SidePicked(SideTab::Files)`. The mouse picks a tab as its button goes down, a finger as it lifts.

- `on:close=` hears Ctrl+W and the mouse's middle button. No tab closes by itself: the code takes it out of its list.
- `on:reorder=` lets the person drag a tab to another place.
- `on:drag_out=` hears a tab dragged out of the strip, with where the pointer is: the code takes it out of its list, for a window of its own.
- `on:reselect=` hears a press on the tab that is picked already.
- Ctrl+Tab goes to the next tab, Ctrl+Shift+Tab to the one before.
