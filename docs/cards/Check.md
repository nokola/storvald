A box to tick. Each is on or off for itself: for one answer of several take a `Radio`.

```gogo
Check gridToggle text="Show grid", selected=true, on:change=gridChanged
// in code: Handler::GridChanged(true)
```

- **`on:change=`** comes each time the person turns it. Without an `on:` line the handler has the Check's name: `Check gridToggle` gives `Handler::GridToggle(bool)`. When code turns it, nothing comes.
- **Its look**: gogo draws a box, with a check mark on the theme's accent while it is on. Put boxes in it to draw your own, and `when selected` for how it looks while on.
- `wrap=true` lets its words go on in the next line.
- A task in a Markdown text (`- [ ] buy milk`) is a Check too and looks like the others. A press on it, or on its words, goes to the text's `on:task_toggle=`. `task .TaskCheck` in the `text_theme` gives tasks a style of their own.
