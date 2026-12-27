On a `page_transition`: the longest the last item waits, in seconds. With many items the gap between two shrinks, so a long list is not slower than a short one.

```gogo
page_transition rows stagger_by=0.05, stagger_max_total=0.3 {
    forward_enter {
        each page_item { opacity from=0, to=1, duration=0.2 }
    }
    forward_exit { }
    back_exit { }
    back_enter { }
}

View page page_transition=rows {
    Column spacing=8 {
        Label first page_item=true, text="Milk"
        Label second page_item=true, text="Bread"
    }
}
```

Three items wait 0, 0.05 and 0.1 seconds. Twenty would wait up to 0.95: with `stagger_max_total=0.3` the last one waits 0.3.
