`keyboard_target=off`: Tab and the arrow keys pass the control by, and it never shows a focus ring. It still takes a press.

```gogo
Button dotsButton 50x90, keyboard_target=off, text="…"
```

Code can write it too, and `clear_prop` gives back what the file says. A control that has the keyboard at that moment keeps its place for the next Tab, and hears no key until then.
