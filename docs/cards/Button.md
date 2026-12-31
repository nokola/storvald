Does something when it is pressed: a click, a tap, or Enter and Space while it has the keyboard. The press counts when it is let go over the button.

```gogo
style ToolButton min_height=36 {
    when held background=alpha(white, 0.13)
    when selected background=accent    // while it is on
}
Row spacing=10 {
    Button okButton .ToolButton text="OK"
    Button paintButton .ToolButton text="Paint", toggle=true
    Button colorButton .ToolButton min_width=44 {
        Rectangle swatch color=#EB6428, margin=8
    }
}
```

- **In code** the press is `Handler::OkButton`, by the button's name, or what `on:activate=` names.
- **`toggle=true`** makes a button that stays on until the next press. `when selected` is how it looks then, and `on:change=` hears on and off.
- **Its size** is that of its words or of what is in it, at least `min_width=` and `min_height=`.
- **What it holds is in its middle**, as its `text=` is: a picture with a size, a Label, a Row of both. `halign=left` puts it at the left, as in a row of a list that is a button. What fills (`width=fill`, a `Rectangle` or a picture with no size) takes the whole button.
- **The mouse shows a hand** over it, and the arrow while it is disabled.
- **`wrap=true`** lets its words go on in the next line. The button grows with them.
