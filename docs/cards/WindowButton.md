A button of a `TitleBar` that minimizes, maximizes or closes the window, with no code.

```gogo
View page {
    Column width=fill, height=fill {
        TitleBar bar width=fill, height=36, background=#20232B, show_under_system_title_bar_macos_linux=true {
            Label title text="Notes", width=fill, padding_left=12, valign=center
            WindowButton minimize action=minimize, text="–", width=46
            WindowButton maximize action=maximize, width=46 {
                Label sign text="□", halign=center, valign=center
                when maximized sign.text="❐"
            }
            WindowButton close action=close, text="×", width=46
        }
        Label body text="The page."
    }
}
```

- `action=` says what a press does: `minimize`, `maximize` (a window that is as large as its screen goes back to its size) or `close`. Every WindowButton writes it.
- It is a `Button` in all else: its words, its styles, its `when hovered`. It is no switch (`toggle=`) and does not repeat while held.
- `close` asks first, as the system's own close button does: a page can say no (unsaved work).
- `when maximized` in its block holds while the window is as large as its screen: the place for the button's other sign.
- With `on:activate=` the page's handler runs first, then the action. The handler keeps the window as it is with `event.prevent_default()`. A WindowButton's name alone is no handler.
- It stands in a `TitleBar`, and is gone where the system draws the window's buttons.
