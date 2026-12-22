When the page shows again, after another page over it has left. It takes `play(anim)` alone, on the page's `View`.

```gogo
anim comeBack {
    page.opacity from=0.4, to=1, duration=0.2
}

View page on:uncover=play(comeBack) {
    Label words text="Back again", halign=center, valign=center
}
```
