Puts boxes one below the other. They touch, unless you write `spacing=`: the room between each two of them. `gap` makes room at one place.

```gogo
Column spacing=4 {
    Label text="Size", font_size=14
    Slider sizeSlider min=1, max=300, value=80
}
```
