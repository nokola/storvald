The color behind what is in a box. It changes the color and nothing else.

```gogo
Panel plate background=charcoal, corner_radius=6, padding=10 {
    Button okButton text="OK" {
        when held background=alpha(white, 0.13)
    }
}
```

- A Panel and a View have none until you write one. A Button starts with a dark plate.
- A Button does not change by itself while it is pressed: write `when held background=…`.
- For the color of words take `font_color=`, for a Rectangle or a Circle `color=`.
