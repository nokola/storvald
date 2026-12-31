With `is_playing=true` an `Image` plays the motion its SVG holds, again and again, for as long as the Image shows. For a spinner, a hand that waves.

```gogo
View page {
    Image spark source="res://assets/spark.svg", width=48, height=48, is_playing=true
}
```

- Hidden, the picture stands and costs nothing. Shown again, it goes on.
- `is_playing=false` shows the picture at rest, as an Image without the word does.
- A row turns it on by its own item, `is_playing=$item.is_busy`, a page by a `when`, code by `prop::IS_PLAYING`.
- A program that plays no animations shows it at rest.

To play a picture once, at another speed, or from code: `anim think for=spark`. An Image takes the word or such an anim, not both.
