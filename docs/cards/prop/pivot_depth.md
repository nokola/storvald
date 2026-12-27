On a `page_transition`: how far behind the page the point is that its items turn about, in widths of the page, from 0 to 10. 0 when not written: the point is on the page.

```gogo
page_transition cube pivot_page=0.5x0.5, pivot_depth=0.5, back_side=hidden {
    forward_enter { rotate.y from=-90, to=0, duration=0.5, easing=cubic_in_out }
    forward_exit { rotate.y to=90, duration=0.5, easing=cubic_in_out }
    back_exit { rotate.y to=-90, duration=0.5, easing=cubic_in_out }
    back_enter { rotate.y from=90, to=0, duration=0.5, easing=cubic_in_out }
}

View page page_transition=cube {
    Label title text="Settings"
}
```

- With `pivot_page=0.5x0.5`, `pivot_depth=0.5` turns two pages as two faces of one cube: one turns away to the side as the other comes round.
- Write [`back_side=hidden`](back_side.md) with it: a cube's side face shows its back to a camera in front of the cube.
- It goes with [`pivot_page=`](pivot_page.md), [`pivot_item=`](pivot_item.md), and with no word for the point, when each item turns about its own `pivot=`.
