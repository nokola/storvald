Which way a `Flow` goes. `horizontal`, the default: side by side, then on in the next row. `vertical`: down, then on in the next column.

```gogo
Flow chips orientation=horizontal, spacing=6, width=200 {
    Button aButton text="red"
    Button bButton text="green"
    Button cButton text="blue"
    Button dButton text="wraps"
}
```
