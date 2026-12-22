A name for another way that the page can be: a drawer open, a toolbar large. `when <name>` at the top of the file says what is different then, by box and property.

```gogo
arrangement expanded
transition any -> expanded duration=0.2, easing=cubic_out
when expanded {
    bar.height = 90
}
Layers stage width=220, height=160 {
    Rectangle bar color=accent, width=200, height=50, halign=center,
        valign=top
    Button dotsButton text="⋯", halign=center, valign=bottom,
        on:activate=toggle(expanded)
}
```

- **To change to it**: `go(name)` at a press, `toggle(name)` for there and back, `Runtime::go` from code. `base` is the page as it is written.
- **A `transition`** says how long the change takes. Without one it happens at once.
- **What can change**: the size of any box, the margins, `halign=` and `valign=` of a box in a `Layers` or a `View`, and where a box is (`seat`). `min_width=` holds in it too.

In a widget, each one placed has its own. A tap on the left drawer opens the left one alone. From code: `Runtime::go_in`.

```gogo
widget Drawer {
    arrangement open
    transition any -> open duration=0.2, easing=cubic_out
    when open { tray.height = 60 }
    Column box width=120 {
        Button handle text="more", on:activate=toggle(open)
        Rectangle tray color=accent, width=fill, height=10
    }
}
Row drawers spacing=12, halign=center, valign=top {
    Drawer left
    Drawer right
}
```
