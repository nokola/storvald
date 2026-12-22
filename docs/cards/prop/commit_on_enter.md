In an `Input` with `multiline=true`: Enter is done with the text (`on:change=` hears it), and Shift+Enter starts a line, as in a chat. Without it, Enter starts a line and Ctrl+Enter is done.

```gogo
Input message width=240, multiline=true, commit_on_enter=true
```
