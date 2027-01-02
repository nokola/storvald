How wide a box is at most.

**With `width=hug`** it is as wide as what is in it, up to there. A Label with `wrap=true` then goes on in the next line only when it must.

```gogo
Layers {
    Panel toast width=hug, max_width=fill, halign=center,
            margin_left=12, margin_right=12, padding=12 {
        Label tipText text="Saved!", wrap=true
    }
}
```

**With `width=fill`** it takes the room there is, up to there: a phone is filled from edge to edge, and on a tablet the box stays in the middle. `halign=` says where instead.

```gogo
Layers {
    Tiles catalog width=fill, max_width=380, halign=center, cols=2 {
        // all of a phone, 380 in the middle of a tablet
        Panel first height=40, background=teal
        Panel second height=40, background=purple
    }
}
```

- **What is wider is cut**, but a `Scroll` or a `List` that goes sideways scrolls then.
- **`max_width=fill`** is as much as `fill` would take.
- **A `min_width=`** that is more counts more.
- **In a `Row`** a box can't have `width=fill` with a limit, nor `max_width=fill`: write the limit on the Row, or put the box into a `Layers`.
- With a number as `width=` it says nothing, and does not build.
