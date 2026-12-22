In a `when`: moves the box to another place of the page, which a `seat` line keeps for it. `home` is where its own line is. For a pane that is beside the page on a wide screen and under it on a narrow one.

```gogo
when screen.landscape {
    tools.seat = side
}

View page {
    Row width=fill, height=fill {
        seat side
        Column width=fill {
            Label title text="Paint"
            Panel tools padding=8, background=panel {
                Label pens text="Pens"
            }
        }
    }
}
```

A `seat` with nothing in it takes no room. One box fits in it at a time.
