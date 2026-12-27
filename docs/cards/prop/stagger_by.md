On an `each` of an `anim`, and on a `page_transition`: how many seconds later each box starts than the one before it.

```gogo
style MenuItem min_height=32
anim cascade {
    each .MenuItem stagger_by=0.1 {
        group duration_each=0.2 {
            translate.y from=24, to=0, easing=back_out
            and opacity from=0,  to=1
        }
    }
}
Column menu spacing=6, on:show=play(cascade) {
    Button aButton .MenuItem text="New"
    Button bButton .MenuItem text="Open"
    Button cButton .MenuItem text="Save"
}
```

Give the steps a `from=`: the boxes that wait then show it, and not how they look at rest.
