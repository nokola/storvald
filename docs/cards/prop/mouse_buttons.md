`mouse_buttons=any`: the box's `on:pointer=` or `on:pointer_multi=` hears every button of the mouse. A painting pans with the middle one.

```gogo
Layers painting width=fill, height=fill, background=panel, interactive=true,
    on:pointer_multi=paint, on:wheel=zoom, mouse_buttons=any
```

- `buttons` of each move says which are down. A second button that goes down or up during a press comes as a move.
- `primary`, or no word: the first button alone. A press of another one is heard by nobody.
- A Surface with `capture_mouse=true` hears every button anyway.
