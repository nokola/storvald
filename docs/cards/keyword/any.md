In a `transition`: every state. `any -> held` is for each way into `held`, `held -> any` for each way out of it. A `transition` with no arrow is for every change.

```gogo
style Springy min_width=88, min_height=36 {
    transition any -> held duration=0.05, easing=cubic_out
    transition held -> any duration=0.3,  easing=back_out
    when held scale=0.94
}
Button pushButton .Springy text="Push"
```

Where more than one fits, the most exact counts: `hovered -> held` before `any -> held`, that before `held -> any`, and the one with no arrow last.
