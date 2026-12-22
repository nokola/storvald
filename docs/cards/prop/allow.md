Which ways a `Scroll` goes: `vertical`, `horizontal` or `both`. Without it, down.

```gogo
Scroll page height=120, allow=vertical, bars=never {
    Column spacing=8 {
        Label text="row one"
        Label text="row two"
    }
}
```

- The way it does not go, what is in it is as wide as the `Scroll`: a text with `wrap=true` goes on in the next line there.
- A way that it goes needs a size: a number, `fill`, or `hug` with a limit (`width=hug, max_width=300`). With `hug` alone all of it shows, and nothing is left to scroll.
- A `List` goes the way its `layout` says: `layout Row` sideways.
