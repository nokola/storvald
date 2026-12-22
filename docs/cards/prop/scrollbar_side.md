The side of a box where its scroll bar is: `top` or `bottom` for the one that goes sideways, `left` or `right` for the one that goes down. Without it: at the bottom and at the right, and at the top of a `Tabs`.

```gogo
Scroll strip width=200, height=60, allow=horizontal, scrollbar_side=top {
    Row spacing=8 {
        Label text="a strip that is wider than its box"
    }
}
```

`bars=` says when the bar shows.
