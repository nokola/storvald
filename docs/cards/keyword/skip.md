A cell of a `Grid` with nothing in it. Write it for a hole, and where a box of the row above reaches down with `row_span=`.

```gogo
Grid cols=[60, 60] {
    row {
        Rectangle a color=red, height=24
        Rectangle tall color=blue, row_span=2
    }
    row {
        Rectangle b color=green, height=24
        skip                    // `tall` reaches down to here
    }
}
```
