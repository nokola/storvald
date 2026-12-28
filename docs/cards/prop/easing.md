<!-- also: step exponent, step power, step amplitude, step bounces, step bounciness, step oscillations, step springiness, step bounce -->
How a movement speeds up and slows down. Write it on a step, on a `key`, on a `group` or an `anim` for all steps in it, or on a `transition`.

```gogo
anim drop {
    badge.translate.y from=-30, to=0, duration=0.3, easing=back_out
}
Circle badge width=24, height=24, color=danger, on:show=play(drop)
```

| Name | How it moves |
|---|---|
| `linear` | always as fast |
| `sine` | very softly |
| `quad`, `cubic`, `quart`, `quint` | softly to sharply, in this order |
| `circle` | turns late and hard |
| `expo` | the sharpest; `exponent=` says how sharp (7 when not written) |
| `power` | as `quad` to `quint`, with any number: `power=2.5` |
| `back` | goes past its end and comes back; `amplitude=` says how far |
| `bounce` | bounces at its end; `bounces=` says how often, `bounciness=` how they get smaller |
| `elastic` | swings around its end, as a spring; `oscillations=` says how often, `springiness=` how that fades |
| `spring` | lands as a thing with weight: past its end, a little back under it, at rest; `bounce=` says how far past, from 0.05 to 0.95 (0.45 when not written) |

`_out` after the name slows down at the end: good for what comes in. `_in` starts slowly: good for what leaves. `_in_out` does both. Without one it is `_out`.

Write the numbers beside it: `easing=bounce, bounces=2, bounciness=3`.
