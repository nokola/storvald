The page: every other box is inside it. A file that makes a page starts with `View`.

It fills the window and has no color of its own. You place what is in it freely, with `halign=`, `valign=` and margins, and boxes may lie over each other. `padding=` keeps them away from the page's edges.

```gogo
View settingsSheet {
    Panel card interactive=true, margin_left=40, margin_right=40,
            valign=center, background=#1F1F1FFF, padding=12 {
        Label text="Settings", font_size=24
    }
    Button closeButton text="X", 44x44, halign=right, valign=top
}
```

`background=` and `corner_radius=` give the page a plate of its own.
