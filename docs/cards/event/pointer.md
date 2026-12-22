<!-- also: event pointer_multi -->
A press on a box that the code handles itself, from the touch to the lift, at each move: a drawing, a map, a knob. The box needs `interactive=true`.

```gogo
Surface canvas 240x160, draw=commands, interactive=true, on:pointer=Drawn
```

The sample says where the press is, how hard it is, which tool it is (mouse, finger, pen) and what is held. The press stays with the box until it lifts, wherever it goes.

`on:pointer=` follows one finger. `on:pointer_multi=` follows each finger on the box, to tell a drag from a pinch. A box has one of the two. `mouse_buttons=any` lets it hear the right button and the middle one too.
