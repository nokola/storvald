When the person zooms over a box: Ctrl and the wheel, two fingers on a touchpad, or Ctrl+0 for its own size. Nothing has changed yet: the code writes the box's `zoom=`.

```gogo
Scroll page width=240, height=160, on:zoom=PageZoomed {
    Label words text="Hold Ctrl and turn the wheel", wrap=true
}
```

The event has the zoom to take: `EventKind::Zoom { to, by, at }`. The innermost box with this line hears it.
