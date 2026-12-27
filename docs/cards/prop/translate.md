<!-- also: property translate.x, property translate.y, property translate.z -->
How far from its place a box is drawn: `translate.x` to the right, `translate.y` down. The boxes beside it stay.

```gogo
anim slidein {
    card.translate.x from=-60, to=0, duration=0.3, easing=cubic_out
}
Panel card background=panel, padding=10, on:show=play(slidein) {
    Label cardText text="hi", font_size=15
}
```

An `anim` moves it, a `when` keeps it moved for as long as it holds.

In an anim, `translate.z` brings the box toward you, in epx: nearer is larger, and further from the middle of what the camera sees. Under zero it goes away. The camera is the one of [`rotate.x` and `rotate.y`](rotate.md): in front of the box's middle, and in a `page_transition` in front of the page's middle.
