**On a `Slider`**: the number it starts with. On a `Toggle`, 1 starts it on.

```gogo
Slider sizeSlider min=1, max=100, value=40, width=200
```

**On a `choice`** or a `DropDown`: the name of the Radio that is picked at first. Without it none is.

```gogo
Column sizePick spacing=4 {
    choice size value=medium {
        Radio small  text="Small"
        Radio medium text="Medium"
        Radio large  text="Large"
    }
}
```
