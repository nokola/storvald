# gogo-edit

The text a person edits, with no window: its letters, its carets, what to undo, and the commands of a code editor. gogo's `Document` and Storvald's files are edited through it.

```rust
use gogo_edit::{EditCommand, Language, MonospaceRows, Move, TextEdit};

let mut edit = TextEdit::new("let total = a;\nlet other = a;\n".to_string());
// Whoever shows the text says where its letters stand. Here each is one wide.
let mut rows = MonospaceRows::default();

// The same word twice, changed at once: Ctrl+D, Ctrl+D, and typing.
edit.run(EditCommand::Move(Move::RowEnd), &mut rows);
edit.run(EditCommand::Move(Move::Left), &mut rows);
edit.run(EditCommand::AddNextMatch, &mut rows);
edit.run(EditCommand::AddNextMatch, &mut rows);
edit.type_text("b");
assert_eq!(edit.text(), "let total = b;\nlet other = b;\n");

// What changed, for whoever shows the text: two places, not the whole of it.
assert_eq!(edit.take_changes().len(), 2);

edit.run(EditCommand::Undo, &mut rows);
assert!(!edit.is_changed());
```

What it does:

- **Many carets.** Each command is for all of them: typing, deleting, copying (each caret gets its own part back), moving by words.
- **Undo a word at a time**, the carets too. `mark_saved` and `is_changed` say whether the text is as it was saved.
- **The commands of VS Code**, by the same keys (`EditCommand` names the key beside each): lines moved and copied, comments in and out, the next same word, matching brackets, brackets and quotes that close by themselves.
- **Any text as it is.** Windows and Unix line ends stay as the file has them, in one file too. An emoji of many parts is one letter. Letters being composed (Japanese, an accent typed before its letter) show in the text.
- **Indentation as the file has it** (`Indent::of`): tabs, or two, three, four spaces.

What it does not: draw, read keys, read files. It knows no font, so what depends on where letters stand (Up, Down, Home in a folded line) asks a `TextRows`, which whoever draws the text answers. One dependency, `unicode-segmentation`, says which letters belong together.

## Tests

VS Code's own cases for its editor run against it (`tests/vscode`, Microsoft's, MIT; its `README.md` lists those left out and why), and random keys on random texts (`tests/random.rs`): whatever is pressed, undo goes back to the start.
