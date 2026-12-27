On a `page_transition`: the point of the page that its items turn about with `rotate.x` and `rotate.y`. `0x0.5` is the page's left edge, `0.5x0` its top edge. Without it each item turns about its own `pivot=`.

```gogo
page_transition feather pivot_page=0x0.5, stagger_by=0.04 {
    forward_enter {
        each page_item {
            rotate.y from=-48, to=0, duration=0.5, easing=expo_out
            and opacity from=0, to=1, duration=0.1
        }
    }
    forward_exit {
        each page_item {
            rotate.y to=80, duration=0.28, easing=expo_in
        }
    }
    back_exit { }
    back_enter { }
}

View page page_transition=feather {
    Column spacing=8 {
        Label first page_item=true, text="Milk"
        Label second page_item=true, text="Bread"
    }
}
```

The items of a page are seen by one camera, in front of the page's middle, so they turn as one page does.

For a hinge on each item's own box, write [`pivot_item=`](pivot_item.md) in its place.
