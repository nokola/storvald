<!-- also: property reveal_x, property reveal_y -->
How much of a box shows, from 0 to 1, for one that slides open. `reveal_y=0` takes no height, `1` all of it, and `reveal_x=` is for its width. What is beside the box moves with it.

```gogo
arrangement open
transition duration=0.2, easing=cubic_out
when open {
    hello.reveal_y = 1
    hello.opacity = 1
}
Panel box padding=8 {
    Column {
        Button more text="v", 50x50, on:activate=toggle(open)
        Label hello text="Hello, Gogo", reveal_y=0, opacity=0
    }
}
```

- With a `transition` it slides. `opacity=` beside it fades it too.
- The box keeps its size: only a part of it shows. What does not show takes no press.
- In a `Layers` it opens from the side that `halign=` or `valign=` names: with `valign=bottom` a sheet comes in from the bottom.
- `visibility=gone` hides a box at once.
