<!-- also: line backdrop -->
What this page is made of, beside its `View`: the signals it sends, and a page that stands still behind it. Without either, a file needs no `page` block.

```gogo
page {
    backdrop
    signal picked
    View menuPage {
        Button start text="Start", halign=center, valign=center,
            on:activate=StartPressed
    }
}
```

- `signal` names what the page tells the page that shows it. The `ChildPage` line that shows it hears it: `on:picked=…`. The page's code raises it: `host.emit(Signal::Picked)`.
- `backdrop` draws the page over the program's backdrop page, which stays still while this one slides. `backdrop in=stage` shows it in the box `stage` alone.
