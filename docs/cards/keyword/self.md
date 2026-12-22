In an `anim`: the box that the anim plays for. A style can't know the names of the boxes that take it, so an anim that it plays says `self`.

```gogo
style Pressy min_height=36, min_width=120 {
    transition any -> held duration=0.15, easing=cubic_out, anim=squash
}
anim squash {
    self.scale to=0.95, duration=0.15
}
Column spacing=8 {
    Button go .Pressy text="Press me"
}
```

In an anim of the page, write the box's name.
