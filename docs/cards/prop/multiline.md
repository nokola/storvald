With `multiline=true` an `Input` takes many lines: a message, a note. It is as high as its text, or as `height=` says, and scrolls when there is more.

```gogo
Input message width=240, multiline=true, max_height=120,
    placeholder_text="Write a message", commit_on_enter=true
```

Enter starts a line, Ctrl+Enter raises `change`. With `commit_on_enter=true` it is Shift+Enter and Enter.
