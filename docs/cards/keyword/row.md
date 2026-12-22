One row of a `Grid`. Its boxes go into the columns of `cols=`, from left to right. `height=` is how high the row is.

```gogo
Grid cols=[hug, fill] {
    row height=30 { Label k text="Name", font_size=14; Input v }
    row { skip; Label hint text="left track empty", font_size=12 }
}
```
