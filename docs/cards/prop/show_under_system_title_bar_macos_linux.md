Whether a `TitleBar` shows on macOS and Linux, where the system draws the window's title bar. Every TitleBar writes it, on its own line.

```gogo
TitleBar bar width=fill, height=36, show_under_system_title_bar_macos_linux=false {
    Label title text="Settings", width=fill
    WindowButton close action=close, text="×"
}
```

| | Windows | macOS and Linux, `true` | macOS and Linux, `false` |
|---|---|---|---|
| The system's title bar | none | drawn | drawn |
| Your `TitleBar` | the window's title bar | a row under the system's | takes no room |
| Your `WindowButton`s | shown | gone | gone |

- `true`: for a bar that holds tabs or tools.
- `false`: for a bar that holds a title and buttons alone: the system's bar shows both already.
- On Windows the word does nothing.
