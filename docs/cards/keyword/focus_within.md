While the keyboard is on this box or on anything in it. On a page of settings the slider has the keyboard, and its whole row lights up.

```gogo
// a page of settings: Up and Down go from row to row, Left and Right move
// the slider in the row, and the whole row lights up
style SettingsRow padding=8, corner_radius=4 {
    transition duration=0.08
    when focus_within background=#FFFFFF1E
}
Column spacing=2 {
    Panel musicRow .SettingsRow {
        Row spacing=12 {
            Label text="Music volume", width=fill
            Slider music value=40, min=0, max=100, width=160, valign=center
        }
    }
    Panel sfxRow .SettingsRow {
        Row spacing=12 {
            Label text="Effects volume", width=fill
            Slider sfx value=70, min=0, max=100, width=160, valign=center
        }
    }
}
```

With two panes, the one the person works in can be lighter:

```gogo
style ActivePane border_thickness=1, border_color=#FFFFFF30, background=#00000000 {
    when focus_within background=#FFFFFF14
}
```

It shows after a key, not after a press. Every other state of the box counts more.
