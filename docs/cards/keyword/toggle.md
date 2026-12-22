At a press, or another event: changes the page to an `arrangement`, and back at the next press.

```gogo
arrangement expanded
transition duration=0.2, easing=cubic_out
when expanded {
    bar.height = 120
    moreButton.rotate = 180   // the arrow points up
}
Layers stage width=240, height=200 {
    Rectangle bar color=accent, width=200, height=50, halign=center,
        valign=top
    Button moreButton text="v", min_width=88, halign=center,
        valign=bottom, on:activate=toggle(expanded)
}
```

Let the arrangement's `when` say how the button looks. A `toggle=true` on the button is a second thing that is on or off, and the two could come to differ.
