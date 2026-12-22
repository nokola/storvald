A switch, on or off. `value=1` starts it on.

```gogo
Toggle mute value=1, on:change=OnMuteChange
```

- **`on:change=`** comes once the switch rests on its other side: `Handler::OnMuteChange(bool)`. Without an `on:` line the handler has its name: `Toggle mute` gives `Handler::Mute(bool)`.
- **`when selected`** is how it looks while on. It follows the knob during a drag too; `change` waits until the knob is let go.
- Code turns it with `Runtime::set_value`.
- `wrap=true` lets its words go on in the next line.

```gogo
style DimWhenOff for=Toggle {
    when selected opacity=1
    when disabled opacity=0.3
}
Toggle wifi .DimWhenOff opacity=0.7
```

A tap moves the knob over in 0.12 seconds. A `transition` says how long it takes, `duration=0` makes it jump:

```gogo
Toggle slowSwitch text="Slow" {
    transition duration=0.3, easing=cubic_out
}
```

The switch and the knob keep their look. For another one, write a widget with `behavior toggle`, and in it a `slot track` with a `slot thumb`.
