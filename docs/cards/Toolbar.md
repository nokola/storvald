A row of tools, as over a text editor or a painting: buttons, a switch,
a few choices, a line between groups.

```gogo
View page {
    Toolbar tools width=fill, spacing=4, padding=4, background=#2C2F38, overflow=more {
        template More text="…", padding=4
        Button cut text="Cut"
        Button copy text="Copy"
        Rectangle line width=1, height=20, color=#5A5F6B
        Button bold text="Bold", toggle=true
    }
}
```

- It lays its tools out side by side, as a `Row` does, each in the
  middle of its height, and takes a Row's words. A large title beside
  small buttons: `valign=baseline` on each puts their letters on one line.
- The keyboard takes it as one stop: Tab goes in at the tool used last
  there and the next Tab leaves it. Left and Right go from tool to tool,
  Home and End to the first and the last; a tool that is off is passed.
- `overflow=` says where the tools that do not fit its width go, on
  every Toolbar: `more` keeps them in a list a "…" button at its end
  opens, `wrap` puts them on a new line. With `more`, the line `template
  More` in its body says how that button looks, as a Button's words.
  The list lies on the Toolbar's own plate (`background=`, border,
  corners, paddings, `spacing=`), from its line, a style, a `when` or
  code. With no `background=` the page shows between the list's tools.
- A tool takes a press up and down the whole Toolbar.
- It draws nothing of its own: its looks are its words.
