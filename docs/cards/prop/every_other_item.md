On a `page_transition`: `every_other_item=mirrored` plays each slot as its mirror image, left to right, for the second item, the fourth and so on. The items are counted in the block's `order=`.

```gogo
page_transition zipper pivot_page=0x0.5, every_other_item=mirrored, order=top_down, stagger_by=0.036 {
    forward_enter {
        each page_item {
            rotate.y from=-46, to=0, duration=0.54, easing=expo_out
            and opacity from=0, to=1, duration=0.1
        }
    }
    forward_exit {
        each page_item {
            rotate.y to=80, duration=0.3, easing=expo_in
        }
    }
    back_exit { }
    back_enter { }
}

View page page_transition=zipper {
    Column spacing=8 {
        Label first page_item=true, text="Milk"
        Label second page_item=true, text="Bread"
        Label third page_item=true, text="Eggs"
    }
}
```

"Milk" and "Eggs" swing on the page's left edge, "Bread" on its right edge and the other way.

- For a mirrored item `rotate.y`, `rotate` and `translate.x` go the other way.
- The point of [`pivot_page=`](pivot_page.md) or [`pivot_item=`](pivot_item.md) is as far from the right edge as it is written from the left. A box's own `pivot=` stays as it is.
- The same word makes rows slide in from the left and from the right in turns: `translate.x from=-60, to=0`.
