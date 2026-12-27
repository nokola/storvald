On a `page_transition`: the point of its own box that each item turns about with `rotate.x` and `rotate.y`, whatever the box's `pivot=` says. `0.5x1` is the middle of the bottom edge, `0x0.5` the middle of the left edge. Each item then turns as a piece of its own.

```gogo
page_transition domino pivot_item=0.5x1, order=top_down, stagger_by=0.046 {
    forward_enter {
        each page_item {
            rotate.x from=90, to=0, duration=0.88, easing=elastic_out
            and opacity from=0, to=1, duration=0.03
        }
    }
    forward_exit {
        each page_item {
            rotate.x to=90, duration=0.36, easing=cubic_in
        }
    }
    back_exit { }
    back_enter { }
}

View page page_transition=domino {
    Column spacing=8 {
        Label first page_item=true, text="Milk"
        Label second page_item=true, text="Bread"
    }
}
```

- A block takes `pivot_item=` or [`pivot_page=`](pivot_page.md), not both.
- One camera, in front of the page's middle, still sees every item.
- With [`every_other_item=mirrored`](every_other_item.md) the point is on the other side for every second item.
