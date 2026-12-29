What a press of a `WindowButton` does to the window: `minimize`, `maximize` or `close`. Every WindowButton writes it, on its own line.

```gogo
TitleBar bar width=fill, height=36, show_under_system_title_bar_macos_linux=false {
    Label title text="Settings", width=fill
    WindowButton close action=close, text="×"
}
```

`maximize` gives a window that is as large as its screen its size back. `close` asks the pages first, as the system's own close button does.
