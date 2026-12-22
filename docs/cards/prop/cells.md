How wide the cells of a `Tiles` are. `lattice`, the default: all alike, in columns that line up. `natural`: each as wide as what is in it, and a row goes on in the next one where no more fits, as words do.

```gogo
Tiles tags cols=4, cells=natural, spacing=6, width=220 {
    Label art text="art", padding=6
    Label music text="music for games", padding=6
    Label code text="code", padding=6
}
```
