A long text that code writes, shown a block at a time: a Markdown file, a log, an AI's reply that grows a few words at a time. Only the blocks near its view are laid out, so a file of megabytes shows its first lines at the next frame. Code writes its text with `set_markdown`, `set_text` (a block a line) or `append_markdown` (words added to the end); its text theme gives each part its look. A long file is read into blocks on another thread: `text_reader` gives what that thread needs, and `set_read_text` shows what it read.

```
Document notes width=fill, height=fill, padding=12, on:run_activate=linkPressed {
    Label title text="Changes", font_size=24
}
```

It scrolls itself, as a List does: never put it in a `Scroll`. Nodes written inside it stack above its text and scroll with it. The reader selects its words with the mouse (a drag, a double or triple click) or a held finger, and copies them with Ctrl+C; code reads the selection with `selected_source` (as written) and `selected_words` (as copied), hears each change of it with `on:select=`, reads where a click put it with `selection_start`, and selects a part of the text and brings it into view with `select_places`. A press on a link reaches `on:run_activate=` first, then TurboDot opens its address if it is a web page's or a mail's; the mouse shows the system's hand over a link's words. A task (`- [ ] buy milk`) shows as a `Check`; with `on:task_toggle=` the reader ticks it with a tap on the Check or on the task's words, and code writes the tick into its text (`TaskToggle::write_into`). `selection_color=` paints the highlight; `bars=` takes a Scroll's words; `line_numbers=true` shows each line of a plain text with its number at its left, a code view's margin.
