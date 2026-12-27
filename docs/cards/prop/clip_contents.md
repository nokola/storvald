With `clip_contents=true` what reaches past the box's edge is cut off, and takes no press there. Without it, a box draws what is in it whole.

```gogo
Panel frame 120x60, clip_contents=true, background=panel {
    Label big text="Much too wide for it", font_size=30
}
```

A `Scroll`, a `List` and a `Document` cut what they hold already. A long text has `clip_text=`.

On a `ChildPage` line the box cuts the pages it shows at its own sides: a page that a `page_transition` turns in 3D is drawn past them.
