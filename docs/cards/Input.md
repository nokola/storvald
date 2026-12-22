A field to type in. `placeholder_text=` is the hint while it is empty, `max_length=` is how many letters fit. It takes the look of a `Panel`: `background=`, a border, `corner_radius=`, `padding=`.

```gogo
Input nameInput placeholder_text="Painting name", width=fill
// in code: Handler::NameInput(text), once it is done
```

- **`on:change=`** comes once the text is done and is another: at Enter, or when the keyboard leaves the field. **`on:edit=`** comes at every letter.
- **`on:key=`** hears every Enter, on the same text too, and tells Shift+Enter apart. It also hears the keys that a field does not use: Up, Down, Page Up, Page Down.
- **`unused_keys_to=results`** gives those keys to the List `results`: they pick its rows while the person types on.
- Ctrl+Z and Ctrl+Y undo and redo. Ctrl with an arrow, Backspace or Delete goes by words.
- A text that code writes (`set_text`) raises nothing.

**Many lines**: `multiline=true`. The field grows with its text up to `max_height=`, then scrolls. Enter starts a line and Ctrl+Enter is done with the text. With `commit_on_enter=true` Enter is done and Shift+Enter starts a line, as in a chat. `on:key=` then hears Up on the first line and Down on the last.

```gogo
Input prompt multiline=true, max_height=200, commit_on_enter=true,
    placeholder_text="What shall we make?", width=fill
// grows with its text to 200, then scrolls
```
