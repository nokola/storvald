The row of a page that is its window's title bar: a title, tabs or tools, and the window's buttons, in one row at the window's top.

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

- It lays what it holds out side by side, as a `Row` does, and takes a Row's words.
- Its free room moves the window: a press where nothing in the bar takes one. A double click there makes the window as large as its screen. A `Label` takes no press, so a title moves the window too.
- A page has one at most.
- `show_under_system_title_bar_macos_linux=` says whether the bar shows on macOS and Linux, where the system draws the window's title bar. Every TitleBar writes it. `true`: the bar is a row under the system's, for tabs or tools. `false`: it takes no room, for a bar that holds a title and buttons alone. Its `WindowButton`s are gone there either way. On Windows the word does nothing.
- gogo knows no window. The program that shows the page moves the window and takes the system's title bar away (TurboDot, on Windows).
