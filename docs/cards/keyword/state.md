In a widget: a state of its own, such as `clipping`. Code turns it on and off (`Runtime::set_custom`), and `when clipping` is how the widget looks then.

```gogo partial
widget Fader $value=0, $min=0, $max=100 {
    behavior slider by $value in $min..$max
    state clipping   // code: rt.set_custom(&page, fader, "clipping", true)
    ...
}

Fader vol { when clipping opacity=0.85 }
```

The states that gogo keeps itself, such as `hovered`, are on the `state_builtin` line. A state of your own counts more than `held` and less than `disabled`.
