What a `TitleBar` does in a window whose title bar the system draws, as macOS and Linux do. Every TitleBar writes it, on its own line.

```gogo
TitleBar bar width=fill, height=36, under_system_title_bar=gone {
    Label title text="Settings", width=fill
    WindowButton close action=close, text="×"
}
```

- `stays`: the bar is a row under the system's title bar. For a bar that holds tabs or tools.
- `gone`: the bar takes no room. For a bar that holds a title and buttons alone: the system's bar shows both already.

Its `WindowButton`s are gone there with both words.
