<!-- also: event hide -->
When a box comes into the page (`on:show=`) and when it leaves it (`on:hide=`). Both take `play(anim)` alone: how it comes in, how it goes. A box that hides stays until its anim has ended.

```gogo
anim comeIn {
    card.opacity from=0, to=1, duration=0.2
}

Panel card padding=12, background=panel, on:show=play(comeIn) {
    Label words text="Hello"
}
```
