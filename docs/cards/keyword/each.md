In an `anim`: one movement for many boxes. `each .Chip` is every box with that style, in the order of the file. `stagger_by=` is how much later each one starts than the one before it.

```gogo
style Chip min_height=28
anim wave {
    each .Chip stagger_by=0.08 {
        group duration_each=0.2 {
            translate.y from=16, to=0, easing=back_out
            and opacity from=0,  to=1
        }
    }
}
Row spacing=6, on:show=play(wave) {
    Button aButton .Chip text="one"
    Button bButton .Chip text="two"
    Button cButton .Chip text="three"
}
```

The lines in it name no box: `each` did. Write an `each` with `stagger_by=` as the last step. How long it takes depends on how many boxes there are, so nothing can follow it.
