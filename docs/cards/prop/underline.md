With `underline=true` a line is under the words, `false` takes it away from a link. For a `Run` and for the parts of a `text_theme`.

```gogo
Label legal text=rich"Read the [terms](terms) first." {
    Run terms underline=true, font_color=accent, on:activate=OpenTerms
}
```
