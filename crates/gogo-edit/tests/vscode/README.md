# VS Code's cases

310 cases of VS Code's editor, from thirteen of its test files (commit of December 2026), run on `TextEdit`. Most were turned into Rust by a script and kept as they are; the name of a test is the name VS Code gives it, so its issue number finds the story behind it.

| Here | VS Code's file |
|---|---|
| `cursor.rs`, `typing.rs` | `cursor.test.ts` |
| `words.rs` | `wordOperations.test.ts` |
| `carets.rs` | `multicursor.test.ts`, `bracketMatching.test.ts`, `cursorUndo.test.ts` |
| `line_ends.rs`, the deleted lines in `lines.rs` | `linesOperations.test.ts` |
| `lines.rs` | `moveLinesCommand.test.ts`, `copyLinesCommand.test.ts`, `shiftCommand.test.ts` |
| `comments.rs` | `lineCommentCommand.test.ts` |
| `places.rs` | `editableTextModel.test.ts` |
| `indent.rs` | `textModel.test.ts` |

## On purpose otherwise

- **An emoji goes whole with one Backspace.** VS Code takes a family apart, one person a press (`issue #99629`, its second case).
- **Spaces after the caret do not start a new line.** Enter in `call(a,| b)` puts `b)` at the new line's start; VS Code keeps the space (`issue #111128`, its expected text changed).
- **A bracket typed right before a string gets no closing one:** it is meant to go around the string. VS Code does so in TypeScript and not in other languages (the tables of `open_parens_default`).
- **Quotes do not close in a comment** (one place in the table of `autoclosingpairs_quote`).
- **A folded line's lower rows start at the edge,** not under its indentation (`issue #144041`, its places changed).

## Left out, because gogo has no such thing

- Typing over letters (the Insert key): "Overtype Mode", 6 cases.
- Rules written as a language's own regular expressions: "indentation rules", "onEnter rules", `beforeText` of a pair, about 30 cases of `cursor.test.ts`, 5 of `moveLinesCommand.test.ts`, 2 of `shiftCommand.test.ts`. gogo goes by brackets and by a language's `deeper_after`.
- Settings that turn a behavior off or choose another: `useTabStops`, `trimAutoWhitespace`, `autoClosingBrackets`, `autoSurround`, `multiCursorPaste`, `stickyTabStops`, `insertSpace`, `ignoreEmptyLines`.
- Commands with no key on Windows: sorting, joining, reversing and transposing lines, changing case, removing brackets, selecting to a bracket, moving by a half line or by blank lines, deleting a word from inside, the `WordStart`, `WordEnd` and `Accessibility` ways to go by words.
- Words of Chinese and Japanese told apart by a dictionary (`Intl.Segmenter`).
- "Select the next one" by what the Find box says, and its settings: most of `multicursor.test.ts`.
- A box of carets made with the keyboard.
- The events, the saved state and the extensions of VS Code; a text of two editors at once; changing a file's line ends.
- Comments of two languages in one file (JSX).
- A pair inside a pair (`(*` and `(`).
