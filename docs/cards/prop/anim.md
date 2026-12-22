In a `transition`: an `anim` that plays with the change. When the state ends, it stops, and what it moved goes back at once.

```gogo
arrangement expanded
transition base -> expanded duration=0.25, anim=pop
anim pop { card.scale to=1.05, duration=0.2 }
when expanded {
    card.height = 90
}
Layers stage width=220, height=140 {
    Panel card background=panel, padding=10, width=200, height=60,
        halign=center, valign=top {
        Label cardText text="poses", font_size=15
    }
}
```

What the anim moves can't be what the `when` sets too: leave it to one of them.
