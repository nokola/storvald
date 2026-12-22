Gone, with the Godot addon. `behavior` says what a drag does to a widget now.

```gogo partial
widget Knob $value=0, $min=0, $max=1 {
    behavior slider by $value in $min..$max   // or one of your own
    ...
}
```

A widget that hears the mouse in its own Rust has a `code` line, and `on:pointer=` on a box in it.
