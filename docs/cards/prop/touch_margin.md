<!-- also: property touch_margin_left, property touch_margin_top, property touch_margin_right, property touch_margin_bottom -->
Lets a box that takes input take the mouse and a finger past its rectangle. Two buttons with room between them then leave no place where a mouse that crosses them is over neither.

```gogo
Button newGame text="New Game", height=52, touch_margin=7
```

- `touch_margin=7`: 7 past the box's rectangle on every side. A side has a word of its own, which wins over `touch_margin=`: `touch_margin_left=`, `touch_margin_top=`, `touch_margin_right=`, `touch_margin_bottom=`.
- What the box draws, its size and its place in the layout stay as they are. The margin is where a hover, a press and a press's lift count as on the box.
- Two margins that hold one place: the box whose rectangle is nearer takes it, and the one drawn later when both are as near.
- A margin never takes a place another control draws on beside it, and a control drawn over a margin takes what it draws on. A margin does take its place from what its box sits on: the list a row is in, a surface a button floats over.
- A parent that clips (`clip_contents=true`, a `Scroll`, a `List`) cuts a margin where it cuts the picture.
- A `when` can write it (`when hovered touch_margin=20` makes a button hard to leave), and so can code (`prop::TOUCH_MARGIN`).
- On a box that takes input alone, and 0 or more (G0090).
