Shows a box and all in it larger, and lays it out again: letters, padding, gaps, row heights. 1 is the size as written, 0.1 the least, 10 the most. A zoomed box in a zoomed box multiplies.

```gogo
Column zoom=1.5, padding=8, spacing=4, background=#202830 {
    Label text="Half as large again", font_size=14
    Button text="OK"
}
```

With `on:zoom=<name>` on the box, Ctrl and the mouse wheel zoom it: the code hears the zoom to take, and writes it (`prop::ZOOM`). To make a picture of the box larger and move nothing around it, use `scale=`.
