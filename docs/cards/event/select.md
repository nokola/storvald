When other words of a `Document` are selected, or its caret is somewhere else.

```gogo
Document code width=fill, height=fill, on:select=CodeSelected,
    text="Drag over these words.\nA double click takes one word."
```

The code asks where: `selection_start`, `selected_places`, `selected_words`.
