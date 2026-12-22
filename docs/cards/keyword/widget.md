A part to use again. A `$value` on its line is what each use can set, with what it is when nobody sets it. All that it shows is in one box.

```gogo
widget LabeledSlider $label="", $min=0, $max=100 {
    signal changed(f64)
    Column spacing=4 {
        Label text=$label, font_size=14
        Slider min=$min, max=$max, on:change=emit(changed)
    }
}

LabeledSlider sizeSlider label="Size", min=1, max=300,
    on:changed=SizeChanged
```

- **`slot`** is where the boxes go that a page puts into it.
- **`signal`** is what it tells the page. A box in it raises the signal with `emit(…)`, the page hears it with `on:<signal>=`. One that the page does not name goes nowhere.
- **When a `$value` changes**, all that reads it follows. A `behavior`, the widget's code or the page's code changes it.
- **Lines beside the box** say what else it has: `behavior` (what a drag does), `state_builtin` and `state` (its states), `keys` (the keys it hears), `code` (a Rust struct of its own), `anim` and `style`.
