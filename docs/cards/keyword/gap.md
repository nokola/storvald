Room at one place of a `Row` or a `Column`. A number is that much room. `fill` is all that is left: it pushes what follows to the far end.

```gogo
Column {
    Label a text="above", font_size=14
    gap 12        // this much
    Label b text="below", font_size=14
    gap fill      // all that is left: OK goes to the bottom
    Button okButton text="OK"
}
```

It draws nothing and has no name. For room with a look, take a box.
