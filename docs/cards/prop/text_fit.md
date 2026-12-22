<!-- also: property text_flip -->
`text_fit=stretch` pulls a Label's one letter over the whole box: a big quote mark, an ornament from a font. `text_flip=horizontal`, `vertical` or `both` then shows it as in a mirror.

```gogo
Row spacing=8 {
    Label opens text="{", width=20, height=80, text_fit=stretch
    Label closes text="{", width=20, height=80, text_fit=stretch,
        text_flip=horizontal
}
```

For one letter alone. Words are made larger with `font_size=`.
