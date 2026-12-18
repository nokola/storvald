## States and events

Two slots, two axes: `when <state>` styles a CONDITION while it holds and
restores when it ends; `on:<event>=` answers a MOMENT. States are past
participles (`held`, `selected`), events are bare verbs (`activate`,
`change`) — the spelling tells you the axis from across the room.

**States (`when`)**

| state | meaning | provided by |
|---|---|---|
| `hovered` | the pointer is over the node; a press CAPTURES it (slipping off mid-press keeps the look until release) | universal, dormant |
| `held` | input is down on this node; IS the drag state on Slider and Toggle | press surfaces only: Button family, `ListItem` row, Slider, `state_builtin held` widgets |
| `focused` | VISIBLE focus — the indicator is warranted (key-driven; a text field always indicates) | universal, dormant |
| `focus_within` | the focus is on this node or any descendant | universal, dormant |
| `selected` | "this one is chosen" — persists until the next flip | toggle-mode Button, Radio, Check, Toggle, List row root |
| `disabled` | unavailable; CASCADES down the tree, a child can't re-enable | `disabled=` |

Priority when several hold (higher wins per property): arrangements <
`focus_within` < `focused` < `hovered` < `selected` < `held` < `disabled`.

**Events (`on:`)**

| event | fires | payload |
|---|---|---|
| `activate` | the node's own trigger gesture completed — a Button's tap or Enter/Space, a List row's tap | — (List: the event's node is the row; `Runtime::item_key` gives its key) |
| `double_click` | a second tap or click in a row on the same node, right after its `activate`; on whatever raises `activate`. The first `activate` is not held back. No key raises it | as `activate` |
| `press` / `release` | a finger landed on a press surface, a Slider or the root of a widget with a `behavior` line, and that gesture ended (exactly one `release` per `press`, a cancelled drag included; it is the press's last event, after its `change`, `activate` and `double_click`) | — |
| `change` | the COMMITTED value is now different — once per genuine transition a tap, a drag or a key makes; a write from code reports nothing | the new value |
| `edit` | a live, uncommitted value moved — per drag tick, per keystroke that changes the text | the live value |
| `show` / `hide` | visibility choreography — takes `play(anim)` | — |
| `uncover` | the host says the page shows again after the page that covered it left — takes `play(anim)` | — |
| `pointer` | a press on a box the program's code handles itself, every sample from landing to lift (needs `interactive=true`). One finger at a time. The mouse's primary button alone, unless the box says `mouse_buttons=any` | the sample: phase, place inside the box, place in the window, move since the last sample, finger, tool, buttons, pressure, a pen's lean, time, keys held |
| `pointer_multi` | the same, for every finger that touches the box, each with a press of its own (a pinch). Two fingers down on the box or on nodes inside it are both the box's: a Button or Slider inside lets go of its finger. A node writes `pointer` or `pointer_multi`, never both | the same sample; its finger's id says which finger, `started_on_descendant` whether it started on a node inside |
| `hover` | a pointer over such a box with nothing pressed, and once more when it is gone (needs `interactive=true`) | the same sample, and whether the pointer is over the box or left it |
| `wheel` | the mouse wheel turned over such a box (needs `interactive=true`) | place inside the box, notches, keys held |
| `run_activate` | a press lifted on the words of a link in the text of a Label or a Document (`RichText::push_link`, a Markdown link), on the Label or the Document | the link's id (`LinkId`) |
| `task_toggle` | a tap ticked the `Check` of a task in the Markdown on a Label or a Document (`- [ ] buy milk`), or the task's words, on the Label or the Document | the task (`TaskToggle`): its place among the text's tasks, its new side, the byte of its mark; `write_into` writes the new side into the text |
| `arrangement_settled` | a flip of an arrangement has landed: every box that moved for it is at rest. On the root line of a widget's body it is the widget's own arrangement, on a page's root line the page's. Comes in the frame the flip lands | the arrangement landed in, as the widget's or the page's enum |

**Value-bearing kinds**

| kind | value state (`when`) | live (`on:`) | commit (`on:`) | notes |
|---|---|---|---|---|
| `Check` | `selected` | — | `change` | `bool`; every flip commits |
| `Toggle` | `selected` (flips live mid-drag) | — | `change` | `bool`; on settle, only if the side differs from before the gesture |
| `choice` | `selected` per Radio | — | `change` on the GROUP line | the picked Radio's name; items style `when selected`, never wire `change` |
| `Slider` | — (`held` is the drag) | `edit` | `change` | `float`; release commits; a keyboard step commits directly |
| `Input` | — | `edit` | `change` | `String`; Enter or focus loss commits; a text written from code reports nothing |
| `List` | `selected` on the row's `ListItem` root | — | `change` | read the keys with `Runtime::selected_keys`; `activate` fires on every row tap |

Values on an `on:` key: a handler name (`on:activate=SaveBrush`), or a
call — `play(anim)`, `go(pose)`, `toggle(pose)`, and inside a widget
`emit(<signal>)`; `on:show`, `on:hide` and `on:uncover` take
`play(anim)` only (G0084). On a page, a named node needs no `on:` line
to be heard: the handler an event names is then the node's own name
(`saveButton`, `brushSize`). A Button's name hears its press, a
Check's or a Toggle's its change with its new side (`Toggle mute`
gives `Handler::Mute(bool)`), a Slider's its `change` and its `edit`:
one tap calls a name once. Inside a widget, only a node's `on:` line
is heard. Any word after `on:` that is not one of the events above is
build error G0049; on the line that places a widget, `on:` names one of
the widget's signals instead (G5005).

```gogo
Column spacing=8 {
    Slider brushSize min=1, max=300, value=80, width=fill,
        on:edit=PreviewBrush,      // live stream while held
        on:change=CommitBrush      // once, on release — the undo boundary
    Button saveButton text="Save"  // its tap names the handler `saveButton`
}
```

Rules of thumb: listen to `activate` on buttons, `change` on everything
else (a write from code brings no event back: the code that wrote
already knows); reach for `edit` only when you genuinely need the live
stream.
