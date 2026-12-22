`overlay=true`: the box asks for no room, so what it lies on does not grow for it. For a badge at a corner, a mark under a finger.

```gogo
Panel chip width=120, height=48, background=#1F1F1FFF {
    Layers {
        Label text="inbox", halign=center, valign=center
        Circle badge overlay=true, 16x16, color=#E51400FF,
            halign=right, valign=top, margin_right=-6, margin_top=-6
    }
}
```

- It is placed as ever, with `halign=`, `valign=` and margins, and may hang over the edge. It is not cut there, except by a `Scroll`.
- It is drawn, pressed and reached by Tab as any other box.
- It works in a `Layers`, a `View` or a `slot`. In a `Column`, a `Row` or a `Grid`, put the box and the overlay into a `Layers`.
- To hide it, take `visibility=gone`.
