The words that a box shows.

```gogo
Column spacing=6 {
    Label greeting text="Hello, Gogo", font_size=16
    Button okButton text="OK", min_width=100
}
```

- `/newStroke` after the words is their name in the files of other languages: `text="new stroke"/newStroke`.
- `\n` starts a line, `\t` is a tab, `\"` and `\\` are the signs themselves.
- `text=rich"…"` reads Markdown's marks: see `Label`, and `Document` for a whole page of Markdown.
- Where they are in the box, `horizontal_alignment=` and `vertical_alignment=` say.
