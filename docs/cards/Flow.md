Puts boxes side by side, and goes on in the next row when one is full, as words do. `spacing=` is the room between them, both ways.

```gogo
Flow spacing=6 {
    Button tag1 text="red"
    Button tag2 text="green"
    Button tag3 text="blue"    // in the next row, when this one is full
}
```

With `orientation=vertical` they go down, then on in the next column.
