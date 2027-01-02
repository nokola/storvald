In a `text_theme`, on `list`: the sign before each item of a list. `•` when not written. It is the same in every language, so it takes no translation key.

```gogo
text_theme Reader {
    list bullet="–", indent=20
}

View page {
    Document notes width=fill, height=fill, text_theme=Reader, text=rich"""
            - Milk
            - Eggs
        """
}
```
