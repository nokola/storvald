The font of a box's words: a `.ttf` or `.otf` file of the program, by its `res://` path. The Labels in the box take it too, unless they name one.

```gogo partial
theme {
    font = "res://fonts/Light.ttf"
}

View page {
    Label code text="fn main()", font="res://fonts/Mono.ttf"
}
```

A family of files, one for each weight, has a name: `$body = font_family { regular = "res://fonts/Regular.ttf", … }`, a row under another. `font=$body` then draws each box in the file of its `font_weight=`.

Written in the `theme`, it is the font of every page that `uses` the file. The build puts the font into the program. A text with no font is in the one that most pages of the program have in their `theme`, of a family its `regular` file. A program needs one font at least to start.
