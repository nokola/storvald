The page as it is written, with no arrangement on. `go(base)` goes back to it, and so does the second press of a `toggle(name)`.

```gogo
arrangement expanded
transition base -> expanded duration=0.25, easing=cubic_out
transition expanded -> base duration=0.15, easing=cubic_out
when expanded {
    bar.height = 120
}
Layers stage width=220, height=160 {
    Rectangle bar color=accent, width=200, height=50, halign=center,
        valign=top
    Button moreButton text="More", min_width=88, halign=center,
        valign=bottom, on:activate=toggle(expanded)
}
```

In a `transition`, `base -> expanded` is for the way there. The way back takes the same time, unless `expanded -> base` says another.
