With `scroll_past_end=true` a `Document` scrolls on until its last line is at the top of the view, as a code editor's text does: the last lines can stand where they are easy to read.

```gogo
Document code width=fill, height=fill, scroll_past_end=true,
    text="The first line\nThe last line can go up to the top."
```
