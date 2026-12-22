How many columns a box in a `Grid` takes, from its own to the right.

```gogo
Grid cols=[60, fill, 60] {
    row height=24 {
        Rectangle a color=teal
        Rectangle b color=purple
        Rectangle c color=orange
    }
    row height=30 {
        Rectangle wide color=accent, col_span=3
    }
}
```

Boxes in a Grid never lie over each other. For one over the whole Grid, put both into a `Layers`.
