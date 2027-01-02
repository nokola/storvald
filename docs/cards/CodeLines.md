Where the lines of a block of code go. A line in a Document's `template CodeBlock`.

```gogo
Document talk width=fill, height=fill, text=rich"""
        Run the tests:

        ```sh
        cargo test
        ```
    """ {
    template CodeBlock for_type=sh {
        Row spacing=6 {
            CodeLines
            Button copy valign=top, text="Copy", on:activate=CopyCode
        }
    }
}
```

- Its width is the room that the boxes beside it leave, and a longer line folds there. Its height is that of its lines.
- `padding=` is the room around them: `padding=3` has the first line in the middle of a button beside it that is 6 taller than a line.
- The Document draws the lines: the text theme says their font and their plate, and the person selects them as any words.
- A box over it or under it, in a `Column`, makes its block taller: what the code draws, a note.
- A template with no `CodeLines` shows its boxes in place of the code, such as a chart of its numbers.
- It holds nothing. A template has one at most, and the line builds in a `template CodeBlock` alone (G9023).
- Code hides the lines of one block by the line's name: `CodeLines lines`, then `NAMES.talk_sh_code.at(code.row).lines`.
