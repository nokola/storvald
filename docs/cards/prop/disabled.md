`disabled=true`: the box can't be used, and looks faint. On a box with controls in it, none of them can be used.

```gogo
style ToolButton {
    when disabled opacity=0.3
}
Button saveButton .ToolButton text="Save", disabled=true
```

How faint, the theme's `disabled_opacity` says: 0.3 when it is not written. A `when disabled opacity=` on the box takes its place.

Code turns it on with `rt.set_state(node, DISABLED, true)`. For a control that takes no press but looks as ever, write `interactive=false`.
