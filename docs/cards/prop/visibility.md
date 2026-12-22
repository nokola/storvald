Whether a box shows.

```gogo
Layers strip width=hug, height=hug, halign=left, valign=top {
    Rectangle a color=#4488CCFF, width=120, height=24
    // not seen, and the strip is still 200x48
    Rectangle seat color=#CC8844FF, width=200, height=48, visibility=space_only
}
```

- **`visible`**: it does.
- **`gone`**: it does not, and takes no room. The others close up.
- **`space_only`**: it does not, and its room stays empty. Nothing moves when it comes and goes.

A box that does not show takes no press and no key. As it comes, `on:show=` plays, also at the first time. `Runtime::set_visible` turns it from `visible` to `gone` and back.
