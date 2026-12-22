With `wrap=true` a text that is too long for its box goes on in the next line. Without it, a Label is one line, as wide as its words.

```gogo
Label help text="Hold Ctrl and turn the wheel to zoom the page.", width=160,
    wrap=true
```

It needs a width to fold at: `width=`, `max_width=`, or `width=fill` in a box that has one. To cut a long text in place of folding it, write `clip_text=end`.
