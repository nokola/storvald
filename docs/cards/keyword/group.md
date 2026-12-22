In an `anim`: steps that belong together. What its line says is for each of them: `duration_each=`, `easing=`, `autoreverse=`. What a step says itself counts more. With a name, another group can start after it (`after=dim`).

```gogo
anim open {
    group dim { veil.opacity to=0.5, duration=0.15 }
    then card.translate.y from=-30, to=0, duration=0.25, easing=back_out
}
Layers stage width=200, height=120, on:show=play(open) {
    Rectangle veil color=charcoal, width=fill, height=fill
    Panel card background=panel, padding=10, halign=center, valign=center {
        Label cardText text="hi", font_size=15
    }
}
```

`duration_each=` is how long each step takes, not all of them. The steps in a group need their `and` or `then` too.

What a step can move:

| Word | What moves |
|---|---|
| `translate.x`, `translate.y` | where the box is drawn, to the right and down |
| `scale`, `scale.x`, `scale.y` | how large it is drawn |
| `rotate` | how far it is turned, in degrees |
| `opacity` | how solid it is, from 0 to 1 |
| `background`, `font_color` and the other colors | the color, or how solid it is alone: `background.a` |
| `corner_radius`, `border_thickness`, `font_size`, a Gradient's `angle` and `stops` | that number, those colors |
| `width`, `height`, `min_width`, `min_height`, each side's margin and padding | the box itself |

The last row lays the page out again at every frame. Where only the look has to move, take `scale` or `translate`. For a change that stays, take an `arrangement`.
