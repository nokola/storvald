RETIRED — the `signals` word is gone (G5010). It marked the node inside a
widget that an instance's `on:` line went to. A widget declares what it
tells the page with a `signal` line now; a node inside raises it with
`emit`, and the line that places the widget wires it:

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
