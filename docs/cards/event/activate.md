When a box is pressed: a click, a tap, or Enter and Space while it has the keyboard. The press counts when it lifts on the box.

```gogo
Button save text="Save", on:activate=SavePressed
```

The code hears `Handler::SavePressed`. In a row of a List, a Tree or a `repeat` it comes with the row's key.

In place of a handler it takes something gogo does itself: `play(anim)`, `go(arrangement)`, `toggle(arrangement)`, and in a widget `emit(signal)`.

A Button with no `on:` line is heard by its own name: `Handler::Save`.
