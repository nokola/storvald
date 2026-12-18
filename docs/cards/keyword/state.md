In a widget: declares the widget's OWN states — what they mean is up to
the code, which raises and lowers them (`Runtime::set_custom`).

```gogo partial
widget Fader $value=0, $min=0, $max=100 {
    behavior slider by $value in $min..$max
    state clipping              // code: rt.set_custom(&page, fader, "clipping", true)
    ...
}

Fader vol { when clipping opacity=0.85 }   // styled like any state
```

Built-in names (`hovered`, `held`, ...) are reserved — opting into those is
`state_builtin`. Priority when several states hold: custom states sit between
`held` and `disabled`; among themselves a `when` on the instance beats
one a style or the widget's own body carries, and of two written in the
same place the later one wins.

At TOP level, `state` is the retired pose directive — declare an
`arrangement` instead.
