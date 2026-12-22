The numbers a `Slider` stops at, counted from `min=`. With `min=0, max=100, step=5` those are 0, 5, 10 and so on. An arrow key goes one step. Without it: 1. With `step=0` it takes every number.

```gogo
Slider volume value=30, min=0, max=100, step=5
```

In `round($value, step)` it is another thing: what a number is rounded to as it shows.
