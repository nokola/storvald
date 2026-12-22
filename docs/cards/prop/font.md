The font of a box's words: a `.ttf` or `.otf` file of the program, by its `res://` path. The Labels in the box take it too, unless they name one.

```gogo partial
theme {
    font = "res://fonts/Light.ttf"
}

View page {
    Label code text="fn main()", font="res://fonts/Mono.ttf"
}
```

Written in the `theme`, it is the font of every page that `uses` the file. The build puts the font into the program. With none, gogo takes a plain one of its own.
