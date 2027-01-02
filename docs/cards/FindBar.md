A find bar over a `Document`: a field for the words, how many places have them, and buttons to the next one. TurboDot's `FindBar` does the work.

```gogo
Column width=fill, height=fill {
    FindBar find visibility=gone, on:asked=Find
    Document notes width=fill, height=fill, text=rich"""
            # The moon
            The moon is 384,400 km away. By car, that takes five months.
        """
}
```

- **Ctrl+F opens it**, F3 and Enter go to the next place, Shift with them to the one before, Esc closes it. The page hands four calls on: see [How does a person find words in a text?](docs:questions).
- `placeholder=` is what the empty field says.
- `field=` is how wide the field is. `field=fill, room=hug` for a narrow page.
- `background=` is the bar's. Its other colors are the page's `surface`, `border`, `text` and `text_muted`.

It is written in gogo, and needs no `uses`. A widget of your own called `FindBar` is used in its place.
