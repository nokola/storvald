<!-- also: property text_theme, part h1, part h2, part h3, part h4, part h5, part h6, part code, part link, part quote, part code_block, part quote_bar, part rule, part list, part picture, part table, part task -->
The looks of a rich text's parts, written once: its headings (`h1` to `h6`), `code`, `link`, `quote`, list bullets and tasks' boxes (`task`), and on a Document its blocks of code (`code_block`), quote bars, rules, list indents, pictures and tables. A part it writes nothing for keeps gogo's look, made from the text's own size and color. A page picks one with `theme { text_theme = Reader }`, a box with `theme text_theme=Reader`, a Label or a Document with `text_theme=Reader`; the nearest pick wins.

```gogo
text_theme Reader spacing=12 {
    h1 font_size=28
    link font_color=#2060FF, underline=false
    code_block background=#F2F2F2, corner_radius=6, padding=10
}

text_theme Night extends=Reader {
    h1 font_color=#FFD27A
}

theme {
    text_theme = Reader
}

theme dark {
    text_theme = Night
}

View notesPage {
    Document notes width=fill, height=fill
}
```

`extends=` starts from another text theme's words. `theme dark { text_theme = Night }` gives the dark variant its own; a text theme is never named like a variant (G6007).
