When an `Image`'s picture is made ready. `eager`, the default: before the first frame that shows it. `lazy`: the page shows first, and each picture comes once it is ready, those written first before the others.

```gogo
Tiles cols=2 {
    Image a source="res://icon.svg", loading=lazy
    Image b source="res://icon.svg", loading=lazy
}
```

Take `lazy` on a page of many pictures.
