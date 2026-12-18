Lets a press of any button of the mouse into a box's `on:pointer=` (or
`on:pointer_multi=`) code. A painting pans with the middle button that way.

```gogo
Layers painting width=fill, height=fill, interactive=true,
    on:pointer_multi=paint, on:wheel=zoom, mouse_buttons=any
```

- `any`: the right and the middle button reach the box too. The
  sample's `buttons` says which are down; a button that goes down or
  lifts during a press comes as a move with another set.
- `primary`, or no word: the primary button alone, as every control
  takes it. A press of another button lands nowhere: its moves and its
  lift reach no code either, so code that knows only the primary button
  keeps no flag for the others.
- Beside `on:pointer=` or `on:pointer_multi=` alone (G0088).
- A Surface that has the mouse (`capture_mouse=true`) hears every button
  whatever this word says.
