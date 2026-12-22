One of the answers in a `choice` or a `DropDown`. To pick one lets go of the others.

```gogo
Column sizePick spacing=4 {
    choice size value=medium {
        Radio small  text="Small"
        Radio medium text="Medium"
        Radio large  text="Large"
    }
}
// in code: Handler::Size(Size::Large)
```

- The `choice` hears the pick, not the Radio: `Handler::Size(Size::Large)`, by the names of both.
- `when selected` is how the picked one looks.
