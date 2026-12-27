In an `anim`, on a `group`: starts it when the group it names is over, whatever else plays meanwhile. It is for what does not fit into the order of `and` and `then`.

```gogo
anim openMenu {
    group dim { backdrop.opacity to=0.6, duration=0.15 }
    and group drop {
        menu.translate.y from=-40, to=0, duration=0.25, easing=back_out
    }
    then menu.opacity from=0, to=1, duration=0.2
    group nudge after=dim { backdrop.scale to=1.02, duration=0.1 }
}
Layers stage width=200, height=140, on:show=play(openMenu) {
    Rectangle backdrop color=alpha(black, 0.5), width=fill, height=fill
    Panel menu background=panel, padding=10, halign=center, valign=top,
        margin_top=12 {
        Label menuText text="menu", font_size=15
    }
}
```

- Such a group has no `and` or `then`: the name says when it starts.
- Only a `group` with a name can be waited for. It may stand later in the anim.
- With `offset=-0.05` it starts a little before the other is over.
