Independent on/off — never joins an exclusive group (inside `choice`,
use `Radio`). Holds `selected` while ON; `change(bool)` fires once per
flip a tap or a key makes. A write from code flips it and reports nothing.
Its text takes `wrap=true`, in the width the box leaves.

```gogo
Check gridToggle text="Show grid", selected=true, on:change=gridChanged
// `on:change=gridChanged` gives `Handler::GridChanged(bool)`: the new side
```

A named Check on a page needs no `on:` line: `Check gridToggle text="Show grid"` gives `Handler::GridToggle(bool)`, called once a flip with the new side. With `on:change=` or `on:activate=` written, its name is no handler.

With no body of its own a Check is drawn by gogo: a box edged in its text color, filled with the theme's accent and a white check mark once on.

A task in Markdown on a Label or a Document (`- [ ] buy milk`) is a Check too, in its line. The page's `theme { Check … }` styles it as every Check, and a text theme's `task .TaskCheck` gives its tasks a style of their own. Its tap reaches the Label's or the Document's `on:task_toggle=`, not its own `change`; a tap on the task's words ticks it too.
