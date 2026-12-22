Shows a picture file. `source=` names it: `res://`, then its path in the program. An `.svg` is sharp at every size.

```gogo
Image logo source="res://icon.svg", width=44, height=44
```

- **All of the picture shows**, in the middle of the box. `fit=` says otherwise.
- **Its size** is what you write. `width=hug` and `height=hug` take the picture's own, `aspect=natural` its shape. In a `Column`, an Image with no size is as wide as the Column and as high as its shape asks.
- **`loading=lazy`** shows the page first, and the picture once it is ready. For a page of many pictures.
- A picture that code makes goes into a `Surface draw=picture`.
