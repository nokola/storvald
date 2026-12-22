`interactive=true`: the box takes the mouse and the finger, so nothing under it does. `false`: they go through it.

```gogo
Panel card interactive=true, background=#1F1F1FFF {
    Label text="taps stop here"
}
Rectangle shield interactive=true, color=#00000000   // not seen, and takes every press
Button ghost text="soon", interactive=false          // looks as ever, takes none
```

A control takes them without the word, any other box lets them through. A control with `interactive=false` looks as ever, where `disabled=true` makes it faint. A `when` can write it.
