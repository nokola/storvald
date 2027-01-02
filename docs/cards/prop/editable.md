With `editable=true` a `Document`'s text can be typed in, with the keys of a code editor: many carets, undo, lines moved with Alt and the arrows. Without it, the text can be read, selected and copied.

```gogo
Document code width=fill, height=fill, editable=true, line_numbers=true,
    on:edit=TextTyped, on:change=TextLeft, text="lives = 3\nspeed = 12"
```

`on:edit=` hears each change, `on:change=` that the keyboard left a text that changed. The code reads the text with `source_of`. For a name or a message, take an `Input`.
