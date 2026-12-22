Makes a box and all in it larger, and lays it out again: letters, room, rows. 1 is the size as written, 0.1 the least, 10 the most. In a box that is zoomed too, the two multiply.

```gogo
Column zoom=1.5, padding=8, spacing=4, background=#202830 {
    Label text="Half as large again", font_size=14
    Button text="OK"
}
```

With `on:zoom=<name>` Ctrl and the mouse's wheel zoom it: your code hears the zoom to take, and writes it (`prop::ZOOM`). To make a box larger and leave the others where they are, take `scale=`.
