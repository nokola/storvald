<!-- also: property text_theme, part h1, part h2, part h3, part h4, part h5, part h6, part code, part link, part quote, part code_block, part quote_bar, part rule, part list, part picture, part table, part task -->
How the parts of a Markdown text look, written once: the headings (`h1` to `h6`), `code`, `link`, `quote`, the items of a `list`, each `task`. A Document also has `code_block`, `quote_bar`, `rule`, `picture` and `table`. A part it does not name keeps gogo's look.

```gogo
text_theme Reader spacing=12 {
    h1 font_size=28
    link font_color=#2060FF, underline=false
    code_block background=#F2F2F2, corner_radius=6, padding=10, font_size=13
}

text_theme Night .Reader {
    h1 font_color=#FFD27A
}

theme {
    text_theme = Reader
}

theme dark {
    text_theme = Night
}

View notesPage {
    Document notes width=fill, height=fill, text=rich"""
            # Changes
            Read [what is new](https://example.com).

            ```sh
            cargo run
            ```
        """
}
```

- **To use it**: `text_theme=Reader` on a Label or a Document, `theme text_theme=Reader` in a box for all texts in it, or `theme { text_theme = Reader }` for the page. The nearest one counts.
- **`text_theme Night .Reader`** starts from Reader: it has Reader's words, and its own count more.
- **For a dark page**: `theme dark { text_theme = Night }`. Give it another name than the variant's.
