**On a `Gradient`**: what comes after its last color. `repeat` starts again, `mirror` goes back the way it came, `none` stays with the last color. With `mirror`, the places of the colors go up to 0.5.

```gogo
Gradient stripes fill=linear, angle=90, repeat=mirror,
    stops=[charcoal@0, silver@0.5], width=120, height=40
```

**On an `anim`**: `repeat=forever` plays it again and again.

```gogo
anim breathe repeat=forever {
    dot.opacity to=0.3, duration=0.8, autoreverse=true
}
Circle dot width=28, height=28, color=accent, on:show=play(breathe)
```
