Text entry of one line, or of many (`multiline=true`), with `placeholder_text=` for the hint and
`max_length=` for a limit (code may write it: typing, a paste and the phone keyboard stop at the last number written). `padding=` insets the text
within the field's box (WPF TextBox Padding, verbatim). Each keystroke
that changes the text fires `edit` (the live stream; a letter typed into
a full field changes nothing and fires nothing); Enter or focus loss commits and fires
`change(String)` — once per genuine change. With `on:key=` the field also raises `key` at every Enter, after a `change`, so Enter can act again on the same text (find the next match); the event's `mods` tell Shift+Enter apart. It raises `key` too for the keys the field does not use (Up, Down, Page Up, Page Down), which then stay in the field instead of moving the keyboard to the nearest box. `unused_keys_to=results` sends those keys to the List or Tree `results` instead: they pick its rows, scrolled into view, while the field keeps the keyboard and its typing, so a search field picks in the list it sorts out. A text written from code
(`Runtime::set_text`) shows and fires nothing at the write. The field's
plate takes the box words of a Panel: `background=`, a border,
`border_dash=`, `corner_radius=` and the four corner radii.

Ctrl+Z undoes what was typed a word at a time and Ctrl+Y brings it again; Ctrl with an arrow, Backspace or Delete goes by words. Letters being composed (Japanese, an accent typed before its letter) show at once, with a line under them.

With `multiline=true` the text has many lines and folds at the field's width. The field is as tall as its text (`height=hug`, the default) up to its `max_height=`, or has a height of its own (`height=fill`, a number); text taller than the field scrolls inside it. Enter starts a line and Ctrl+Enter commits; with `commit_on_enter=true` Enter commits and Shift+Enter starts a line. Up, Down, Home, End and the page keys go from line to line; with `on:key=` the field raises `key` for Up on the first line and Down on the last.

```gogo
Input nameInput placeholder_text="Painting name", width=fill
// a Change event carries the committed text (handler: `nameInput`);
// Edit events carry the text per keystroke that changes it, only when you need it
```

```gogo
Input prompt multiline=true, max_height=200, commit_on_enter=true,
    placeholder_text="What shall we make?", width=fill
// grows with its text to 200, then scrolls; Enter commits, Shift+Enter starts a line
```
