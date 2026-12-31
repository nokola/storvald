Where the tabs of a pane's window sit in that window's title bar. A line in a Dock's `template TitleBar`.

```gogo
View page {
    Dock work can_drag_pane_to_new_window=true, width=fill, height=fill {
        template Tab $title="" {
            Label title text=$title, padding=8
            when selected background=#2C2F38
        }
        template TabBar height=34
        template TitleBar height=34, background=#20232B, show_under_system_title_bar_macos_linux=false {
            PaneTabs
            WindowButton close action=close, text="×", width=46, height=fill
        }
        layout Row {
            Pane files title="Files", width=260 { Label one text="The files" }
            Tabs editors {
                Pane readme title="readme.md" { Label two text="Read me" }
                Pane plan title="plan.md" { Label three text="The plan" }
            }
        }
    }
}
```

- A window with one group of tabs has one row on top: its tabs, then what else the bar holds. The tabs stand on the bar's lower edge, on the pane they pick.
- The free room beside the tabs moves the window, as the bar's own free room does (Windows).
- A window split into several groups keeps each group's tabs over its panes. The room in the bar is empty then, and moves the window.
- Without the line the tabs stay under the bar, and the bar names the pane as its block writes it (`Label text=$title`).
- It fills what the bar's other boxes leave. `width=` and `height=` on its line say otherwise.
- It takes no name and no block: the Dock's `template Tab` and `template TabBar` write the tabs. A bar has one `PaneTabs`, and the line builds in a Dock's `template TitleBar` alone (G7028).
- The plain bar a Dock draws with no `template TitleBar` holds the tabs the same way.
- Where the system draws the window's title bar and the Dock's bar is gone (`show_under_system_title_bar_macos_linux=false`), the tabs are over their panes.
