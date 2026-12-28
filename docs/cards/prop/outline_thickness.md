How thick the line inside a box's edge is. It needs `outline_color=` too: one alone draws nothing.

```gogo
Button tile width=120, height=80, padding=0, background=accent,
    outline_thickness=3 {
    when hovered outline_color=alpha(#FFFFFF, 0.3)
    Label tileName text="mail", halign=left, valign=bottom
}
```

The line is drawn over what is in the box and takes no room: nothing in the box moves when the line shows. A border (`border_thickness=`) takes room. The line has the box's `corner_radius=`.
