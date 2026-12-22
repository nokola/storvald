Radios of which one is picked. Put them into rows and columns as you like: all in the `choice` are one group.

```gogo
Column pickHost spacing=4 {
    choice size value=medium {
        Row {
            Column { Radio small text="Small"; Radio medium text="Medium" }
            Column { Radio large text="Large" }
        }
    }
}
// in code: Handler::Size(Size::Large)
```

`value=` is the one picked at first. The code hears the pick by the names of both: `Handler::Size(Size::Large)`.
