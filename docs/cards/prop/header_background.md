In a `text_theme`, on `table`: the color behind the first row of a table, which names its columns.

```gogo
text_theme Reader {
    table header_background=#F2F2F2, border_color=#CCCCCC, padding=6
}

View page {
    Document notes width=fill, height=fill, text_theme=Reader, text=rich"""
            | Day      | Weather |
            |----------|---------|
            | Saturday | Sun     |
            | Sunday   | Rain    |
        """
}
```
