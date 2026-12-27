How light a box is drawn, with all in it: 1 as it is, 0 black. The box stays as solid as it was.

```gogo
Row spacing=10 {
    Rectangle lit color=accent, size=60x28
    Rectangle dimmed color=accent, size=60x28, brightness=0.4
}
```

An `anim`, a `when` and a `transition` can change it. In a `page_transition` it darkens an item as it turns away:

```gogo
page_transition dusk pivot_page=0x0.5 {
    forward_enter { }
    forward_exit {
        each page_item {
            rotate.y to=80, duration=0.3, easing=expo_in
            and brightness to=0.4, duration=0.3
        }
    }
    back_exit { }
    back_enter { }
}

View page page_transition=dusk {
    Label title page_item=true, text="Settings"
}
```

- A `Surface` keeps its colors, and so do the shapes of an SVG that do not take the Image's `color=`.
