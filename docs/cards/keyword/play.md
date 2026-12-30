At an event: plays an `anim`, with no code. `on:show=play(x)` plays it as the box shows, also when the page starts, and `on:hide=play(x)` before the box is gone. A new row of a `repeat` that has the box from its start does not play it. As a step of an anim, `play badgeIntro` plays another one in it.

```gogo
anim badgeIntro {
    badge.translate.y from=-10, to=0, duration=0.15
    then badge.scale to=1.2, duration=0.3, autoreverse=true
}
anim panelOpen {
    panel.translate.x from=-200, to=0, duration=0.3
    and  play badgeIntro
    then panel.scale to=1.0, duration=0.1
}
Layers stage width=240, height=100, on:show=play(panelOpen) {
    Panel panel background=panel, padding=10 {
        Label panelText text="hello", font_size=14
    }
    Circle badge width=16, height=16, color=danger, halign=right, valign=top
}
```

An anim with `repeat=forever` can't be a step: it never ends.

**From code**: `Runtime::play`, `Runtime::is_playing`, `Runtime::stop`. With `restore = true`, `stop` puts everything back as it is without the anim. With `false` it stays where it was. An anim that ends by itself leaves everything where it ended.

```gogo
anim pulse repeat=forever {
    dot.scale from=1, to=1.2, duration=0.4, autoreverse=true
}
style DotLook {
    when held scale=0.9
}
Layers stage2 width=120, height=60 {
    Button dotButton .DotLook width=40, height=40, halign=center, valign=center {
        Circle dot width=24, height=24, color=accent, halign=center, valign=center
    }
}
// code plays `pulse`: the dot grows to 1.2 and back, again and again
// code stops it: the dot is at 1 again, or at 0.9 while it is held
```
