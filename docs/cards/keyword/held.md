While the mouse or a finger is down on the box. `when held` is how it looks then.

```gogo
style Pressy min_width=88, min_height=36 {
    transition any -> held duration=0.05, easing=cubic_out
    transition held -> any duration=0.2,  easing=cubic_out
    when held background=alpha(white, 0.13), scale=0.97
}
Button tryButton .Pressy text="Press me"
```

It is for what can be pressed: a Button and its like, a Slider and a Toggle during their drag, a row of a List, and a widget with `state_builtin held`. For a look that stays take `selected`.
