Part of a Label's sentence (`text=rich"…"`): `[words](name)` gives the words the look of the `Run` named `name`. A Run takes no room and draws nothing of its own. It holds a look (`font=`, `font_size=`, `font_color=`, `background=`, `bold=`, `italic=`, `underline=`), the states `hovered` and `held`, a press (`on:activate=`) and an address (`url=`), which TurboDot opens in the system's browser after the handler, unless the handler calls `event.prevent_default()`.

```gogo
Label tip wrap=true, width=fill, text=rich"Read the [guide](guide) first." {
    Run guide font_color=#2060FF, underline=true,
        url="https://example.com/guide" {
        when hovered { font_color=#4080FF }
    }
}
```

A press counts on the words' letters, on every line they wrap to; a finger also counts a little above and below them. A recolor on hover lays nothing out. A `when` that turns the words bold (`when hovered { bold=true }`) moves no word after them: each of the Run's words keeps the room of its bold letters, bold or not.
