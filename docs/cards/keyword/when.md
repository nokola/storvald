What is different while something is so. It ends by itself.

```gogo
style ToolButton {
    when held background=alpha(white, 0.13), scale=0.97
}
arrangement expanded
when expanded {
    bar.height = 90     // the box's name, then what changes
}
Layers stage width=220, height=160 {
    Rectangle bar color=teal, width=200, height=50, halign=center,
        valign=top
    Button goButton .ToolButton text="expand", min_height=36,
        halign=center, valign=bottom, on:activate=go(expanded)
}
```

- **In a style or a box**, it is about that box: `held`, `hovered`, `focused`, `disabled`, `selected`.
- **At the top of a file** you write the box's name too (`bar.height = 90`), and it is about an `arrangement` (`when expanded`), or the screen (`when screen.landscape`, `when screen.landscapeSmall`).
- **Two at once**: `when expanded screen.landscapeSmall`, the arrangement first, or `when screen.landscape screen.lotsOfSpace`, the orientation first.

`transition` says how long the change takes.
