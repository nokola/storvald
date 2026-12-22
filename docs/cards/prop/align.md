Where a `Popup` is along the side it opens on: `start`, `center` or `end`. Without it: `center`.

```gogo
View page {
    Button more {
        Label text="More"
        Popup hint side=top, align=end {
            Label text="More choices"
        }
    }
}
```

- On `side=top` and `side=bottom`, `start` puts the left edges in line, `end` the right ones.
- On `side=left` and `side=right`, `start` puts the top edges in line, `end` the bottom ones.
