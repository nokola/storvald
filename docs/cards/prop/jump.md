On a `key` of an `anim`: `jump=true` goes to its value at once.

```gogo
anim tick {
    dot.translate.x {
        key t=0,   v=0
        key t=0.2, v=20, jump=true
        key t=0.4, v=0,  easing=cubic_out
    }
}
Circle dot width=24, height=24, color=teal, on:show=play(tick)
```
