While the box is on, or picked: a Button with `toggle=true`, a Check, a Toggle, the picked Radio, a picked row or tab. It stays until the next press, where `held` ends with the press.

```gogo
style Chosen min_width=88, min_height=36 {
    transition any -> selected duration=0.1, easing=cubic_out
    when selected background=accent
}
Button muteButton .Chosen text="Mute", toggle=true
```

In a List it is about the row. Write `when selected` on the `ListItem`, not on a box in it.

```gogo
style TaskLook { when selected background=accent }
List picker {
    empty { }
    repeat tasks by $item.id {
        ListItem .TaskLook { Label text=$item.title }
    }
}
```
