Gone. A widget names what it tells the page on a `signal` line now. A box in it raises that with `emit`, and the page hears it with `on:<signal>=`.

```gogo
widget LabeledSlider $label="" {
    signal changed(f64)
    Column spacing=4 {
        Label text=$label, font_size=14
        Slider min=0, max=100, on:change=emit(changed)
    }
}

LabeledSlider sizeSlider label="Size", on:changed=SizeChanged
```
