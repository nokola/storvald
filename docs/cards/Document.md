Shows a long text: a help page, a Markdown file, a log, an AI's reply that grows. Only what is in view is laid out, so a file of megabytes shows at once.

```gogo
Document notes width=fill, height=fill, padding=12, text=rich"""
        # Changes

        - **Faster**: a large file opens at once.
        - Words can be [a link](https://example.com).

        ```sh
        cargo run --release
        ```
    """
```

- **It scrolls itself**: never put it in a `Scroll`. With `height=hug` and `max_height=` it is as high as its words up to there, then scrolls. Boxes written in its `{ }` stand above its text and scroll with it.
- **Its text** stands on its line: `text=rich"""…"""` is Markdown, `text="…"` plain text. A text of many pages is easier to edit in a `.md` file.
- **Text from code** takes its place: `set_markdown`, `set_text` for plain text, `append_markdown` for words at the end. `text_reader` and `set_read_text` read a long file on another thread.
- **The person** selects its words with the mouse or a held finger, and copies them. The arrows, Page Up, Page Down, Home and End scroll it. A press on a link of its own text goes to `on:run_activate=`, then a web address opens in the browser. A link on the line that opens a block of code, after its language, makes the whole block that link. A link in a Label that stands in it is the Label's: its `Run` hears the press, `on:activate=`. With `on:task_toggle=` a task (`- [ ] buy milk`) can be ticked, and `TaskToggle::write_into` writes the tick into the text.
- **Code** reads what is selected with `selected_source` or `selected_words`, and hears of it with `on:select=`. `select_places` selects a place and scrolls to it, `highlight_places` marks many. `find_words` gives them every place that shows some words: a find bar.
- **A long line** of plain text or code goes on past the edge, and the text scrolls sideways. `wrap=true` folds it. Markdown always folds.
- **Buttons beside code**: `template CodeBlock for_type=sh { … }` holds the boxes that each block of shell commands shows, and one with no `for_type=` those of every other block. `CodeLines` in it is where the code's lines go. A handler in it gets the block: `Handler::CopyCode(code)` has `code.text` and `code.language`.
- **Your own bullet**: `template Bullet for_type=worked { … }` shows its boxes, such as a green dot, in place of the bullet of each item that starts `- [worked]`. Code writes that name as `Bullet::Worked`. `width=72` on its line makes room for a wide one.
- **Its look**: `text_theme=` for the parts of a Markdown text, `selection_color=`, `highlight_color=`, `bars=`.
- **As a code editor**: `editable=true`, to type in it with many carets and undo, `line_numbers=true`, `caret_line_color=`, `scroll_past_end=true`. `on:edit=` hears each change, `on:change=` that the keyboard left a changed text. `source_of` reads the text; `edit_text`, `undo` and `redo` change it from code.
