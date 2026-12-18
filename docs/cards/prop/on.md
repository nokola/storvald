Wiring: `on:<event>=` binds a discrete moment. The events are bare stems —
`activate` (a node's trigger gesture: a Button's completed tap or
Enter/Space, a List row's tap), `press` / `release` (a finger landed on a
press surface, and that gesture ended), `change` (the committed value is
now different — once per genuine change a finger or key makes; a write
from code raises no event), `edit`
(the live uncommitted stream: Slider drag ticks, Input keystrokes that change the text), the
visibility pair `show`/`hide` (show also plays when a node starts out
visible; hide plays first, then hides), `uncover` (plays when the host
says the page shows again after the page that covered it left), and
`pointer` (every touch phase with its position, for a box the host draws
itself). Any other word after `on:` is build error G0049.

The value is a handler name (`on:activate=SaveBrush`), or a call (`on:show`, `on:hide` and `on:uncover` take `play(anim)` only, G0084):
`play(anim)` runs a flourish, `go(arrangement)` flips the view's pose,
`toggle(arrangement)` flips between the pose and base (press expands,
press again collapses), and inside a widget `emit(<signal>)` raises one
of the widget's signals.

On a page, a named node needs no `on:` line to be heard: with none, the
handler an event names is the node's own name (`okButton`, `brushSize`).
A Check's or a Toggle's name hears its change and carries its new side
(`Toggle mute` gives `Handler::Mute(bool)`).
So `on:` is for another name and for the declarative calls. Inside a
widget, a node is heard only through its `on:` line: the page knows the
widget's signals, not the nodes inside it (G5009).

On the line that places a widget, `on:<signal>=` wires one of the
widget's signals instead of an event:
`Fader volume on:value_changed=VolumeChanged` (G5005).

```gogo
anim appear {
    panel.opacity from=0, to=1, duration=0.3, easing=cubic_out
}
Panel panel background=panel, padding=10, on:show=play(appear) {
    Button okButton text="OK", on:activate=OnConfirm
    Slider brushSize min=1, max=300, value=80, width=fill
    // no on: line needed: its Change and Edit events name `brushSize`
}
```
