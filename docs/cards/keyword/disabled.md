While the box can't be used, because of `disabled=true`. It hears no press and no key. `when disabled` is how it looks then.

```gogo
style Dimmy min_width=88, min_height=36 {
    when disabled opacity=0.4
}
Row spacing=8 {
    Button okButton .Dimmy text="OK"
    Button lockedButton .Dimmy text="Locked", disabled=true
}
```

Code turns it on and off.
