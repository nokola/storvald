`toggle=true`: a press turns the Button on, the next one off. `when selected` is how it looks while on, and `on:change=` hears each turn.

```gogo
Button paintButton text="Paint", toggle=true, min_height=36 {
    when selected background=accent
}
```

For one button of several that is on, take Radios in a `choice`.
