At a press, or another event: changes the page to an `arrangement`. `go(base)` goes back. A `transition` says how long it takes.

```gogo
arrangement expanded
transition any -> expanded duration=0.2, easing=cubic_out
when expanded {
    bar.height = 90
}
Layers stage width=220, height=160 {
    Rectangle bar color=accent, width=200, height=50, halign=center,
        valign=top
    Button openButton text="Open", min_width=88, halign=center,
        valign=bottom, on:activate=go(expanded)
}
```

For there and back with one button take `toggle(name)`. From code it is `Runtime::go`. In a widget that has arrangements of its own, it changes the widget that the box is in.
