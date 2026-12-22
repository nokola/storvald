How many rows a box in a `Grid` takes, from its own down. In the rows below, write `skip` for the cells it covers.

```gogo
Grid cols=[60, fill] {
    row height=24 {
        Rectangle side color=teal, row_span=2
        Rectangle top  color=purple
    }
    row height=24 {
        skip
        Rectangle bottom color=orange
    }
}
```
