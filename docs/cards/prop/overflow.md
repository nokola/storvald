Where the tools of a `Toolbar` go when they don't fit. `more`: into a list behind a "…" button at its end. `wrap`: into a second line.

```gogo
Toolbar tools width=160, height=32, spacing=4, overflow=more {
    template More text="…"
    Button pen text="Pen"
    Button pencil text="Pencil"
    Button eraser text="Eraser"
}
```

With `more`, a `template More` says how the "…" button looks. The tools in the list are the same ones, with their state.
