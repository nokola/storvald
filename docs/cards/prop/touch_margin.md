<!-- also: property touch_margin_left, property touch_margin_top, property touch_margin_right, property touch_margin_bottom -->
How far around a control a press still hits it. Give it to two buttons with room between them, and the mouse is over one or the other all the way.

```gogo
Button newGame text="New Game", height=52, touch_margin=7
```

- `touch_margin=7` is for all sides, `touch_margin_left=` and its three sisters are for one.
- What the control looks like and where it is stay as they are.
- Where two of them meet, the control that is nearer takes the press.
- It never takes a press from another control, only from what the control lies on.
- What a `Scroll`, a `List` or `clip_contents=true` cuts is cut from it too.
- A `when` can write it: `when hovered touch_margin=20` makes a button hard to leave.
