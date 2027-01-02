When a box has a new value that counts: a slider that is let go of, a Check that is ticked, another row or tab picked, a field after Enter or when the keyboard leaves it.

```gogo
Column spacing=8 {
    Slider size min=1, max=100, value=20, on:change=SizeChanged
    Check grid text="Grid", on:change=GridChanged
}
```

The handler carries the value: `Handler::SizeChanged(f32)`, `Handler::GridChanged(bool)`. A field's carries none: read its text. While a drag goes on, `edit` comes.

On a Document's `template CodeBlock` line it says that a block of code came into view, or that its text is another: `Handler::ChartChanged(code)`.

A value that the code writes raises nothing.
