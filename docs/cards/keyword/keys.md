In a widget that takes input: the groups of keys it hears while it has the keyboard. The groups are `arrows`, `home_end`, `enter` and `space`. Each press comes as `on:key=` on the widget's box.

```gogo
widget Stepper {
    signal stepped
    state_builtin focused
    keys arrows, home_end
    Panel width=80, height=24, background=panel, corner_radius=6,
        on:key=emit(stepped)
}
Stepper count on:stepped=CountStepped
```

Tab is never one of them: it is the way out of the widget. A widget with a `behavior slider` or `behavior toggle` has that behavior's keys already. A `MenuItem`'s `keys=` is another word: the keys that do the same as a press on the item.
