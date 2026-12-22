When the scroll bar of a `Scroll`, a `List` or a `Document` shows. It scrolls with each of them.

```gogo
Scroll page height=120, bars=never {
    Column spacing=8 {
        Label text="glides with no bar"
    }
}
```

- **`auto`**, the default: over the content, while the mouse is on the box or it scrolls.
- **`reserve`**: comes and goes in the same way, beside the content, in room that is always kept for it.
- **`always`**: always there, in that room.
- **`never`**: not at all, as on a phone.

`bars=` is for both ways at once. Which way a box scrolls, `allow=` says.
