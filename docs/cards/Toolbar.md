A row of tools, as over a text editor or a painting: buttons, a switch,
a few choices, a line between groups.

```
View page {
    Toolbar tools width=fill, spacing=4, padding=4, background=#2C2F38 {
        Button cut text="Cut"
        Button copy text="Copy"
        Rectangle line width=1, height=20, color=#5A5F6B
        Button bold text="Bold", toggle=true
    }
}
```

- It lays its tools out side by side, as a `Row` does, each in the
  middle of its height, and takes a Row's words.
- The keyboard takes it as one stop: Tab goes in at the tool used last
  there and the next Tab leaves it. Left and Right go from tool to tool,
  Home and End to the first and the last; a tool that is off is passed.
- It draws nothing of its own: its looks are its words.
