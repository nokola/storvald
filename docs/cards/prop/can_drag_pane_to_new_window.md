With `can_drag_pane_to_new_window=true` a person drags a pane out of a `Dock` into a window of its own, to see it on another monitor. Drag a tab out of its strip, or the empty room of a strip of tabs to take the whole strip. The window follows the pointer and lands where you let go (Windows). With TurboDot it is as large as the pane was, and at most half as wide and half as high as the display. On macOS and Linux a tab leaves 24 epx out of the Dock, and its window opens where the system puts it.

```gogo
View page {
    Dock work can_drag_pane_to_new_window=true, width=fill, height=fill {
        template Tab $title="" { Label title text=$title, padding=8 }
        layout Row {
            Pane files title="Files", width=260 { Label one text="The files" }
            Pane notes title="Notes" { Label two text="The notes" }
        }
    }
}
```

- The pane stays a pane of its page: its name, its events and its code work as before.
- In the new window panes are arranged as in the Dock: a tab dropped there joins, splits or lies beside.
- The new window has a title bar the Dock draws: the window's tabs, and buttons that minimize, maximize and close the window (Windows). On macOS and Linux the window keeps the title bar of the system, and its tabs are over its panes.
- To write that bar yourself, add `template TitleBar show_under_system_title_bar_macos_linux=false { … }` to the Dock: its block is what the bar holds, and a `PaneTabs` line there is where the window's tabs sit.
- Let go of the new window over another such window, or over the Dock, and the pane lands there (Windows). While you hold it there, the Dock shows where it lands, and the held window is see-through.
- To put a pane back by hand, drag the new window by the free room of its title bar, or by the pane's tab, and let go over the Dock.
- The window's close button puts its panes back into the Dock.
- The new window may lie behind others. In TurboDot, `host.nav.bring_pane_window_to_front(pane)` brings the window of that pane to the front.
- The last pane that the Dock itself shows stays in the Dock.
- `host.ui.save_layout()` keeps the new window with its place on the desktop, and `host.ui.restore_layout(&saved)` opens it again.
- A program that shows one window alone, as on a phone, keeps every pane in the Dock.

Without the word, a tab let go outside the Dock goes back to where it was.
