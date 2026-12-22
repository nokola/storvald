How much of something is done, as a thin bar. A new `value=` glides there.

```gogo
ProgressBar download value=57, width=200
// in code: host.ui.set_value(NAMES.download.root, 80.0)
```

- `min=` and `max=` are its ends, 0 and 100 unless written. In a row of a List: `value=$item.percent`.
- `height=8` makes it thicker.
- **Its colors** are the page's `accent` on `border`. For one bar, write `slot.done.background=green` or `slot.track.background=black`. For every bar:

```gogo
style ThinBar for=ProgressBar, height=2, slot.done.background=green
theme { ProgressBar .ThinBar }
ProgressBar download value=57, width=200
```

It is written in gogo, and needs no `uses`. A widget of your own called `ProgressBar` is used in its place.
