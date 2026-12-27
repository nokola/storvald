While the mouse is over the box. A finger never is, so let nothing depend on it.

```gogo
style Hovery min_width=88, min_height=36 {
    transition duration=0.15, easing=cubic_out
    when hovered background=alpha(white, 0.08)
}
Button overButton .Hovery text="Hover me"
```
