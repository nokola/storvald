`true`: a `page_transition` moves the box by itself, as one item. `each page_item` in a slot says how.

```gogo
page_transition rows order=top_down, stagger_by=0.05 {
    forward_enter {
        each page_item {
            translate.y from=24, to=0, duration=0.3, easing=cubic_out
            and opacity from=0, to=1, duration=0.2
        }
    }
    forward_exit { }
    back_exit { }
    back_enter { }
}

View page page_transition=rows {
    Column spacing=8 {
        Label title page_item=true, text="Notes"
        Label first page_item=true, text="Milk"
        Label second page_item=true, text="Bread"
    }
}
```

Only the items on screen move. A page with no `page_item` is one item: its `View`. An item inside another does not build.
