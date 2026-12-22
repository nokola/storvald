Picks a number with a drag. `min=` and `max=` are its ends, `value=` is where it starts. With `step=` it takes only the numbers of those steps.

```gogo
style Scrubby { when held scale=1.02 }
Slider sizeSlider .Scrubby min=1, max=300, value=80, width=fill,
    on:change=sizeChanged
// in code: Handler::SizeChanged(80.0)
```

- **`on:change=`** comes once, when it is let go at another number. **`on:edit=`** comes at every step of the drag.
- The arrow keys move it one step, and each is a `change`.
- `when held` is how it looks during the drag.
- `on:press=` and `on:release=` hear the drag start and end.
