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
- **The commands of VS Code**, by the same keys (`EditCommand` names the key beside each): lines moved (to the depth of their new place) and copied, comments in and out, the next same word, matching brackets, brackets and quotes that close by themselves. `brackets_at` says which bracket belongs to the one at a place, for a mark around both.
- **Any text as it is.** Windows and Unix line ends stay as the file has them, in one file too. An emoji of many parts is one letter. Letters being composed (Japanese, an accent typed before its letter) show in the text.
- **What each word of code is**, for its color: 24 languages, each a table (`languages`), read a line at a time. A block in Markdown has the words of its own language; whoever shows the text may add languages of its own there (`words_beside`).
- **Indentation as the file has it** (`Indent::of`): tabs, or two, three, four spaces.

What it does not: draw, read keys, read files. It knows no font, so what depends on where letters stand (Up, Down, Home in a folded line) asks a `TextRows`, which whoever draws the text answers. One dependency, `unicode-segmentation`, says which letters belong together.

## The colors of code

`Language::of_file` finds a language by a file's name, and `words` says what the words of a line are. It needs the lines before only for what this one starts inside of, a comment or a string (`LineState`):

```rust
use gogo_edit::{CodeWord, Language, LineState};

let rust = Language::of_file("main.rs").unwrap();
let mut state = LineState::default();
let mut words = Vec::new();
for line in ["fn main() { /* not", "done */ }"] {
    rust.words(line, &mut state, |start, end, word| words.push((&line[start..end], word)));
}
assert_eq!(words, [("fn", CodeWord::Keyword), ("main", CodeWord::Name), ("/* not", CodeWord::Comment), ("done */", CodeWord::Comment)]);
```

After a change, read the changed lines again, and those after them until one starts as it did: the rest reads the same. A megabyte takes 3 to 9 ms. It knows words, strings and comments and not a language's grammar, so a word is sometimes taken for another kind.

To add a language, write its table in `src/languages.rs` and put it in `ALL`.

## Tests

VS Code's own cases for its editor run against it (`tests/vscode`, Microsoft's, MIT; its `README.md` lists those left out and why), and random keys on random texts (`tests/random.rs`): whatever is pressed, undo goes back to the start.
