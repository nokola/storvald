How long a change takes, and how it moves. `any -> held` is for the way there, `held -> any` for the way back. In a style or a box it is about that box's states, at the top of a file about an `arrangement`.

```gogo
style ToolButton {
    transition any -> held duration=0.05, easing=cubic_out
    transition held -> any duration=0.2,  easing=cubic_out
    when held background=alpha(white, 0.13)
}
arrangement expanded
transition base -> expanded duration=0.25, easing=expo_out
Button toolButton .ToolButton text="press me", min_height=36,
    on:activate=go(expanded)
```

`anim=` plays an anim at that change. It needs no `when`:

```gogo
anim nudge { self.scale to=0.95, duration=0.1, autoreverse=true }
Button saveButton text="Save" {
    transition any -> held anim=nudge
}
```
