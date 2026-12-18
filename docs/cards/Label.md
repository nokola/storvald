Display text. A Label with no `font_size=` takes the nearest one above it
(a `theme font_size=` line in an ancestor's body, or the `font_size=` of
a Button it sits in), else the `theme { font_size = … }` default, else
15. `padding=` insets the text within the label's box (a list row
breathes without a wrapper); `background=` and a border draw a plate
behind the text, as on any box.

```gogo
Label title text="Brush size", font_size=18, font_color=text
Label row text="Round brush", font_size=15, padding=8
```

`bold=true` and `italic=true` turn the Label's whole text. A variable font file brings its own bold, with wider letters; any other font is drawn bold in the room its regular letters take. A Label a `when` turns bold keeps the room of its bold text, so the flip moves nothing; with `wrap=true` its lines end where the bold text ends them in both looks, so no word changes line.

```gogo
Label picked text="Files", bold=true
Label tab text="Notes" {
    when selected bold=true
}
```

A Label shows rich text too. `text=rich"…"` reads Markdown's marks: `**bold**`, `*italic*`, and `[words](name)` with a `Run` child that gives the words a look, a press or an address. Code writes Markdown on any Label with `set_markdown`, each part in the Label's `text_theme`. A long text belongs on a `Document`, which lays out only what is in view and lets the reader select and copy.

```gogo
Label saved wrap=true, width=fill, text=rich"Saved to **notes.md**. [Open it](open)" {
    Run open font_color=#2060FF, underline=true, on:activate=openNotes
}
```
