On an `anim`: how fast all of it plays. 2 is twice as fast, 0.5 half as fast. To change one step, change its `duration=`.

```gogo
anim zip speed=2 {
    chip.translate.x from=-40, to=0, duration=0.4
}
Rectangle chip color=teal, size=80x28, on:show=play(zip)
```
