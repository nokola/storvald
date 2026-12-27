Shows words.

```gogo
Label title text="Brush size", font_size=18, font_color=text
Label row text="Round brush", font_size=15, padding=8
```

- Their size is `font_size=`, else that of the nearest box around the Label that has one, else the theme's, else 15.
- `padding=`, `background=` and a border make a plate for the words.
- `font_weight=bold` and `italic=true` are for all of its words. A Label that a `when` turns bold has the room of its bold words from the start, so nothing moves.

```gogo
Label picked text="Files", font_weight=bold
Label tab text="Notes" {
    when selected font_weight=bold
}
```

A few words can look different, or be a link. Write `text=rich"…"` with Markdown's marks: `**bold**`, `*italic*`, `[words](name)`. The `Run` with that name says how those words look and what a press on them does.

```gogo
Label saved wrap=true, width=fill, text=rich"Saved to **notes.md**. [Open it](open)" {
    Run open font_color=#2060FF, underline=true, on:activate=openNotes
}
```

Code shows Markdown in any Label with `set_markdown`. For a long text, or one to select and copy, take a `Document`.
