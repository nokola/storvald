Which side of its box a scroll bar lies at. `top` and `bottom` place the bar that goes sideways, `left` and `right` the one that goes down. With no word: at the bottom and at the right, and at the top of a `Tabs`.

```gogo
Scroll strip width=200, height=60, allow=horizontal, scrollbar_side=top {
    Row spacing=8 {
        Label text="a strip that is wider than its box"
    }
}
```

A side the box never has a bar at is an error: `top` on a `Tree`, which scrolls down only. `bars=` says when the bar shows.
