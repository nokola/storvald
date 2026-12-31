Shows a picture file. `source=` names it: `res://`, then its path in the program. An `.svg` is sharp at every size.

```gogo
Image logo source="res://icon.svg", width=44, height=44
```

- **All of the picture shows**, in the middle of the box. `fit=` says otherwise.
- **Its size** is what you write. `width=hug` and `height=hug` take the picture's own, `aspect=natural` its shape. In a `Column`, an Image with no size is as wide as the Column and as high as its shape asks.
- **`loading=lazy`** shows the page first, and the picture once it is ready. For a page of many pictures.
- **`color=`** is what an SVG's `currentColor` shapes show: one icon file in any color.
- **An SVG that moves** plays while the Image shows with `is_playing=true`. Once, or from code: `anim think for=spark`, then `on:show=play(think)` on the Image.
- **An element of an SVG with an `id`** is a part your page places: `part.core.opacity=0.5` on the Image, `spark.part.rays.rotate` in an anim.
- **A screen reader** says the Image's `accessibility_name=`, or with none the `aria-label` of its SVG.
- A picture that code makes goes into a `Surface draw=picture`.
