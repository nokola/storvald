How a few words of a Label look, and what a press on them does. The words are `[words](name)` in the Label's `text=rich"…"`, and the `Run` has that name.

```gogo
Label tip wrap=true, width=fill, text=rich"Read the [guide](guide) first." {
    Run guide font_color=#2060FF, underline=true,
        url="https://example.com/guide" {
        when hovered { font_color=#4080FF }
    }
}
```

- It takes `font=`, `font_size=`, `font_color=`, `background=`, `bold=`, `italic=`, `underline=`, `when hovered` and `when held`.
- `on:activate=` hears the press. `url=` then opens the address in the browser, unless the handler calls `event.prevent_default()`.
- A press counts on the letters, on every line they are on. For a finger, a little above and below them too.
- Words that turn bold under the mouse move nothing: they have the room of their bold letters from the start.
