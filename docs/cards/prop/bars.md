When the scroll bar of a `Scroll` (or a `List`) shows. `auto` (default): it lies over the content and takes no room, fades in while the mouse is over the box or the box scrolls, and fades out after. `never`: hidden; the axis still pans — the handheld look. `reserve`: comes and goes as `auto` does, beside the content, in room that is held for it at all times. `always`: in that room, and always there.

```gogo
Scroll page height=120, bars=never {
    Column spacing=8 {
        Label text="glides with no bar"
    }
}
```

`bars=` never picks WHICH axes scroll — that is `allow=` or the sizing triad on a `Scroll`, `layout` on a `List` (`List picker bars=never { ... }` is about the List's own bar). On a non-scrolling axis it is inert.

Per-axis bar policy (auto vertical, hidden horizontal) is the one thing the word can't say.
