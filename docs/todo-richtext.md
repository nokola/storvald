# Rich text — how a text with looks, pictures and widgets is written, kept and laid out (2026-12-09)

**Why this file exists.** A Label shows one text in one font, one size
and one color. The user wants rich text, and opened this talk on
2026-12-09 with five goals and one idea for the written form. This file
holds the goals, every idea with what speaks for and against it, and
the points the user has to rule on. It serves the rule that a design
change is agreed with the user before it is built: every point the user
has not agreed to is marked PROPOSED and stays unbuilt.

**How it was produced.** From the user's message of 2026-12-09 (quoted
below) and the design text of 2026-12-08 (a Label made of `Run`
children; kept outside this repository until agreed). Read the same day:
gogo's value kinds and its Translations section in
[REFERENCE.md](REFERENCE.md); the text engine (`crates/gogo-text`); the
draw command for a text (`Draw::Text` in `crates/gogo-ui/src/draw.rs`);
the source of parley 0.14, the engine's library (`builder.rs`,
`inline_box.rs`, `editing/`); Zed's source on GitHub for its rope, its
text runs and its display layers. NOT done: nothing is built, nothing
is measured for this file, no library was tried.

**Sources of truth.**
- gogo's grammar: [gogo-spec.md](gogo-spec.md), [REFERENCE.md](REFERENCE.md).
- What the engine does today: `crates/gogo-text/src/lib.rs` and
  `parley_parts.rs` (a text of 64 bytes or more keeps its lay-out,
  breaks its lines again at a new width, and makes glyphs only for the
  lines in view).
- The start and frame costs this must not raise: [todo-perf.md](todo-perf.md)
  and `perf/expected_counts.txt`.

Statuses: <span style='color:red'>TODO</span> /
<span style='color:lightgreen'>DONE</span> /
<span style='color:deepskyblue'>DECIDED</span> /
<span style='color:orange'>LATER</span> (deliberate future work) /
<span style='color:gray'>CUT</span> (decided against).
Flip TODO→DONE keeping the original text; the resolution goes in an indented
sub-line. A point marked PROPOSED is Claude's and not agreed.

## The goals

The user, 2026-12-09:

1. "Fast - high performance, low/no alloc, fast startup"
2. "rust-y ergonomics - easy to read/write/maintain, no hidden state.
   both in gogo and in rust"
3. "Support for short texts e.g. labels with color embedded images etc.
   Support for large texts (MBs+ maybe GB), including editing
   potentially. Support embedded images and widgets/controls"
4. "Great translation support"
5. "potentially others I missed"

For goal 5, PROPOSED by Claude, not agreed:

6. **A plain Label costs what it costs today.** The same draw command,
   the same counts in `perf/expected_counts.txt`, a page's file with no
   rich text compiles to the same bytes.
7. **Text a program did not write never turns into a look, a widget or
   a handler.** A file name with a star in it, or a reply from a
   server, shows its letters. Marks are read only in what the author
   wrote in a `.gogo` file or built in Rust.
8. **A text that grows lays out its last paragraph alone** (a reply
   that arrives word by word).
9. **Mistakes are build errors.** A place with no part, a part with no
   place, a translation that lost a place: the build says so.
10. **Right-to-left and mixed text stay right.** An English file name
    inside an Arabic sentence does not scramble the sentence.
11. **Nothing built now closes off** selecting and copying a text, a
    screen reader reading a sentence as one, and an editor.

## Overview

| Title | Pri | Status | Class | If left as-is (what the user hits) |
|---|---|---|---|---|
| RT1: How a rich text is written in a `.gogo` file | P1 | <span style='color:deepskyblue'>DECIDED</span> way C, `text=rich"…"`, one quote or three and more for every string, `**bold**`, `{$value}`, `Run`, `[words](name)` (the user 2026-12-09); `*italic*` (the user 2026-12-12); counts not in the first build (RT3); built 2026-12-12 overnight (RT11 step 3); taps on a `Run` and `{name}` built overnight (step 4, RT10 and RT4) | DESIGN | no bold word, link or picture in a sentence; a sentence is several Labels in a Row that do not wrap as one |
| RT2: How one paragraph is kept in memory | P1 | <span style='color:lightgreen'>DONE</span> 2026-12-12; <span style='color:deepskyblue'>DECIDED</span> 2026-12-12 (the user): one string and runs, each rich text with its own looks; built 2026-12-12 overnight (RT11 step 2); GitHub's counts of the fix (`958f2c5`) within 0.1 % but one; starting the program 0.35 % dearer and a plain label's draw 5 % slower accepted by the user 2026-12-12; was TODO | DESIGN | every later part (lay-out, draw, taps, code) is built on it |
| RT3: How a sentence with parts is translated | P1 | <span style='color:deepskyblue'>DECIDED</span> 2026-12-12 (the user): as proposed, counts not in this build; built 2026-12-12 overnight (step 3); PENDING - a picture test in a right-to-left language (no font for it yet); was TODO | DESIGN | a sentence cut into pieces is translated piece by piece and reads wrong in languages with another word order |
| RT4: A picture or a widget inside a line | P2 | <span style='color:deepskyblue'>DECIDED</span> 2026-12-12 (the user): as proposed; built 2026-12-12 overnight (step 4); a box written more than once and a box in a rich text code writes built 2026-12-12; GitHub's runs of `48e6a0c` and `0b76f48` read (a compile's rise fixed in `1654d05`, the list page's open in `5d3bf10`); was TODO | DESIGN | "Press ✓ to save" with the app's own picture cannot be written |
| RT5: Rich text from Rust | P2 | <span style='color:lightgreen'>DONE</span> 2026-12-12; <span style='color:deepskyblue'>DECIDED</span> 2026-12-12 (the user): with RT2, looks in each rich text; built 2026-12-12 overnight (step 2): `set_rich`, `append_rich`, `rich_of`; a look by a style's name built overnight (step 3): `style_look`; GitHub's run of it red for `set_screen`, fixed in step 4; GitHub's run after the fix green (`2480e57`); `TextLook` renamed `TextFormat` (the user's idea) and a format that names its style (`TextFormat::of_style`) built 2026-12-12, GitHub's run green (`1c57e09`); was TODO | DESIGN | a reply or a file read at run time shows as plain text |
| RT6: What the engine keeps, and what a look may cost | P1 | <span style='color:lightgreen'>DONE</span> 2026-12-12; <span style='color:deepskyblue'>DECIDED</span> 2026-12-11 (the user: "yes, build RT6 as proposed"); built 2026-12-11: a short label laid out once for its measures and its draw, a lay-out that answers every width that breaks its lines the same, `#bold` and `#italic` out of a lay-out's key; the user 2026-12-11 picked groups of paragraphs of a few KB (open point 12), built 2026-12-11; PENDING - how long kept lay-outs live: measured 2026-12-11 (today's rule makes a scroll of a long text wait 229 ms); the user 2026-12-12: build the proposed rule (drop by use), built 2026-12-12; GitHub's run of `6f3c2fc` green; was TODO | DESIGN | a hover on a link, or one new word, lays a whole text out again |
| RT7: A long text: megabytes, maybe gigabytes | P2 | <span style='color:deepskyblue'>DECIDED</span> 2026-12-12 (the user): the list of blocks, built with RT9 overnight (step 5); the user 2026-12-09: gigabytes are left room for, megabytes are built; the user 2026-12-13: a `Document` kind "sounds good", the other shapes asked for, then "yes per your proposal, build"; the read-only `Document` built 2026-12-13 (step 1); selecting and copying built 2026-12-13 (step 2); pictures built 2026-12-13 (step 3, P1 to P7); PENDING - other blocks (P8), editing (RT8); tables and a line through words built 2026-12-13 (P8); was TODO | DESIGN | a big file is laid out whole before its first line shows |
| RT8: Editing | P2 | <span style='color:orange'>PENDING</span> - the user's review of the names and the choices; steps RT8.1 to RT8.5 built 2026-12-19 (Claude) after the user's "go" | DESIGN | an Input is one line of plain text |
| RT9: Markdown and other text made at run time | P2 | <span style='color:deepskyblue'>DECIDED</span> 2026-12-12 (the user): as proposed, `pulldown-cmark`; the reader in gogo, its feature on by default; the formats' defaults in gogo; the reader built 2026-12-12 (`read_markdown`, `Blocks`, `write_rich`); a Label that shows Markdown (`markdown=true`, `set_markdown`) built 2026-12-12 (`7278c91`); a press on a link built 2026-12-12 (`7bb5932`); GitHub's run of `fa57a44`: tests passed, perf red, causes in todo-perf.md PF17; the view of the blocks in view built 2026-12-13 (the `Document`, RT7); PENDING - a theme word for code's font, one mark language for a file and code built 2026-12-12 (the user's yes), GitHub's run green (`cad5f43`); the user's review 2026-12-13: `Run h2` stays (the user: A), a style that holds it PROPOSED; a picture as a part of the text DECIDED (the user: "build c"), built 2026-12-13 with the `Document` (RT7 step 3), the web client `ureq` with `aws-lc-rs` (the user); the looks' keyword `text_theme` DECIDED 2026-12-13 (the user) and built 2026-12-13, part `Run`s gone (the user: "Drop it"), code's font is a text theme's `code font=`; was TODO | DESIGN | a Markdown file and an AI's reply show their stars |
| RT10: A tap on a part of a text | P2 | <span style='color:deepskyblue'>DECIDED</span> 2026-12-12 (the user): as proposed; the user 2026-12-09: a `Run` takes `url=` for a hyperlink; built 2026-12-12 overnight (step 4); GitHub's runs read, the list page's open accepted (the user 2026-12-12); `url=` with `on:activate=` and `event.prevent_default()` built 2026-12-12, GitHub's run green (`1c57e09`); links code writes and `on:run_activate=` built 2026-12-12 (`7bb5932`); GitHub's run of `5176b98`: tests passed, perf red, cause in todo-perf.md PF17; PENDING - Tab and Enter on a `Run`, a look for code's links, a link and its address in one call built 2026-12-12 (`7188476`); was TODO | DESIGN | a link in a sentence is a Button between two Labels |
| RT11: Order of building | P2 | <span style='color:deepskyblue'>DECIDED</span> 2026-12-12 (the user): steps 2 to 5 in order, built overnight 2026-12-12; was TODO | DESIGN | — |
| RT12: Storvald as a viewer and an editor of code and rich text | P2 | <span style='color:red'>TODO</span> the user 2026-12-11: "Not sure when exactly"; kept in view for every point | DESIGN | Storvald's window cannot show a source file to read, select and copy from |
| RT13: Pictures and previews inside code | P3 | <span style='color:red'>TODO</span> the user 2026-12-11: an idea, its spelling "likely not final"; kept in view for every point | DESIGN | a comment that names a picture shows as its letters |
| RT14: Bold and italic are drawn, not laid out | P3 | <span style='color:orange'>PENDING</span> - a family of separate files under one key, and a system family's own bold; a variable font file's own bold and italic built 2026-12-13 (Claude), the user: "yes, build it - variable fonts first, auto room"; the user 2026-12-13, on `font_family`: "is there some ergonomic/consolidation thing to do? I feel like we added a bunch new keywords" (Claude answers, not agreed yet); the user 2026-12-12: "ok for now", look into it if needed; the user 2026-12-13: to be talked over after RT18 and RT20 are built (a real bold face from the system's fonts or a bundled one), with RT19 | DESIGN | bold words sit a little tighter than a font's own bold face would set them |
| RT15: A value's isolate marks in the text code reads | P3 | <span style='color:lightgreen'>DONE</span> 2026-12-12; <span style='color:deepskyblue'>DECIDED</span> 2026-12-12 (the user): the ideal way, isolation in the layout; built 2026-12-12 (`TextFormat::is_isolated`), GitHub's run green (`1c57e09`); was TODO | DESIGN | `text_of` returns two invisible letters around a sentence's value; a test that compares words fails |
| RT16: A Label's first Markdown shows a frame late | P2 | <span style='color:lightgreen'>DONE</span> 2026-12-13; <span style='color:deepskyblue'>DECIDED</span> 2026-12-13 (the user): build the fix; found 2026-12-13 while checking pictures; was TODO | BUG | for one frame after code first shows Markdown on a Label, the Label keeps its old words and size |
| RT17: A Row is as tall as its wrapping Label measured with no width | P2 | <span style='color:lightgreen'>DONE</span> 2026-12-13; <span style='color:deepskyblue'>DECIDED</span> 2026-12-13 (the user): build the fix; found 2026-12-13 while checking pictures; GitHub's run of `42825b3`: tests passed, perf red (a page's first frame 3 to 7 % dearer), cause in todo-perf.md PF17; was TODO | BUG | a Label with a picture in a Row stands as tall as the whole picture, with empty room under the smaller picture it shows |
| RT18: Drawn bold smears small letters | P2 | <span style='color:lightgreen'>DONE</span> 2026-12-13; <span style='color:deepskyblue'>DECIDED</span> 2026-12-13 (the user): the outline bold, FanRust's text tool included; found 2026-12-13 in Storvald's skills page; was TODO | BUG | at 14 px a bold word's letters are a pixel taller and wider all round, the holes in "e" and "a" filled in |
| RT19: A word that turns bold keeps its width | P2 | <span style='color:lightgreen'>DONE</span> 2026-12-14 (Claude) with RT26; was PENDING - a `Run` a `when` turns bold, and a wrapped text's lines (RT26); a box a `when` turns bold keeps its room, built 2026-12-13 (Claude), the user: "yes, build it - variable fonts first, auto room"; the user 2026-12-13: "what's best ergo wise? rust-y performant and maintainable?" (Claude answers, not agreed yet); the user 2026-12-13: an idea, to be talked over after RT18 and RT20 are built, with RT14 | DESIGN | with a real bold face, a tab whose words turn bold when picked grows, and pushes or overlaps the tab beside it |
| RT20: Rich text has no recipe, no example to run and no card | P2 | <span style='color:lightgreen'>DONE</span> 2026-12-13; <span style='color:deepskyblue'>DECIDED</span> 2026-12-13 (the user): build the tour's Text page, the recipes and the cards; a web picture left out of the sample (tests use no network); was TODO | DOC | a reader learns rich text, Markdown, text themes and the Document only from REFERENCE.md; nothing shows them running |
| RT21: Code in Markdown is not in a monospace font | P3 | <span style='color:lightgreen'>DONE</span> 2026-12-13; Roboto Mono is under the SIL Open Font License 1.1, not Apache 2.0 (<span style='color:deepskyblue'>DECIDED</span> by Claude 2026-12-13, for the user's review); <span style='color:deepskyblue'>DECIDED</span> 2026-12-13 (the user): build as proposed; was TODO PROPOSED by Claude 2026-12-13 | DESIGN | in Storvald's skills page, columns lined up with spaces inside a code block do not line up |
| RT22: A task's box in Markdown is a letter most fonts lack | P2 | <span style='color:lightgreen'>DONE</span> 2026-12-13; its size and its bullet <span style='color:deepskyblue'>DECIDED</span> by Claude 2026-12-13, for the user's review; <span style='color:deepskyblue'>DECIDED</span> 2026-12-13 (the user): build as proposed, gogo draws the box itself; found 2026-12-13 by Claude in the tour's Text page; was TODO | DESIGN | `- [ ] a task` shows an empty box where its box should be, in any program whose fonts have no ☐ (Roboto has none) |
| RT23: A picture the build holds never shows in a TurboDot text | P1 | <span style='color:lightgreen'>DONE</span> 2026-12-13; found 2026-12-13 by Claude in the tour's Text page; was TODO | BUG | `![Hills](res://ui/pictures/hills.png)` in Markdown, or in a `rich"…"` text, shows empty room where the picture should be |
| RT24: The storvald crate's license names no font license | P3 | <span style='color:lightgreen'>DONE</span> 2026-12-13 (Claude): `storvald`'s own `license = "(MIT OR Apache-2.0) AND OFL-1.1"`; DECIDED 2026-12-13 (the user): "RT24 - fix"; found 2026-12-13 by Claude | DESIGN | crates.io shows "MIT OR Apache-2.0" for `storvald`, whose package holds Roboto Mono under the SIL Open Font License 1.1 |
| RT25: A task's box is no Check | P2 | <span style='color:lightgreen'>DONE</span> 2026-12-13 (Claude): a Markdown task is a `Check`; `on:task_toggle=` hears its tap (`TaskToggle`); the user DECIDED 2026-12-13: drop `task color=` and `corner_radius=`, build the Check path; found 2026-12-13 by Claude | DESIGN | a Markdown task's box can't be restyled as the app's checkboxes are, ticked with a tap, or hit easily with a finger (a 12 px square) |
| RT26: Words still move inside a kept room in two cases | P3 | <span style='color:lightgreen'>DONE</span> 2026-12-14 (Claude): a `Run` keeps each word's bold room, a wrapped text takes its bold look's lines; the user DECIDED 2026-12-14: "case 1 go with B, case 2 go with proposed rule"; was TODO, found 2026-12-13 while RT19 was built | DESIGN | a link in a sentence whose `when hovered` turns it bold pushes the words after it; a wrapped Label a `when` turns bold may move a word to the next line, inside a box that does not change |
| RT27: A task's Check sits off its line of words | P2 | <span style='color:lightgreen'>DONE</span> 2026-12-13 (Claude): the box's middle at the middle of the capital letters, and placed from where its line's letters are rounded to; was TODO; the user 2026-12-13, on the tour's Text page: "The rectangles for the control don't seem baseline aligned and alignment may be off based on line"; "fix all" | BUG | in a Markdown task list, a task's box sits a little lower or higher beside its words, and not by the same amount on each line |
| RT28: A tap on a task's words does not tick it | P2 | <span style='color:lightgreen'>DONE</span> 2026-12-13 (Claude): a tap on a task's words ticks it (`Tap::Task`); was TODO; the user 2026-12-13: "Clicking 'a task done' should check/uncheck its task. Right now only clicking the small checkbox does it"; "fix all" | DESIGN | in a Markdown task list, only a tap on the small box ticks a task; a tap on the task's words does nothing |
| RT29: The mouse shows no hand over a link, and the tour's Markdown links have no underline | P2 | <span style='color:lightgreen'>DONE</span> 2026-12-13 (Claude): the hand over a link's words (`MouseCursor`), the tour's links underlined; the cursor in a real window is for the user's eyes; was TODO; the user 2026-12-13: "undeline hyperlinks, change mouse cursor to 'hand' (appropriate for the OS)"; "fix all" | DESIGN | over a link the mouse stays an arrow; in the tour's Text page the Document's links are colored and not underlined |
| RT30: A page cannot say which cursor the mouse shows over a box, and the mouse shows no text cursor over words it can select | P3 | <span style='color:red'>TODO</span> PROPOSED by Claude 2026-12-13, not agreed: a `cursor=` word (`cursor=hand`, `text`, `arrow`), and the text cursor by itself over an Input and a Document's words | DESIGN | over a field or a text the reader can select the mouse stays an arrow; a page cannot give a custom button the hand |
| RT31: Alt and a drag makes a box of carets from the press | P2 | <span style='color:lightgreen'>DONE</span> 2026-12-22 (Claude); DECIDED 2026-12-22 (the user); asked for by another project: "like Notepad++" | DESIGN | Alt and a drag over four lines selects running text, not a column; a box needs a click first, then Shift+Alt and a drag |
| RT32: A Document whose lines do not fold (`wrap=false`) | P2 | <span style='color:lightgreen'>DONE</span> 2026-12-22 (Claude); DECIDED 2026-12-22 (the user); asked for by another project; part of RT12 | DESIGN | a long line of code goes on in the next row, and nothing turns that off |
| RT33: A row of thousands of letters is laid out and walked whole | P3 | <span style='color:red'>TODO</span> found 2026-12-22 (Claude), measured with RT32 | DESIGN | a file of 1 MB in one line opens in 0.1 s, and its scroll costs 4 ms a frame |
| RT34: A box of carets puts some of them at the ends of their lines | P1 | <span style='color:lightgreen'>DONE</span> 2026-12-23 (Claude); found by another project, a note-taking app | BUG | Alt and a drag straight down three lines: some carets jump to the line ends, and what is typed goes there |
| RT35: A text that changes while the mouse drags stops the program | P1 | <span style='color:lightgreen'>DONE</span> 2026-12-23 (Claude); one found by another project, one by Claude while looking | BUG | Backspace while the button is down, then a move of the mouse: the program is gone |
| RT36: Far down a long text the rows lie too close or too far apart, and each costs a count of all lines | P2 | <span style='color:lightgreen'>DONE</span> 2026-12-23 (Claude), found while looking into RT34 | BUG | after about 880,000 lines, rows of 19 points are 20 apart; with one very long line in the file, a page down costs 9 ms |
| RT37: A letter in a text of 100 MB costs 11 ms | P2 | <span style='color:lightgreen'>DONE</span> 2026-12-23 (Claude); the user: "Do all 1 2 and 3 now" | PERF | typing in a very large file lags |
| RT38: The text itself is one string, and the scroll offset counts to 16 million exactly | P3 | <span style='color:red'>TODO</span> found 2026-12-23 (Claude), the rest of RT36 and RT37 | DESIGN | a letter in 100 MB still costs 4 ms, the first one after a jump 30 ms; past 880,000 lines the view scrolls in steps of 2 points |

## The points

- P1 · <span style='color:deepskyblue'>DECIDED</span> · **RT1: How a rich text is written in a `.gogo` file.**
  gogo today: a displayed text is a quoted string with an optional
  translation key (`text="new stroke"/newStroke`); `{` opens a node's
  children; `[ ]` is a list value; `$name` is a value of the page or a
  widget parameter; a brace inside a string is a brace. Strings have no
  places for values and do not span lines ("Not in v1" in REFERENCE.md).
  USER SEES: today, two Labels and a Button in a Row where one sentence
  with a bold word and a link is meant.

  Six ways. The same sentence in each: a bold file name, a "Draft"
  badge, a link with a folder picture, a progress bar.

  **Way A, the user's idea (2026-12-09): the sentence in brackets, each
  part written where it stands.**

  ```gogo
  Label saved wrap=true, font_size=16, font_color=$ink [
      Saved to **{file_name}** [Draft](Badge bg=$surface) in your
      [{Icon("folder", size=14)} {folder_name}](Link on_click=open_docs, color=$accent)
      folder. Progress: {ProgressBar(value=0.75, width=60, height=12)}
  ]
  ```

  - For: it reads as the sentence it shows, in reading order. Nothing is
    cut into pieces. `**`, `[words](…)` and `{value}` are known from
    Markdown and from format strings. A link that holds a picture and a
    name nests with no extra line.
  - Against, 1: **a translator's sentence would carry the parts' looks
    and handlers** (`Badge bg=$surface`, `on_click=open_docs`,
    `ProgressBar(value=0.75, …)`). Thirty languages would repeat them,
    and a translator can break them. The build could cut them out and
    number the places (`[Draft]{1} … {4}`), but numbers move when the
    English sentence is edited. Names are needed anyway.
  - Against, 2: **a node gets a second spelling.** `ProgressBar(value=0.75,
    width=60)` beside gogo's `ProgressBar bar value=0.75, 60x12`. A node
    written inside the sentence has no name (code cannot reach it), no
    `when` states and no children.
  - Against, 3: **`[Draft](Badge …)` does not say whether Badge is a box
    or a look on letters.** A box (padding, round corners) is never
    split between two lines; a look on letters is. The spelling is the
    same for both.
  - Against, 4: a text with no quotes needs new reading rules (what a
    line end and the indent mean, where the translation key goes), and
    brackets get a second and a third meaning beside the list value.

  **Way B (Claude, 2026-12-08): `Run` children.**

  ```gogo
  Label saved wrap=true, font_size=16, font_color=$ink {
      Run text="Saved to "
      Run text=$file_name, bold=true
      Run text=" in your "
      Run docs .Link text=$folder_name, on:activate=OpenDocs
      Run text=" folder."
  }
  ```

  - For: no new grammar. Every piece is a node: a name, a style, `when`
    states, a handler, reached from code.
  - Against: the sentence is cut into pieces and no longer reads as a
    sentence. A translator gets pieces. Spaces live at the ends of
    strings. It is the longest to write.

  **Way C (Claude, 2026-12-09, PROPOSED): one sentence with named
  places, the parts as children.** Way A's sentence, way B's parts.

  ```gogo
  Label saved wrap=true, font_size=16, font_color=$ink,
        text=rich"Saved to **{$file_name}** {draft} in your [{folder_icon} {$folder_name}](docs) folder. Progress: {progress}"/saved_to {
      Badge draft text="Draft"/draft, fill=$surface
      Run docs .Link on:activate=OpenDocs
      Icon folder_icon source=folder, size=14
      ProgressBar progress value=0.75, 60x12
  }
  ```

  - `{$file_name}` shows a value. Its text is never read for marks.
  - `{draft}` is the place of the child named `draft`: a box in the
    line, never split.
  - `[words](docs)` gives its words the look and the handler of the
    `Run` named `docs`. The words break between lines as any words.
  - `**words**` is bold; nothing else of Markdown is read (open point 3).
  - The German text of `saved_to` is one sentence with the same names in
    its own order: `"**{$file_name}** wurde im Ordner [{folder_icon}
    {$folder_name}](docs) gespeichert {draft}. Fortschritt: {progress}"`.
  - For: the sentence reads as a sentence; a translator gets one
    sentence with names only; every part is an ordinary node with one
    spelling; a box and a look are told apart by their spelling (`{x}`
    against `[words](x)`); the build checks names both ways.
  - Against: two places to read, the sentence and the parts under it.
    A sentence with many parts is a long line (open point 2).

  **Way D: marks inside an ordinary `text=`** (`text="Saved to
  **notes.md**"`). Against: what the stars mean is hidden in a plain
  string, and a user's own text with a star changes its look. Way C's
  word `rich` before the string is what makes it visible.

  **Way E: nested parts, as WPF's `TextBlock` or Flutter's `TextSpan`**
  (`Bold { … }`, `Link { Icon; "words" }`). For: nests to any depth.
  Against: the longest form, and a tree of small parts in memory that
  has to be made flat before it is laid out. A translator gets pieces.

  **Way F: Markdown read at run time** (`Markdown text=$reply`). Right
  for text that arrives at run time (RT9). Not for a label an author
  writes: no widget, no handler, no build check.

  | | Reads as a sentence | One translated sentence | Parts are ordinary nodes | New grammar | Untrusted text stays plain |
  |---|---|---|---|---|---|
  | A, the user's | yes | no (carries looks) | no (second spelling) | much | by rule |
  | B, `Run` children | no | no | yes | none | yes |
  | C, sentence + parts | yes | yes | yes | little | yes |
  | D, marks in `text=` | yes | yes | no | little | NO |
  | E, nested parts | no | no | yes | some | yes |
  | F, Markdown at run time | yes | yes | no | none | yes, no widgets |

  PROPOSED by Claude, not agreed: way C for what an author writes, way F
  for text made at run time, and way B's `Run` children still legal for
  a Label built row by row.

  Open, the user's to rule:
  1. Way A, B or C (or another).
  2. How the sentence is spelled when it is long. Three spellings of the
     same thing: the word `rich` before a string (above); the user's
     bracket block over several lines, with names in place of the
     parts; a property of its own (`rich="…"`). A block needs a rule for
     line ends (PROPOSED: a line end with its indent is one space).
  3. Marks beside `{place}` and `[words](name)`: `**bold**` and
     `*italic*` only (PROPOSED), or none (bold is `[words](b)` with a
     `Run b bold=true`), or more of Markdown.
  4. A value straight in the sentence (`{$file_name}`), or every value
     through a named `Run`.
  5. The keyword for a look on letters: `Run` (WPF's word) or `Span`
     (the web's). PROPOSED: `Run`.
  Seen elsewhere: Slint, the one other UI language with a compiler,
  writes a marked text as `@markdown("…")` on a `StyledText` (since
  2026). The marks are announced by a word before the string, as way
  C's `rich` does; it has links, and no widget in a line.
  Check: the compiler's tests for each error (a place with no part, a
  part with no place, a mark with no end), and a picture test of the
  sentence above at three widths.
  DESIGN, confidence medium.
  - DECIDED 2026-12-09 (the user): "I like way C you proposed,
    thanks!" and "I like the text=rich"..." as well". So: one sentence
    with named places, the parts as children (open point 1), spelled
    with the word `rich` before the string (open point 2). The bracket
    block and a property of its own are not picked.
  - Not ruled one by one, and taken as way C's example shows them
    until the user says otherwise: `**bold**` (point 3), a value
    straight in the sentence as `{$name}` (point 4), the keyword `Run`
    (point 5), `[words](name)` for a look on words (point 7).
  - The user's idea the same day, open point 10: "perhaps allow also
    rich""..."" and rich"""...""" any number of quotes to encode "
    without escaping". PROPOSED by Claude on it, not agreed:
    - **One quote, or three and more; never two.** `""` is the empty
      string today, so two quotes cannot open a text. C# has the same
      rule for the same reason.
    - A string opened with N quotes ends at N quotes. Fewer than N
      quotes inside it are text. Nothing else changes: `\n`, `\{` and
      the `/key` after it stay as they are.
    - **For every string, not for `rich` alone.** `text="""Say "hi"
      now"""/sayHi` reads the same way. One rule for a string's ends,
      and `rich` stays one word with one meaning.
    - **A string of three or more quotes may go over several lines**; a
      line end with the next line's indent is one space. This is the
      long sentence's spelling, with no bracket block.
    - The other spelling for the same need is Rust's own:
      `rich#"Say "hi" now"#`. Not proposed: quotes alone are what C#,
      Swift, Kotlin and Python writers know, and gogo's `#` already
      starts a color.
  - DECIDED 2026-12-09 (the user), open point 10: "quote rule - yes
    either one or 3 or more, supported for every string, and several
    lines supported - all as you suggested".
  - DECIDED 2026-12-09 (the user), open points 3 and 4: "**bold**
    {$value} - ok". `*italic*` was not named and stays open.
  - DECIDED 2026-12-09 (the user), open points 5 and 7, after asking
    what a `Run` and `[words](name)` are: "Run and hyperlink support
    as you suggested - sounds good". So the keyword is `Run`: a child
    line that draws nothing and gives the words the sentence marks
    with its name a look, states and a tap. And `[words](name)` marks
    those words in the sentence. Hyperlinks: RT10.
  - What RT1 holds now, in one place:

    ```gogo
    Label terms wrap=true,
          text=rich"""
              By continuing you accept the [terms of use](terms).
              Saved to **{$file_name}** {draft}.
          """/acceptTerms {
        Run terms .Link url="https://example.com/terms"/termsUrl
        Badge draft text="Draft"/draft
    }
    ```

    - `rich` before a string: the string is read for marks.
    - A string opens with one quote, or with three or more, and ends
      at as many; this holds for every string. Three or more may go
      over several lines; a line end with the next line's indent is
      one space.
    - `{$value}` shows a value, never read for marks. `{name}` is the
      place of the child `name`, a box in the line. `[words](name)`
      gives words the `Run` named `name`. `**words**` is bold.
    - Still open: `*italic*`, counts (point 6).
  - DECIDED 2026-12-12 (the user), asked before a night of building:
    `*italic*` is read in a rich string, beside `**bold**` (point 3).
  - DECIDED by Claude 2026-12-12 (overnight), for the user's review,
    found before building step 3:
    - **A string of three or more quotes over several lines**: a line
      end right after the opening quotes is dropped, and so is the last
      line end, with its indent, before the closing quotes. Spaces at the
      end of a line are dropped. An empty line is a line break in the
      text (`\n`). Every other line end, with the next line's indent, is
      one space (as RT1 has it).
    - **`\{`, `\}`, `\*`, `\[` and `\]` are escapes in every string**,
      each its own letter. RT1 took `\{` as one that exists; it did not.
      In a plain string they change nothing, so a string that gets
      `rich` before it keeps its meaning.
    - **In a rich string every mark letter is a mark**: a `*`, `[`, `]`,
      `{` or `}` that opens or closes nothing is a build error that names
      its escape. Markdown's rule (a star with a space after it is a
      star) is not used: one rule, checked at build.
    - **`***words***` is bold and italic**; marks nest; a mark ends
      before the sentence ends and before the `]` of a part it is in.
    - **A sentence's built rich text lives in the page**, beside the
      ones code writes (`Page::rich_texts`), so a renderer reads both
      one way. `frame_retained` takes the page as `&mut Page` and builds
      a sentence again when its language, the theme variant, a value it
      shows or a look of its `Run`s changed (a breaking change: every
      host's call writes `&mut page`). The other way was to keep built
      sentences in the runtime and hand them to every renderer beside
      the page.
    - **`{$name}` shows a widget's parameter, else a value of the page**
      (`$name = "…"` at the top of a file). Code writes a page value with
      `rt.set_theme_text(&mut page, THEME::name, "…")`, and every
      sentence and every `text=$name` that shows it follows at the next
      frame. A write costs one whole resolve: a text that changes every
      frame is `set_text` or `set_rich`.
    - **A `Run`'s words**: `font=`, `font_size=`, `font_color=`,
      `background=`, and new ones, `bold=`, `italic=` and `underline=`
      (`true` or `false`). A `Run` is a child of a Label whose text is
      `rich`, and nowhere else; it takes no room and draws nothing.
    - **A translation that does not read** (a name lost or added, a
      mark with no end) shows the English sentence when the program
      runs. A program's translation test calls
      `gogo_ui::check_translation(english, translated)`: the build does
      not see translation files.
    - **A value is kept apart by Unicode's isolate marks** (U+2068 before
      it, U+2069 after it), so `text_of` returns them with it.
    - **`{name}`, a child in the line, is a build error until step 4**
      (RT4) builds it.
  - Built 2026-12-12 by Claude (overnight, RT11 step 3), with RT3:
    - Strings (`ca60330`): one quote, or three and more, for every
      string; three and more over several lines; `\{ \} \* \[ \]`
      escapes in every string; G0089. Tests: `strings.rs` (7).
    - Sentences (`92244e8`): `rich"…"` is a token of its own, read by
      `crates/gogo-ui/src/sentence.rs` with no allocation. `Run` is a
      kind (`Kind::Run`), with three new words, `bold`, `italic` and
      `underline`. The page keeps each sentence (`Page::sentences`,
      `sentence_runs`, `sentence_values`), and the frame road builds it
      into its rich text (`frame_retained`, which takes `&mut Page`).
      `rt.set_theme_text` writes a page value. Build errors G2025 to
      G2031. The tour's help page shows a sentence.
    - The lexer reads the source in place (`dcf016b`). With the strings,
      compiling the perf suite's controls page cost 0.59 % more
      instructions on GitHub, all of it in the lexer. Reading in place,
      lexing that page costs 38 % fewer instructions than before the
      strings (597,000 to 369,000 on this PC), and compiling it makes
      262 fewer allocations (3,517 to 3,255).
    - Breaks: `Runtime::frame_retained` and `KeptFrame::frame_retained`
      take `&mut Page`; `StaticPage` has three new fields (a build's
      pages are emitted again); `Kind::Run`, `PropKey::Bold`, `Italic`,
      `Underline`, `Tok::Rich` and `AstValue::Rich` are new variants;
      `Runtime::text_of` returns the text a `text=$name` Label shows (it
      returned `None`); `rich_of` reads a sentence's rich text too.
    - Docs: REFERENCE.md "Rich text in a `.gogo` file (`rich"…"`)",
      gogo-errors.md G0089 and G2025 to G2031, the VS Code grammar
      (0.2.6, not published).
    - Tests: `rich_sentences.rs` (10), `lexer_letters.rs` (6),
      `sentence.rs`'s own (5), `rich_allocations.rs` (a sentence built
      again allocates nothing), the tour's
      `the_help_page_shows_its_sentence`. 21 rules broken one at a time,
      each red (15 of sentences, 6 of the lexer).
    - Storvald's full run 2,078 passed, its packages run 1,766 and
      FanRust's 2,754, all passed. The perf suite's counts the same but
      the compile's allocations above.
    - PENDING - `{name}`, a box in the line (step 4, RT4); `url=` and
      taps on a `Run` (step 4, RT10); GitHub's run of `dcf016b`.
    - GitHub's run of `dcf016b` (2026-12-12): compiling the controls
      page costs 8.1 % fewer instructions (3,237,511 to 2,974,194) and
      7.5 % fewer allocations. The perf job was red for the frames after
      a small change: a mouse move +0.71 %, a slider step +1.28 %, a text
      change +1.17 %, each about 800 instructions more, all of it in the
      draw's walk over nodes (`draw::walk`, +747). On this PC, built by
      Windows' compiler from the same code, the same function went the
      other way (−767), counted with the perf suite's own scenarios: its
      loop over the nodes to draw keeps a value in a register in one
      build and reads it from memory in the other. It is where the
      compiler put things, not more work. `Kind::Run` moved to the end
      of the kinds, so every kind keeps the number it had before step 3
      (it sat after `Label` and moved the 26 after it by one), in case that set
      the Linux build off. PENDING - GitHub's run after it.
    - PENDING - `{name}` (step 4, RT4); `url=` and taps on a `Run`
      (step 4, RT10); GitHub's perf run after `Kind::Run` moved.
    - GitHub's run of `fd95f68` (2026-12-12), `Kind::Run` at the end of
      the kinds: the three frames came back below what they cost before
      step 3 (under RT5). `url=` and taps on a `Run` built (step 4,
      under RT10). PENDING - `{name}` (step 4, RT4).
    - `{name}` built (step 4, under RT4).

- P1 · <span style='color:lightgreen'>DONE</span> · **RT2: How one paragraph is kept in memory.**
  Today a Label's text is one string id in the draw command
  (`Draw::Text { text: StrId, key: KeyId, font_size, color, … }`), and
  the engine's input is one string, one font, one size.
  USER SEES: nothing by itself; every other point rests on it.

  Three forms:

  - **A tree of parts** (Flutter's `TextSpan`, WPF's Inlines). Nesting
    is natural. Each part is an allocation, a walk follows pointers, and
    the tree is made flat for the shaper anyway.
  - **One string and a list of runs** (the user's "flat buffer +
    attribute spans"; Zed's `TextRun`, Apple's attributed string,
    Android's spans). A run is "the next N bytes have look K". Two
    arrays, no pointers; a compiled page hands them out as static data
    with no allocation; a key for the engine's kept lay-outs is a hash
    of the two arrays. An insert moves the later runs, which is cheap
    inside ONE paragraph and costly for a whole long text (so RT7 keeps
    a long text as many paragraphs).
  - **The marked string itself, read at every use.** Smallest, and read
    again at every lay-out. Not proposed.

  PROPOSED by Claude, not agreed: the second form, for ONE paragraph:

  ```rust
  // A sketch, not built. Every name is a proposal.
  pub struct RichText {
      text: String,             // a box in the line is U+FFFC, one char
      runs: Vec<TextRun>,       // in order, covering the whole text
      boxes: Vec<InlineBox>,    // one per U+FFFC, in order
  }
  pub struct TextRun { len: u32, look: LookId }   // 8 bytes
  ```

  - A **look** is a row of a table the page owns (font, size, weight,
    slant, color, underline, background, handler). A run names its look
    by a 16-bit id, so a run is 8 bytes and two runs with one look share
    it.
  - This is the input parley takes as it is: `StyleRunBuilder` takes a
    table of styles and `(style, range)` runs, and `InlineBox` is a box
    at the byte of a U+FFFC (`parley-0.14.0/src/builder.rs`,
    `inline_box.rs`). No tree is built on the way.
  - A borrowed form (`RichStr<'a>`: a `&str` and two slices) is what the
    compiler's static data and a caller's own buffers are handed over
    as, the way `&str` stands beside `String`.
  - A plain Label keeps `Draw::Text` and its string id. A rich one gets
    a draw command of its own, so the plain road pays nothing.
  Check: the perf suite's counts for the pages without rich text stay
  as `perf/expected_counts.txt` has them; a rich Label's steady frame
  allocates nothing.
  DESIGN, confidence high for the form, medium for the names.
  - DECIDED 2026-12-12 (the user): the second form, one string and a
    list of runs, as proposed. Asked where the looks live, the user
    picked "in each rich text": a rich text carries its own small table
    of looks (font, size, bold, italic, color, underline, background),
    so it stands alone from Rust and in a test with no page; the
    compiler hands it out as static data; a `.gogo` style is copied in
    by its name. The other choices were the page's table and a table
    of the engine's.
  - DECIDED by Claude 2026-12-12 (overnight), for the user's review,
    found while building step 2:
    - **A rich text is a value of its own** (`Value::VRich`), written to
      `text=` as a plain text is; the page keeps the rich texts
      (`Page::rich_texts`), as it keeps its strings. A rich text shows on
      a Label only in this build: `set_rich` on another kind stops the
      program, as a write of the wrong kind does today.
    - **A look's `None` is the label's own**: no font, no size, no color
      in a look means the label's. Bold and italic add to the label's.
    - **A rich text is laid out whole, however long**: it is not cut
      into groups of paragraphs (RT6). A long text with looks is RT7's
      list of blocks, each block a rich paragraph.
    - **A rich text makes the quads of all its lines at its first
      draw**, not only of the lines in view: a paragraph is short, and
      a long text is blocks (RT7).
    - **A line of a rich text is as tall as its runs need**: every run
      sits on one baseline, and a bigger run makes its line taller
      (`parley`'s own rule, CSS's). A plain text keeps the engine's rule
      of today (every line one height), so no plain label moves a pixel.
    - **Color, underline and background only paint**: a look that
      changes them changes no lay-out. Bold and italic too (the engine's
      bold and italic are drawn, not laid out). Font and size lay out.
    - **An underline and a background are rectangles the engine hands
      out beside the glyphs** (`RunRect`): a renderer fills them, the
      backgrounds and underlines under the letters. Their place comes
      from the run's own font: an underline where the font says, a
      background from the font's top to its bottom.

  - Built 2026-12-12 by Claude (overnight, RT11 step 2), with RT5:
    - `gogo-ui`: `RichText` (owned) and `RichStr` (borrowed, checked by
      `RichStr::new`), `TextRun { len, look }` (8 bytes), `LookId`, and
      `TextLook` with `TextLook::PLAIN`, the label's own look. A rich
      text is `Value::VRich(RichId)`, kept in `Page::rich_texts`, drawn
      as `Draw::RichText`. The layout measures it with its looks
      (`TextMeasure::measure_rich`, `narrowest_wrap_rich`; a measure that
      has neither measures its plain letters).
    - `gogo-text`: `shape_rich_into` hands out the glyphs, each with its
      run's look (`GlyphQuad::look`), and the underlines and backgrounds
      as `RunRect`s. `RichInLabel` is a rich text in its label's size,
      font and scale. A look's size and font are laid out; its color,
      underline, background, bold and italic only paint and stay out of
      the lay-out's key (`rich_keys`).
    - Plain texts keep a `parley` lay-out whose runs carry no look; a
      rich text has a lay-out type of its own (`KeptParley`): a look in
      every run made every plain lay-out about 2 % slower. Rich lines
      are made by a loop of their own (`make_rich_lines`): one loop for
      both made a plain label's draw 6 to 10 % slower.
    - Both renderers draw it: `gogo-wgpu` (the backgrounds, then the
      underlines, then the glyphs, each tinted by its look) and
      TurboDot's CPU frame.
    - Public API added: the types above, `Runtime::set_rich`,
      `append_rich` and `rich_of`. Breaks: `GlyphQuad` has a new field,
      `look` (a `GlyphQuad` built field by field no longer compiles);
      `Value` and `Draw` have a new variant each (a `match` with no `_`
      arm no longer compiles); `TextMeasure` has two new methods, with
      bodies. Storvald's own got their arms; FanRust builds unchanged.
    - Docs: REFERENCE.md "Rich text from code (`RichText`)", its example
      cut from `docs/examples/host_tour.rs` (`rich_tour`).
    - Measured 2026-12-12 by Claude on this PC, release, the code before
      (`a26cf74`) and after, run in turns: labels six rounds, long texts
      two:

      | case | before | after |
      |---|---|---|
      | 137 labels, the layout's measures at a first show | 736 to 743 µs | 711 to 720 µs |
      | the same with the renderer's measures and draw | 912 to 923 µs | 900 to 910 µs |
      | the renderer's draw alone, after the layout's measures | 172 to 174 µs | 181 to 182 µs |
      | the layout's measures again ×10, all kept | 67 µs | 58 µs |
      | 1 MB of docs in groups, first measure | 224 ms | 210 to 215 ms |
      | 1 MB of Rust source in groups, first measure | 217 ms | 204 to 206 ms |
      | 1 MB of docs whole, first measure | 258 to 259 ms | 244 to 248 ms |
      | 100 KB of docs in groups, first measure | 21.3 ms | 20.5 to 20.7 ms |

      Allocations the same in every row. A word added to a long text or
      put into it, the same time. The perf suite's counts the same as
      `perf/expected_counts.txt`.
    - **A difference flagged for the user**: a plain label's draw alone
      is about 5 % slower (8 µs for 137 labels on a PC), while a page's
      first show, which measures and then draws, is 1.5 % faster. Kept
      apart already: rich lines and rich lay-outs. Tried and not kept:
      the rich functions never inlined (no gain). What is left on that
      road is a field more in a line's place (`LinePlace::baseline`)
      and where the code lands: one build measured 177 µs and 184 µs in
      two sessions.
      - DECIDED 2026-12-12 (the user): accepted ("plain label draw
        alone - accept cost").
    - Tests: `crates/gogo-text/tests/rich_text.rs` (11),
      `crates/gogo-ui/tests/rich_text.rs` (9),
      `crates/gogo-ui/tests/rich_allocations.rs` (RT5's check: a buffer
      filled and written again 100 times allocates nothing), `rich.rs`'s
      own (4), a GPU picture test
      (`a_rich_label_draws_each_run_in_its_look`) and a CPU one
      (`the_cpu_draws_each_run_of_a_rich_label_in_its_look`). 21 rules
      broken one at a time, each red.
    - Storvald's full run 2,045 passed and 1 failed (a wrong test of `RichStr::new`, fixed); its packages run after the fix 1,737 and FanRust's 2,724, all passed; `a_rich_text_folds_to_its_widest_word_in_its_own_size`, added after them, run alone.
    - PENDING - GitHub's run.
    - GitHub's run of `213f4da` (2026-12-12): the perf job red. Counts
      rose up to 0.94 % (a list page's draw +0.89 %, its first frame
      again +0.94 %, a scroll step +0.72 %): a Label's `text=` was read
      twice, in the draw and in the layout, and a plain lay-out read
      what only a rich one needs. Fixed in `958f2c5`; GitHub's run of
      it puts those counts within 0.1 % of `6f3c2fc`, the run before
      step 2 (a list page's draw +0.02 %, a scroll step +0.02 %). Its
      perf job was red for the strings of step 3 (RT1, fixed in
      `dcf016b`).
    - **A difference flagged for the user**: starting the program costs
      0.35 % more instructions on GitHub than before step 2 (709,835 to
      712,314). Most of it is copying (`memcpy` +2,000); `parley`'s
      style builder moves 170 more. Not chased: 2,500 instructions once
      a start.
    - PENDING - the user's word on starting the program 0.35 % dearer.
      - DECIDED 2026-12-12 (the user): accepted ("start program cost -
        accept").

- P1 · <span style='color:red'>TODO</span> · **RT3: How a sentence with parts is translated.**
  Today a string carries a key (`"new stroke"/newStroke`), the literal
  is the English text, and a build checks that every displayed string
  has a key (`G8002`).
  USER SEES: with a sentence in pieces, "Saved to" / "in your" /
  "folder." are three keys, and a language that puts the file name
  first cannot say it.
  The user, 2026-12-09: "gogo translation is quite good already imo at
  least. but open to options". So what is there stays: the literal is
  the English text, the key follows the string (`/key`), one language
  is a table of (key, text), and the build checks for missing keys.
  What follows adds to it and replaces none of it.
  PROPOSED by Claude, not agreed:
  - The unit is the whole sentence with its names. A translation holds
    the same names, in any order. The translation check fails a
    translation that lost a name or has one the English lacks.
  - A translation holds no look, no handler and no size: only words,
    `{names}`, `[words](names)` and `**`.
  - A value put into a place is kept apart from the words around it for
    the reading direction (Unicode's isolate marks, added by the
    engine), so a Latin file name in an Arabic sentence stays whole.
    parley keeps to such marks and adds none itself, so adding them is
    gogo's.
  - A part's own text is its own key (`Badge draft text="Draft"/draft`).
  Open, the user's to rule:
  6. **Counts.** "1 file" / "2 files" has two forms in English and up
     to six in other languages. gogo has no form for it today.
     Options: leave it to Rust code (a key per form, picked in code, as
     today); a small form in the sentence that picks by the language's
     count rule; a whole message format (Fluent, ICU). PROPOSED: not in
     the first build, and the sentence's grammar keeps `{name: …}` free
     for it. What a count rule would be built on: `icu_plurals` (the
     Unicode project's own). What was looked at and is not proposed:
     Fluent for Rust reads its files at run time and has no form for a
     part of a sentence that is a link; `mf2` has one and is a year old
     with one author.
  7. Unicode's message format of 2025 writes a part of a sentence as
     `{#link}words{/link}`. It is the one standard spelling for what
     this file writes `[words](link)`. Shorter and known from Markdown
     against a standard that translators' tools will come to know.
     PROPOSED: `[words](link)`, the user's own spelling.
  Check: a translation file with a lost place fails the translation
  check; a picture test of one sentence in a right-to-left language.
  DESIGN, confidence medium.
  - DECIDED 2026-12-12 (the user): as proposed: the whole sentence is
    the unit; its names in any order; the translation check fails a
    translation that lost a name or has one more; a value is kept
    apart from the words around it by Unicode's isolate marks. Counts
    (point 6) are not in this build; point 7 is `[words](name)`, as RT1
    has it.
  - Built 2026-12-12 by Claude (overnight, RT11 step 3), with RT1 (its
    "Built" lines): a sentence is one key; a translation is read by the
    reader of the English sentence, and `check_translation` fails one
    that lost a name, has one more or a mark with no end; such a
    translation shows the English sentence when the program runs; a
    value is kept apart by isolate marks.
    PENDING - the picture test of one sentence in a right-to-left
    language: Storvald's assets have Roboto alone, with no Arabic or
    Hebrew letters; GitHub's run of `dcf016b`.
    GitHub's run of `dcf016b`: tests on Windows and the packages run
    green (Linux and macOS red as before, SV119). PENDING - the picture
    test in a right-to-left language.

- P2 · <span style='color:red'>TODO</span> · **RT4: A picture or a widget inside a line.**
  parley lays a box of a given width and height into a line as one
  letter that is never split (`InlineBox`: width, height, baseline),
  and reports where it put it.
  USER SEES: today an icon in a sentence is an Image between two Labels.
  PROPOSED by Claude, not agreed:
  - A child of a rich Label that the sentence names with `{name}` is a
    box in the line. It is an ordinary node: measured first at its own
    size, placed by the Label where the line put it, drawn and hit as
    any child.
  - Its size is its own (`60x12`, `size=14`, or hug). `fill` is a build
    error: a line has no width to share before it is broken.
  - It sits on the line's baseline; a taller box makes its line taller.
    A word for sitting in the middle of the letters is open.
  - Two kinds of embedding, as in Zed's editor (inlays inside a line,
    blocks between lines): a box IN a line here, and a whole row
    BETWEEN paragraphs in a long text (RT7), which is the place for a
    table, a code block or a big picture.
  Check: a picture test of a sentence with an icon and a progress bar
  at three widths; a tap test on the bar inside the sentence.
  DESIGN, confidence medium.
  - DECIDED 2026-12-12 (the user): as proposed. A word for sitting in
    the middle of the letters is Claude's to pick.
  - DECIDED by Claude 2026-12-12 (overnight), for the user's review,
    found before building step 4's second half:
    - **The word for the middle of the letters is the box's own
      `valign=center`.** With no `valign=` the box's bottom sits on the
      line's baseline, as a letter's does. `valign=center` puts its
      middle at the middle of the small letters, as CSS's
      `vertical-align: middle` does (parley's `VerticalAlign::MIDDLE`).
      `valign=top` or `bottom` on a box in a line is a build error: a
      line has no top for it until the line is made.
    - **A box takes its margins into the line**: `margin_left=4` keeps
      4 epx between the words before it and the box.
    - **`{name}` names a child of the Label that is not a `Run`**: a
      picture, a Button, a widget. A child the sentence does not name,
      a name that is no such child, and a child named twice are build
      errors, each with its own code. `fill` on a box is a build error
      too (G2033 to G2036).
    - **A box that is `gone` takes no room in the line**; one that is
      `hidden` keeps its room, as everywhere.
    - **A translation keeps every `{name}`** in any order, as it keeps
      `{$value}`: the box moves with its words.
    - **The text engine hands out where each box sits after layout**
      (`TextMeasure::rich_boxes`), and the layout places the child
      there; a box is laid out, drawn and pressed as any child.
    - **A rich text code writes has no boxes yet**: a box needs a node
      to draw, which only a `.gogo` file makes.
  - The user, 2026-12-12 morning, on the decisions above: all kept;
    `valign=top` and `bottom` a build error "ok for now"; a box in a
    rich text code writes "assuming will be built to work" (it will:
    PENDING under the built block).
  - The user, 2026-12-12: "label may reuse the same control more than
    once e.g. "Press {save} to save, do not press {save} and wait to
    continue" - simplistic case but I can see others where icon is
    reused etc. any concerns lmk". Today a `{name}` written twice does
    not build (G2035). Claude's concerns the same day:
    - A node has one place: the layout gives `save` one rectangle, a
      hit finds it there, a popup or a focus ring is drawn around it.
      Two places for one node break each of those.
    - Copies, one node for each `{save}`, have places of their own, but
      code that writes `save` (`rt.set_prop(save, …)`) reaches one of
      them, and a translation that writes `{save}` more often than the
      English has no copy for the last ones: the build makes copies
      from the English and never sees a translation.
    PROPOSED by Claude: a box that cannot be pressed or focused (a
    picture, a shape, a Label) may be written any number of times, in
    the English and in every translation: it is laid out once and drawn
    at each of its places. A box that can be pressed (a Button, a
    widget with one inside) written twice stays G2035: two Buttons are
    two children. PENDING - the user's call.
  - The user, 2026-12-12 midday: "go with your proposal. mostly used
    for icons. also for animations e.g. "bounce on hover" we might need
    extra child rather than reuse, not sure". DECIDED (the user): a box
    that cannot be pressed may be written any number of times, laid out
    once and drawn at each place. DECIDED by Claude the same day, for
    the user's review: a box written more than once is one that nothing
    happens to by itself: no press, no focus, no `when` block and no
    `on:` handler in it. A picture that bounces on hover has a `when
    hovered` or an `on:hover=`, so it is one child a place, and only
    the hovered one bounces; written twice it stays G2035, whose help
    says so. An anim code plays on such a box (`play(spin)`) plays at
    every place at once.
  - DECIDED by Claude 2026-12-12 (the user away), for the user's
    review, found before building a box written more than once:
    - **The compiler makes a copy of the child for each `{name}` after
      the first**, named `name#2`, `name#3` (a name a `.gogo` file cannot
      write, and a page's `NAMES` leaves out); the sentence lays the k-th
      `{name}` out as the k-th. Each copy is laid out, drawn and placed
      as any child: nothing new a frame. The other way, one node drawn
      at several places, needs a place for each in the frame, and the
      draw, the hit and the kept draw list would each learn of it. The
      user sees the same: the picture at every place. Unlike "laid out
      once": each copy is measured, as small as a picture's measure is.
    - **A write from code reaches `name` alone**, the first place: give
      each place its own child to change one. A `$token` or a style in
      the file reaches every copy, which the compiler made from the same
      lines.
    - **A translation writes a box as many times as the English does**
      (`check_translation`): the copies are made from the English, and
      the build sees no translation. A value and a `Run` may still be
      written any number of times.
  - Built 2026-12-12 by Claude (`76f81cb`), as decided above: the
    compiler's copies (`save#2`), the k-th `{save}` laid out as the k-th,
    a page's `NAMES` without the copies, `check_translation` counting
    boxes, G2035
    for a box that can be pressed or focused or has a `when` or an `on:`
    line. Docs: REFERENCE.md's `{name}` bullet, gogo-errors.md G2035.
    Tests: `line_boxes.rs`'s `a_picture_written_twice_sits_at_each_place`
    and the G2035 cases, `sentence.rs`'s
    `a_translation_writes_a_box_as_often_as_the_english` and
    `each_place_of_a_box_is_its_own_child`. 5 rules broken one at a time,
    each red. PENDING - the full test run; GitHub's run.
    - Storvald's full run 2,119 passed, its packages run 1,799. FanRust's
      run stopped at one failure, the text page's restore test (SV99), a
      checksum of the painting after a keep: alone it passed three times
      in three, and FanRust's whole run again passed 2,790 of 2,790. The
      test can fail when the whole run loads the PC; PENDING - look at
      what it waits for.

  - DECIDED by Claude 2026-12-12 (the user away), for the user's
    review, a box in a rich text code writes:
    - **Code places a Label's child with `RichText::push_box(child)`**
      (`push_box_with(child, &format)` gives the box's letter a format):
      any child of the Label in the `.gogo` file that is no `Run`, by the
      id code has for it.
    - **A Label's child sits in its line or nowhere.** A child that no
      box of the shown text places is `gone`: not drawn, pressed or
      reached by Tab. One Label can hold a check mark and a cross, and
      code's text shows one of them. Unlike before: a child of a Label
      whose text had no box was laid over the Label; no `.gogo` file in
      Storvald or FanRust has one.
    - **Every Label's child is checked as a box**: `fill` (G2033) and
      `valign=top` or `bottom` (G2034) do not build in a Label of a
      plain text either.
    - **`set_rich` stops the program** for a box that holds no child of
      the Label, holds a `Run`, or holds a child another box holds (a
      child has one place), as it does for a node that is no Label.
    - The other way, not taken: a child no box places stays laid over
      the Label, and code hides it by hand. The check mark and the cross
      would both show until it did.
  - Built 2026-12-12 by Claude (`eaa4feb`), as decided above. The
    compiler lists every Label that holds a box (`Page::box_labels`,
    rows cloned since too). A resolve writes `gone` on each child no box
    places, after code's writes (`hide_unplaced`), so a page with no
    such Label pays one length check. The frame road writes the boxes'
    room into code's text as into a sentence's.
    - Found while building, and fixed: the kept layout did not place a
      Label's children again when its text changed and its size held,
      so a box stayed where it was while its words moved. It showed on
      every code text that moves a box, and on a sentence in a Label of
      a written size whose words a `Run`'s `bold` moves. A Label in
      `Page::box_labels` whose text alone changed now places its
      children again.
    - Breaks: `RichText::push_box(node, format)` (inside the crate) is
      `push_box_with(node, format)`, and `push_box(node)` is public;
      `StaticPage` and `Page` gained `box_labels`; G2033 and G2034 are
      about any Label's child.
    - Docs: REFERENCE.md "A picture in the line" under "Rich text from
      code", its example cut from `docs/examples/host_tour.rs`
      (`rich_tour`); gogo-errors.md G2033 and G2034.
    - Tests: `line_boxes.rs`'s
      `a_text_code_writes_places_the_pictures_it_names`,
      `a_child_no_box_places_is_not_pressed_or_reached_by_tab`,
      `a_labels_child_needs_a_place_in_a_line_whoever_writes_the_text`,
      `a_box_of_a_node_outside_the_label_stops_the_program`,
      `a_child_in_two_boxes_stops_the_program`. 5 rules broken one at a
      time, each red.
    - PENDING - the full test run; GitHub's run.
    - Storvald's full run 2,125 passed, its packages run 1,805 and
      FanRust's 2,796, all passed; clippy 437 warnings, none on a changed
      line.
    - GitHub's run of `48e6a0c` (2026-12-12): a scroll step back to
      3,320,157 instructions (−0.19 %, `Placement`'s compare, RT9); a
      slid frame and leaving a page back below their lines (`memcmp` down
      again). The perf job red for compiling the controls page +0.202 %
      (+6,006): the compiler asked every child of every node whether its
      Label writes it twice (`node_inner` +2,543), and walked every node
      for the Labels that hold a box (`finish` +1,956). Fixed in
      `1654d05`: a Label's sentence is read for boxes only when the Label
      has children, a child's name only when the sentence writes a box,
      and a Label that holds a box is listed where its children are
      placed. On this PC, against `48e6a0c`: compiling the controls page
      −0.31 %, opening it −0.12 %, the first frames as they were.
      Windows' and the packages' test jobs passed (Linux and macOS red as
      before, SV119).
    - Tidied in `75cb00a` with the fix above (the user, 2026-12-12: "also
      fix clippy warnings along the way and leave code cleaner in
      general"): gogo-ui's library from 148 clippy warnings to 15, the
      workspace from 437 to 307. Most were `if`s inside `if`s, now one
      `if a && let Some(b) = …`; also a state anim read by field
      (`StateAnim`) where it was read by place in a tuple, one helper for
      a `when` block's prop where four call sites raised `in_when` by
      hand, and a `match` whose arms sat at its own depth. One index loop
      is kept on purpose (`Lay::inner_inset`): a zip of its arrays was
      not inlined where every node is measured, and cost a first frame
      0.14 %.
    - GitHub's run of `0b76f48` (2026-12-12): compiling the controls page
      −0.15 %, the rest within 0.1 %, and the perf job red for opening the
      list page +0.59 % and opening it again +0.48 %: glibc's `memcmp`
      alone (+10,775), gogo's own code −47. The third time today that
      `memcmp` moved a count past the line on a push that did not touch
      the code that calls it. A counter of call sites on this PC (a scratch
      debugger tool) found the calls: opening the list page made 3,636,
      of 3 bytes on average, nearly all from `set_items` matching field
      names. Its key check searched each item's record for the key field
      by name on every compare of its sort, and `item_refusal` searched
      each bound field twice. Fixed in `5d3bf10`: each item's key field
      is found once and kept with the item's index in the list the sort
      already used (`Pool::by_key`), and a bound field is searched once.
      On this PC opening the list page makes 1,664 `memcmp` calls and
      4.8 % fewer of gogo's own instructions (1,198,907 to 1,141,008);
      compiling and the first frames as they were; the perf suite's
      allocation counts the same. Tried and dropped: a list of key places
      of its own (one more allocation at each open, which the perf
      suite's test refused), and field names compared without the C
      library (more instructions on Windows, where `memcmp` is cheap).
      - The user, 2026-12-12, while this was chased: "be careful of
        preliminary optimization. If concerns about preliminary opt add
        the item to tracker to review later and continue with next
        features. Faster and more efficient to review and fix at end."
        From now on a red perf job gets its cause named and goes into the
        tracker with its numbers; one pass over them at the end of a
        round. This fix was finished when the note came, so it stays.
    - GitHub's run of `5176b98` (with the fix, 2026-12-12): opening the
      list page −5.74 % (1,836,722 to 1,731,230 instructions) and
      opening it again −5.60 %. The perf job red for leaving a page and
      coming back +0.27 %, kept for the round's end
      ([todo-perf.md](todo-perf.md) PF17).
  - Built 2026-12-12 by Claude (overnight, step 4): a box in a line, as
    decided above.
    - A sentence's `{name}` lays the Label's child `name` into its line
      as parley's inline box: one U+FFFC letter in the text, which
      `RichText` and `RichStr` keep as boxes (`LineBox`).
    - The layout measures each box's node at its own size, margins in,
      before it measures the Label, and places the node where the text
      engine put the box (`TextMeasure::rich_boxes`), all of a Label's
      boxes with one question. It keeps the room each box took, and the
      frame road writes that room into the page's rich text, so a
      renderer and a hit break the lines where the layout did.
    - Breaks: `RichStr` and `RichText` carry boxes (`RichStr::boxes`,
      `RichStr::with_boxes`, `LineBox`, `LINE_BOX_LETTER`);
      `TextMeasure::rich_boxes` is new (its default places nothing);
      `gogo_text::RunRectKind::LineBox` is new; G2029 now means a
      `{name}` that names no child (it meant "not built yet"); G2033 to
      G2036 are new. A Label whose text is a sentence takes no child the
      sentence does not name (G2036): such a child was placed in the
      Label's room before.
    - Docs: REFERENCE.md "Rich text in a `.gogo` file" (a box in a line,
      with an example) and its list of errors; gogo-errors.md G2029 and
      G2033 to G2036; gogo-spec.md's rich text row.
    - Tests: `line_boxes.rs` (9), gogo-text's
      `a_box_in_a_line_takes_its_room_and_sits_on_the_baseline`,
      TurboDot's `a_box_in_a_sentence_sits_after_the_words_before_it`.
      16 rules broken one at a time, each red.
    - Measured 2026-12-12 on this PC, the perf suite's scenarios counted
      by single-stepping them, against `0060cfd`: a first frame of the
      list page 16,795,982 to 16,796,646 instructions (+0.004 %), of the
      controls page +14, compiling the controls page +102 (+0.005 %),
      opening a page +10; starting the program −8, a mouse move, a slider
      step, a text change, a scroll step and leaving a page and coming
      back each 13 to 33 fewer; a still frame, a slid frame and the list
      page's draw the same. A page with no sentence pays one check a
      frame.
    - Storvald's full run 2,105 passed, its packages run 1,787 and
      FanRust's 2,777, all passed; clippy has nothing on the changed
      lines.
    - GitHub's run of `732777c` (2026-12-12): perf green, every count
      within 0.1 % of `1478579`'s run: a first frame of the list page
      +0.045 %, of the controls page +0.049 %, compiling the controls page
      +0.009 %, starting the program +0.031 %, a text change +0.071 %;
      opening the list page −0.39 % (the `memcmp` of `2480e57`'s run went
      away), leaving a page and coming back −0.70 %. Windows' and the
      packages' test jobs passed (Linux and macOS red as before, SV119).
    - PENDING - a box in a rich text code writes; a box written more than
      once.
      - Both built 2026-12-12: a box written more than once (`76f81cb`),
        a box in a rich text code writes (`eaa4feb`), below.

- P2 · <span style='color:lightgreen'>DONE</span> · **RT5: Rich text from Rust.**
  Today: `Runtime::set_text(page, node, "…")` writes a literal and
  `set_key` shows a translated key.
  USER SEES: a reply or a file read at run time is plain text.
  PROPOSED by Claude, not agreed (a sketch; no name is settled):

  ```rust
  // The caller owns the buffer and fills it again without allocating.
  let mut text: RichText = RichText::new();
  text.push("Saved to ");
  text.push_with("notes.md", looks.bold);
  text.push(" in your ");
  text.push_with("Documents", looks.link.with_id(DOCS_LINK));
  rt.set_rich(&mut page, NAMES.reply, &text);
  ```

  - No state between calls: `push_with` takes the look; nothing is
    "begun" and "ended".
  - A look comes from a `style` in the `.gogo` file by its name, so
    code does not describe fonts and colors a second time.
  - `rt.append_text(page, node, "word ")` grows the last run; only the
    last paragraph is laid out again.
  - A value for a place of a sentence written in gogo is a plain
    `set_text` on the page's value, as today.
  Check: a test that fills one buffer twice and counts no allocation
  the second time.
  DESIGN, confidence medium.
  - DECIDED 2026-12-12 (the user): built with RT2 (step 2), the looks
    in each rich text (RT2). The names are Claude's.
  - DECIDED by Claude 2026-12-12 (overnight), for the user's review,
    found while building step 2: **a look by a style's name waits for
    step 3.** A `.gogo` style is spent at build time today: its words
    are copied onto the nodes that wear it, and nothing of it is kept
    for code to read by name. Step 3 makes the compiler keep a style's
    text words for a `Run`, and code reads them by the same name then.
    In step 2 code writes a look itself, its colors from the theme:
    `TextLook { color: rt.theme_color(&page, THEME::accent), is_underlined: true, ..TextLook::default() }`.
  - Built 2026-12-12 by Claude (overnight, step 2), with RT2:
    `rt.set_rich(&mut page, node, text.as_rich_str())` writes a Label's
    rich text into the page's own copy, in place after its first write;
    `rt.append_rich(&mut page, node, "word")` adds to the last run;
    `rt.rich_of(&page, node)` reads it; `set_text` after it shows plain
    text again. The check above is `rich_allocations.rs`: after two
    writes (the first adds the page's copy, the second gives room to the
    list of texts rewritten in a frame), 100 fills, writes and frames
    allocate nothing. PENDING - a look by a style's name (step 3).
  - Built 2026-12-12 by Claude (overnight, step 3): a look by a style's
    name. `rt.style_look(&page, TextStyle::Link)` (on TurboDot
    `host.ui.style_look(TextStyle::Link)`) reads a style's text words in
    the shown theme variant; a build writes `enum TextStyle` for a page
    with such styles. Decided by Claude, for the user's review:
    - A style gives a look when it has no `for=` and at least one of
      `font`, `font_size`, `font_color`, `background`, `bold`, `italic`
      and `underline`; its other words are not read.
    - Its `extends=` parent gives the words it does not write. Its
      `when` blocks are not read: code's text has no states.
    - A word that does not compile is reported where the style is
      worn, once, and left out of the look.
    - TurboDot's `PageUi` has `set_rich`, `append_rich`, `rich_of`,
      `style_look` and `set_theme_text` (they were reached through
      `host.ui.runtime`), and its prelude `RichText`, `RichStr` and
      `TextLook`.
    Tests: `style_looks.rs` (3), the tour's
    `code_writes_a_rich_text_in_the_look_of_a_style`, whose lines
    REFERENCE.md shows; 6 rules broken one at a time, each red. Perf:
    opening a page copies nothing new (the page borrows the build's
    lists); compiling the perf suite's controls page makes 8 more
    allocations (3,255 to 3,263, for its one style with text words)
    and about 2,500 more instructions (0.13 % of compiling it, counted on this PC with the single-step counter).
    PENDING - GitHub's run.
  - GitHub's run of `fd95f68` (2026-12-12): the frames after a small
    change came back below what they cost before step 3 (a mouse move
    −0.65 %, a slider step −1.19 %, a text change −1.10 %): moving
    `Kind::Run` to the end of the kinds did set the Linux build right.
    Compiling the controls page +0.09 %, its allocations 3,255 to 3,263,
    as counted here. The perf job was red for three others: a still
    frame and a slid frame +24 instructions each (+0.68 %, +0.57 %), and
    leaving a page and coming back +626 (+0.50 %). All three are
    `set_screen`, which every frame looks the screen's words up among
    the page's strings, and the style look made the page's strings
    more. `set_screen` asked for the screen it already has now returns
    at once (step 4's commit, under RT10). Windows' and the packages'
    test jobs passed. PENDING - GitHub's run after it.
  - The user, 2026-12-12: "consider renaming to TextFormat rather than
    TextLook". DECIDED by Claude the same day (names are Claude's):
    renamed, with every name built on it: `TextLook` to `TextFormat`,
    `LookId` to `FormatId`, a run's and a glyph's `look` to `format`,
    `style_look` to `style_format`, `TextLook::PLAIN` to
    `TextFormat::PLAIN`, `MarkdownLooks` to `MarkdownFormats`, and "a
    look" to "a format" in the docs. "Formatting" is the word people
    know (a word processor's "clear formatting", Qt's
    `QTextCharFormat`); "look" was gogo's own. `TextStyle` stays the
    name of a page's styles that format text. PENDING - built after
    RT4's commit.
    - Built 2026-12-12 by Claude (`c10faf5`): every name above, in 32
      files of code, tests, examples and docs; the test file
      `style_looks.rs` is `style_formats.rs`; TurboDot's generated test
      page written again. "Look" stays where it means a frame's resolved
      look (`KeptFrame::look`, `LookCopy`, a control's default look).
      Breaks: every name above.
  - Found 2026-12-12 by Claude, explaining `style_look` to the user: a
    look code reads from a style is a copy, its colors those of the
    theme variant shown when it was read. Switched to `dark` after it,
    a sentence's `Run` takes the dark colors at the next frame, but a
    rich text code wrote keeps the colors it was written with until
    code writes it again. Not tested; it follows from the look being a
    copy. Ways: code writes its rich texts again when the theme
    changes (a hook that tells it); or a look may name its style
    (`TextFormat::of_style(TextStyle::Link)`), read again by the
    runtime at each theme change. PENDING - the user's call.
  - The user, 2026-12-12 midday: "B fix sounds good". DECIDED (the
    user): a format may name its style, and the runtime reads it again
    when the theme changes.
  - DECIDED by Claude 2026-12-12 (the user away), for the user's
    review, found before building it:
    - **A format that names its style takes every word from the style**
      (`TextFormat::of_style(TextStyle::Link)`): code adds no word of its
      own to it, and a link that is also bold is a style of the file
      (`style BoldLink extends=Link, bold=true`). Else a theme change
      could not tell a word code wrote from one the style gave.
    - **The page's copy holds the style's words**, read when code writes
      the rich text (`set_rich`) and again at the first frame after the
      theme variant changes. A renderer reads words, never a style. A
      page with no theme change pays one compare a frame.
    - **`style_format` stays**, a reader of a style's words as they are
      now (a copy, for code that wants the color itself); a rich text
      that follows the theme uses `of_style`.
  - Built 2026-12-12 by Claude (`edd9db9`): `TextFormat::of_style` and
    the field `TextFormat::style`; `set_rich` reads the style's words
    into the page's copy, and the first frame after a theme change reads
    them again. Test `a_rich_text_in_a_styles_format_follows_the_theme`
    (2 rules broken one at a time, each red); the tour's example and
    REFERENCE.md use `of_style`. Breaks: `TextFormat` has a new field
    (a literal with no `..` no longer compiles).

- P1 · <span style='color:lightgreen'>DONE</span> · **RT6: What the engine keeps, and what a look may cost.**
  Today (built 2026-12-09): a text of 64 bytes or more keeps one
  lay-out and breaks its lines again at a new width; glyphs are made
  for the lines in view; a shorter text is laid out at each question
  into the engine's own scratch lay-out.
  USER SEES: a first show of a wall of text is most of a frame, and a
  word added to a long reply lays the whole reply out again.
  PROPOSED by Claude, not agreed:
  - **Looks are of two kinds.** Font, size, weight, slant and spacing
    change the glyphs: they are part of the kept lay-out's key. Color,
    underline, strike, background and opacity only paint: they are read
    from the run when the quads are made. A hover that recolors a link
    lays out nothing.
  - **The kept unit is the paragraph** (a text cut at its line ends). A
    text that grows lays out its last paragraph.
  - **A short label gets a small kept form of its own** (its size and
    its glyph places, no copy of parley's lay-out), so it is laid out
    once and not at every question. This is the piece left open on
    2026-12-09 ("Wait for rich text", the user).
  - Kept lay-outs live for as long as a frame used them (Zed keeps two
    frames' worth and drops what the last frame did not use) or under
    the caps of today. Open; needs a measure.
  - The cut into paragraphs is the engine's own work. No text library
    in Rust that was looked at lays out by paragraph (parley's own
    editor lays its whole text out at every change).
  Check: the engine's own counts (`TextEngine::take_work`): a hover
  counts 0 texts laid out; a word added to a 200-paragraph text counts
  1; a label shown twice counts 1.
  DESIGN, confidence high.
  - DECIDED 2026-12-11 (the user): "yes, build RT6 as proposed". The
    same message: "also curious abotu paragraph by paragraph vs
    screen. and afaik paragraph by paragraph layout can take quite
    some time for long text vs "lay out everything" first time, but
    I'm not sure. likely multiple investigations needed".
  - Found 2026-12-11 by Claude, reading the engine and parley 0.14
    before the build:
    - parley gives a whole text ONE reading direction, from its first
      letter that has one (`parley_engine` 0.14, `analysis.rs`,
      `paragraph_level`). Laid out paragraph by paragraph, each
      paragraph gets its own, as Unicode's rule for bidirectional
      text says. Visible: an Arabic paragraph after an English one
      then reads right to left.
    - A wrapping label is laid out up to four times at its first
      show: the layout's measure at the room it has, the renderer's
      measure at its box's width, the draw, and the narrowest width
      of a `fill` label (`gogo-ui` `layout.rs` `text_extent`;
      `gogo-wgpu` `ui.rs`). A label of one line twice.
    - A lay-out at a width A answers any width from its widest line
      up to A with the same lines: a line that fits at A fits there,
      and no more words fit than at A (lines are filled word by word).
      So the layout's measure and the renderer's draw can share one
      lay-out.
    - `#bold` and `#italic` at the end of a font key only paint (a
      thicker or a slanted raster), yet they are hashed into the keys
      of the kept lay-out and of the measure.
  - Measured 2026-12-11 by Claude, for the user's question: this PC,
    a release build, parley 0.14 called as the engine calls it, 16 px
    Roboto, lines 900 px wide, the median of 5 runs (a scratch program,
    not in the repository). Three kinds of text, all Storvald's own:
    its docs as written (a line end every 50 bytes), the same docs with
    each block as one paragraph (309 bytes, as a long reply), and its
    Rust source (54 bytes a line). "Kept" is a copy of parley's
    lay-out, as the engine keeps one.

    | 1 MB of text | whole, kept | a paragraph each, kept | groups of 4 KB, kept | groups of 16 KB, kept | the first screen alone (50 lines) |
    |---|---|---|---|---|---|
    | docs as written | 263 ms, 88 allocations | 305 ms, 212,000 | 234 ms, 3,900 | 220 ms, 1,400 | 0.40 ms |
    | docs, long paragraphs | 236 ms, 88 | 227 ms, 43,000 | 207 ms, 4,800 | 206 ms, 2,500 | 0.84 ms |
    | Rust source | 243 ms, 88 | 278 ms, 223,000 | 214 ms, 3,400 | 204 ms, 1,100 | 0.42 ms |

    | 100 KB of text | whole, kept | a paragraph each, kept | groups of 4 KB, kept | groups of 16 KB, kept | the first screen alone |
    |---|---|---|---|---|---|
    | docs as written | 21.3 ms | 29.4 ms | 21.7 ms | 22.1 ms | 0.43 ms |
    | docs, long paragraphs | 20.7 ms | 23.6 ms | 20.4 ms | 20.5 ms | 0.85 ms |
    | Rust source | 20.1 ms | 25.7 ms | 19.9 ms | 19.5 ms | 0.44 ms |

    - A kept lay-out holds about 40 bytes for each byte of text: 41 MB
      for 1 MB, whole or in groups; 58 MB with a paragraph each, for
      short lines.
    - A kept lay-out per paragraph costs about 12 allocations a
      paragraph.
    - Lines broken again at another width, 1 MB: 14 to 15 ms whole, 17
      to 24 ms with a paragraph each.
    - The narrowest width of a text already laid out (the longest
      word): 3 ms for 1 MB, 1.3 % of its lay-out.
    - Hashing 1 MB: 0.2 ms whole; cut at its line ends and each
      paragraph hashed, 0.4 to 1.1 ms.
    - Today's engine, a measure of 1 MB in a new engine: 248 to 271 ms.
    - Laid out paragraph by paragraph, every text had as many lines as
      laid out whole.
    - Not measured: a phone; a text in another script than Latin.
    What it says: the user was right for short lines. A kept lay-out
    for each paragraph costs 14 to 38 % more time than the whole text
    when lines are short (code, docs as written), and no more for long
    paragraphs. Groups of paragraphs of a few KB cost the same as the
    whole text at 100 KB and 11 to 16 % less at 1 MB. The first screen
    alone costs a 280th to a 660th of the whole of 1 MB.
  - PROPOSED by Claude 2026-12-11, not agreed, the user's to rule (open
    point 12): a long text keeps a lay-out per GROUP of paragraphs of
    a few KB, not per paragraph.
    - A group ends at a line end the text itself picks: past 2 KB, a
      paragraph whose hash ends in chosen bits ends it; past 16 KB, any
      line end. So an edit moves no later group's end, and lays out its
      own group alone.
    - The text's last paragraph is a group of its own: a reply that
      grows word by word lays out that paragraph alone. Once a line end
      follows it, it joins a group, which is laid out once.
    - A paragraph is never cut, since where its lines break depends on
      all of it: a paragraph longer than 16 KB is a group by itself.
    - Against: a word put into the middle lays out up to 16 KB (about
      4 ms on this PC) where a paragraph each lays out one paragraph.
    - The other choices: a paragraph each (above: slower and 12
      allocations a paragraph for short lines), or the whole text as
      today (a word added lays all of it out: 240 ms for 1 MB).
    - DECIDED 2026-12-11 (the user): "yes, groups of paragraphs per
      your recommendation".
    - PLAN 2026-12-11 (Claude, the build's shape, not started):
      - Cut (`crates/gogo-text`): a text under 2 KB is one group. Else
        the text's last paragraph is a group of its own, and the rest
        is cut at line ends: past 2 KB a paragraph of n bytes ends its
        group when its hash mod 2,048 is under n (groups about 4 KB);
        past 16 KB any line end does. A paragraph is never cut. A `\r`
        before a cut's `\n` belongs to no group.
      - Checked in parley 0.14: an empty text is one line, and a text
        ending in a line end has one more, so the groups' lines add up
        to the whole text's.
      - Direction: every group gets the whole text's reading direction
        (its first letter that has one, isolates skipped, as parley's
        `default_level`), set with `RangedBuilder::set_base_direction`,
        so a cut never changes how a paragraph reads. The letter's
        direction from `icu_properties` 2.4.0 (`CodePointMapData::<
        BidiClass>`), added as parley's engine has it: `cargo add -p
        gogo-text icu_properties@2.4.0 --no-default-features -F
        compiled_data`, with a comment line in the Cargo.toml.
      - Kept: each group's lay-out (today's `KeptLayout`) in a map keyed
        by a hash of (group text, size, face, direction), shared by every
        text that has the group; per text a `KeptText` (its groups'
        bytes, keys and first lines, inline for the first group, and the
        text's `Breaks`, line count, settled). An edit cuts the new text
        and lays out only the groups not kept. A group is re-broken when
        its own `Breaks` do not answer the text's width. Caps as today,
        over the groups; a text being laid out keeps its own groups.
      - Draw: a line's group found from the groups' first lines; the
        group's lay-out taken out while its lines are made, and its own
        text handed to `make_line` for the clusters.
      - Counts: `texts_laid_out` counts groups laid out.
      - Tests: the cut (sizes, an edit changes at most two groups); a
        word added to a 200-paragraph text lays out 1; a word put in the
        middle lays out its group; grouped answers (size, narrowest
        width, quads) equal one lay-out of the whole text, through a
        hidden test switch that lays long texts out whole, on Storvald's
        own source, prose, CRLF, empty lines, tabs, and a first paragraph
        in Hebrew (red without the direction); the direction function.
  - On the user's "paragraph by paragraph vs screen" (Claude
    2026-12-11): the two are not one or the other. A paragraph, or a
    group, is what can be laid out alone; the screen says which ones
    are laid out first. A Label sizes its box to its text, so it needs
    every line's height and lays all of its text out at its first
    show, as today. Laying out the screen alone needs the heights of
    the rest guessed (a scroll bar that changes size as you scroll):
    that is RT7's list of blocks. A code view that does not wrap
    (RT12) is the exception: a line of code is one line on screen, so
    its heights are known with no lay-out, and its first screen can be
    laid out alone under an exact scroll bar.
  - Built 2026-12-11 by Claude, the parts that do not wait on open
    point 12 (`crates/gogo-text`):
    - A short text keeps where its glyphs sit, line by line
      (`TextPlaces`), in two buffers all short texts share: its
      measures and its draw read one lay-out. A wrapping label was laid
      out up to four times at its first show, a label of one line
      twice; each is laid out once.
    - A lay-out answers every width that breaks its lines the same
      (`Breaks::answers`): the renderer's measure and draw, at a box a
      hair narrower than the room the layout measured at, lay nothing
      out and break no line again, for a short text and a long one.
    - `#bold` and `#italic` are out of the keys of a lay-out and of a
      measure: a label that turns bold is drawn anew, not laid out
      again. A color never was in them: a hover that changes a button's
      look lays out no text and shapes none.
    - The engine's maps keyed by a text's hash take that hash as it is,
      not hashed a second time: a kept answer costs about 100
      instructions less.
    - Not built: a paragraph, or a group of them, as the unit a long
      text keeps (open point 12).
    - Tests, each red with its rule broken: in `crates/gogo-text/tests/text_engine.rs`
      `a_short_text_is_laid_out_once_for_its_measures_and_its_draw`,
      `a_kept_lay_out_answers_another_width_as_a_lay_out_at_it_does`
      (38 widths by 38 and four texts: the same size and the same
      glyphs as a lay-out at the width asked), and
      `a_label_that_turns_bold_is_not_laid_out_again`; in the notes
      example `a_hover_lays_out_no_text`.
    - Measured 2026-12-11 by Claude: this PC, a release build, the
      engine alone, 137 labels (the perf program's 69 texts, 60 list
      rows, and 8 sentences that wrap at 200 px), the median of 300
      runs, three rounds of each:

      | 137 labels | before (Storvald `c791c59`) | after |
      |---|---|---|
      | the layout's measures, first show | 796 to 805 µs, 284 allocations | 781 to 788 µs, 268 |
      | the layout's measures, then the renderer's measure and draw | 2,044 to 2,052 µs, 922 | 982 to 1,008 µs, 622 |
      | the renderer's measure and draw alone | 1,234 to 1,245 µs, 638 | 206 µs, 354 |
      | the layout's measures again, ten times, all kept | 110 to 113 µs | 84 µs |

    - The perf program's exact counts (`perf/expected_counts.txt`):
      `start_program` allocations 244 to 248, the shared buffers and
      the list of fonts made at a program's first text; no other count
      moved. The perf program measures its texts and draws none, so
      its counts do not show the draw's gain.
    - Tried first and dropped: each short text's places in lists of
      their own. The layout's measures cost 16 % more (906 to 919 µs)
      and a list page's first frame made 207 allocations more (1,009
      to 1,216). The shared buffers, the hash taken as it is, and a run's
      font found with no map took both back.
    - GitHub's perf job went red at `2c51e17` (Valgrind's instruction
      counts): a list page's first frame +3.38 % (17,004,778 to
      17,579,324), the controls page's +3.17 %, `start_program`
      +3.07 %. The perf program measures its texts and draws none, so
      it paid for the places a draw reads and saw nothing of the
      draw's gain; and the places cost more than they had to. By
      function (`functions/` on branch `perf-data`): `parley`'s walk
      of a line's runs +206K and of their glyphs +183K, `place_line`
      +91K, a second hash of each text +69K, a font's key split into
      face and style several times a measure +19K.
    - Fixed 2026-12-11 by Claude: a line's runs are walked once, not
      twice; whether a short text's own font drew it whole
      (`is_settled`) is read off its places, not off one more walk of
      its layout; a call hashes its text once, and the keys of its
      measure, narrowest width and shape are made of that hash
      (`key_with`); a font's key is split once a call. Measured as
      above, `2c51e17` and the fix in turns, the same hour:

      | 137 labels | `2c51e17` | fix |
      |---|---|---|
      | the layout's measures, first show | 762 to 769 µs | 718 to 726 µs |
      | the layout's measures, then the renderer's measure and draw | 973 to 981 µs | 909 to 911 µs |
      | the renderer's measure and draw alone | 200 to 202 µs | 180 to 182 µs |
      | the layout's measures again, ten times, all kept | 82 to 84 µs | 60 to 61 µs |

      Allocations the same in each row; the perf program's exact
      counts did not move. GitHub's instruction counts of the fix
      (`6b206db`, the job green): a list page's first frame 17,579,324
      to 16,880,016 (-3.98 %; -0.73 % against `c791c59`, before RT6),
      the controls page's 4,302,175 to 4,120,199 (-4.23 %; -1.2 %),
      `start_program` 729,194 to 709,767 (-2.66 %; +0.32 %, the shared
      buffers made at a program's first text, as its 4 allocations
      more).
  - Built 2026-12-11 by Claude, groups of paragraphs (open point 12, as
    the PLAN above says; `crates/gogo-text`):
    - A text of 2 KB or more (`GROUPS_FROM_BYTES`) is cut into groups at
      its line ends (`cut_into_groups`). A group's lay-out is kept by a
      hash of its text, size, face and the text's reading direction,
      and serves every text that has the group. A text's cut is kept
      (`KeptCut`, for 64 texts); a call on a text whose groups no call
      changed since reads what its last call found, with no walk of
      its groups.
    - Every group reads in the whole text's direction (`text_direction`,
      parley's own rule), from `icu_properties` 2.4.0, the version and
      switches parley's engine has: no crate more is built.
    - A text being laid out keeps its own groups when the engine drops
      lay-outs to make room (`LAYOUTS_KEPT`, `LAYOUT_TEXT_BYTES_KEPT`).
    - `TextWork::texts_laid_out` counts groups.
    - Found while building, against the PLAN's "an edit changes at most
      two groups": an edit that makes a group shorter may end it at a
      later paragraph, and move the next group's end too, for a group
      or two. On 100 KB of generated lines, 121 edits of 123 (a word
      put in, a line taken out, a line split) changed one group, 2
      changed two, none more.
    - Measured 2026-12-11 by Claude: this PC, a release build, the
      engine alone, 16 px Roboto, lines 900 px, Storvald's own docs and
      Rust source; the same engine with groups and with every text one
      group (`lay_out_long_texts_whole`); the median of 5 runs (1 MB)
      and 15 (100 KB):

      | 1 MB | whole | groups |
      |---|---|---|
      | docs: first measure | 249 to 262 ms, 230 allocations | 219 to 235 ms, 4,007 (255 groups) |
      | docs: a word added at the end | 262 to 278 ms | 1.26 to 1.28 ms |
      | docs: a word put in the middle | 263 to 282 ms | 2.28 to 2.38 ms |
      | docs: measured again at 600 px | 13.7 to 14.2 ms, 79 allocations | 10.7 ms, 1,729 |
      | docs: the first screen drawn after a word added | 1.31 to 1.39 ms | 1.42 to 1.46 ms |
      | Rust: first measure | 253 to 271 ms, 377 allocations | 212 to 226 ms, 3,817 to 3,876 (264 to 265 groups: the source changed between the runs) |
      | Rust: a word added at the end | 262 to 278 ms | 1.33 ms |
      | Rust: a word put in the middle | 262 to 281 ms | 2.10 to 2.24 ms |
      | Rust: measured again at 600 px | 13.8 to 14.1 ms, 79 allocations | 14.0 to 14.8 ms, 1,627 |
      | Rust: the first screen drawn after a word added | 1.36 to 1.42 ms | 1.44 to 1.50 ms |

      | 100 KB | whole | groups |
      |---|---|---|
      | docs: first measure | 21.4 to 23.2 ms | 20.7 to 22.0 ms (26 groups) |
      | docs: a word added at the end | 22.7 to 23.8 ms | 0.16 to 0.17 ms |
      | docs: a word put in the middle | 22.7 to 23.8 ms | 2.0 to 2.2 ms |
      | Rust: first measure | 20.8 to 22.8 ms | 19.9 to 21.6 ms (26 groups) |
      | Rust: a word added at the end | 22.1 to 24.2 ms | 0.15 to 0.16 ms |
      | Rust: a word put in the middle | 22.1 to 23.5 ms | 0.64 to 1.03 ms |
      | the first screen drawn after a word added, both | 1.11 to 1.25 ms | 1.13 to 1.21 ms |

    - A group costs about 15 allocations at its first lay-out and about
      6 when its lines are broken again (inside parley), at no more
      time.
    - Not found why: at 1 MB the first screen's draw makes its quads in
      0.29 ms against 0.23 to 0.25 whole (21 runs each); the walk of
      the groups was not it (255 lookups, a few µs), and its code per
      line is a lookup and a slice more. 100 KB draws the same.
    - Tests, each red with its rule broken. In `parley_parts.rs`, run
      in the published package too (no font):
      `a_long_text_is_cut_at_line_ends_into_groups_of_a_few_kb` (red: a
      line end kept in its group; the last paragraph in a group with
      others; groups ended by length alone),
      `an_edit_changes_one_or_two_groups_of_a_long_text` (red: groups
      ended by length alone),
      `a_text_reads_in_the_direction_of_its_first_letter_that_has_one`.
      In `tests/text_engine.rs`:
      `a_word_added_to_a_long_text_lays_out_its_last_paragraph` (280
      KB, past `LAYOUT_TEXT_BYTES_KEPT`; red: the text's own groups
      dropped to make room; a line read from the wrong group),
      `a_word_put_in_the_middle_of_a_long_text_lays_out_its_group`
      (red: texts kept whole),
      `a_text_cut_into_groups_measures_and_draws_as_laid_out_whole`
      (Storvald's own source, prose, CRLF, empty lines, tabs, a Hebrew
      first paragraph; three widths: the same size, narrowest width and
      quads; red: no direction set, a line end kept in its group, a line
      read from the wrong group), and
      `a_long_text_draws_as_laid_out_whole_after_its_groups_changed`
      (red: no new check after another text broke a shared group's
      lines, or after lay-outs were dropped to make room; a narrowest
      width read off groups at two widths taken as a check; no check).
    - Left in RT6: how long kept lay-outs live (the point above,
      "Open; needs a measure").
  - Measured 2026-12-11 by Claude, how long kept lay-outs live (the
    point above, "Open; needs a measure"): this PC, a release build, the
    engine alone, 16 px Roboto, Storvald's own docs; heap bytes counted
    by the bench program's allocator; times the median of 15 runs (5 for
    1 MB and for two texts side by side).
    - What kept lay-outs hold:

      | texts | text | held | freed when the lay-outs were dropped |
      |---|---|---|---|
      | 1,024 labels of 64 to 200 bytes, lines 300 px | 72 KB | 4.5 MB | 3.3 MB: 47 bytes a byte of text, 3.3 KB a label |
      | 200 paragraphs of 100 to 600 bytes, lines 900 px | 47 KB | 2.2 MB | 1.9 MB: 42 bytes a byte, about 10 KB a paragraph |
      | 100 KB of docs (26 groups) | 100 KB | 5.9 MB | 4.0 MB: 41 bytes a byte |
      | 1 MB of docs (255 groups) | 1 MB | 42.5 MB | 40.4 MB: 40 bytes a byte |

      "Held" counts the engine's own buffers grown for the texts too.
      Today's 256 KB of text (`LAYOUT_TEXT_BYTES_KEPT`) is then about 10
      MB of lay-outs; its comment says 15 MB, and `LAYOUTS_KEPT`'s says
      60 bytes a byte of text and 1 KB besides.
    - What a dropped lay-out costs when it is needed again:

      | case | kept | dropped |
      |---|---|---|
      | 50 paragraphs (12 KB) measured at 900 px, then at 600 px (a phone turned) | 0.053 ms, 15 allocations, none laid out | 2.76 ms, 600 allocations, 50 laid out |
      | 1 MB of docs drawn, then scrolled two lines (40 px) | 0.26 ms, none laid out | 229 ms, 255 groups laid out |

    - Today a text past 256 KB loses its lay-outs to the next text of 64
      bytes or more laid out anywhere. A status line of 71 bytes
      measured between the draw and the scroll above took the scroll
      from 0.26 ms to 229 ms, and the status line's own measure from 0.06
      ms to 2.2 ms (the 40 MB freed). 100 KB is under the limit: the same
      status line drops nothing (the scroll 0.06 ms either way).
    - Two texts that together pass 256 KB drop each other's lay-outs at
      every new line: two of 160 KB side by side, both scrolled 40 px a
      frame for 10 frames, 70 ms a frame, every group of both laid out
      again every frame (84 a frame). Two of 100 KB: 0.075 ms a frame,
      none laid out.
    - USER SEES today: a long file (past 256 KB) on screen, and a status
      line or a hover tip of 64 bytes or more that changes: the next
      scroll of the file stops the app for a quarter of a second on this
      PC. Two files of 160 KB side by side (a diff) scroll at 14 frames a
      second.
    - PROPOSED by Claude, not agreed: keep today's limits, and drop by
      use, as the atlas's pages and big glyphs are already dropped. When
      a lay-out would take the engine past `LAYOUTS_KEPT` or
      `LAYOUT_TEXT_BYTES_KEPT`, the lay-outs used longest ago are dropped
      first, and never one that a text drawn or measured in this frame
      or the frame before used. The frame before too, because a page's
      measures run before the renderer's `start_frame`.
      - A text drawn from its kept quads counts as used. A text of groups
        notes its use on its kept cut (one lookup), not on each group.
      - Before a host's first `start_frame` nothing counts as used: a
        host that only measures (a test, the perf program) keeps today's
        rule.
      - The status line then drops nothing of the long text on screen,
        and the two files side by side keep both: what shows is kept
        however big, as an atlas whose pages all show gets one more (two
        files of 160 KB: about 13 MB of lay-outs while they show).
      - Off screen, lay-outs stay while under the limits: a page shown
        again at a new width breaks its paragraphs' lines again (0.05 ms)
        and does not lay them out (2.8 ms).
      - Not proposed, Zed's rule (keep what the last two frames used,
        drop the rest): a text off screen for two frames is laid out
        again when it next needs a line, so a page shown again at a new
        width lays out every paragraph (2.8 ms for 50), and a long text
        scrolled after it was hidden lays out whole (229 ms at 1 MB).
      - Not measured: the rule's own cost, a note of use for each long
        text drawn in a frame and a walk of the lay-outs when a limit is
        reached. Measured when built.
      - The comments of `LAYOUTS_KEPT` and `LAYOUT_TEXT_BYTES_KEPT` are
        corrected with it to the bytes above.
    - DECIDED 2026-12-12 (the user): "yes, build the proposed rule".
  - Built 2026-12-12 by Claude, lay-outs dropped by use (the rule
    above; `crates/gogo-text`):
    - Each kept lay-out, and each long text's kept cut, notes the frame
      a text last used it (`used_in_frame`): laid out, read, or drawn
      from quads made of it. A draw from kept quads notes its use with
      one lookup (`note_drawn`): on the lay-out of a text of one group,
      on the cut of a text of several, whose groups take it when room is
      made.
    - Past `LAYOUTS_KEPT` or `LAYOUT_TEXT_BYTES_KEPT` the lay-outs used
      longest ago go first, down to three quarters of each limit, so new
      texts laid out one after another at a limit walk the lay-outs once
      every few hundred. None goes that a text used in this frame or the
      frame before, nor one of the text being laid out.
    - The cuts follow the same rule at `CUT_TEXTS_KEPT`. A text drawn
      from its kept quads whose cut was dropped is cut again, so its use
      is noted while it shows.
    - Before a host's first `start_frame` nothing counts as used: past a
      limit every lay-out but the new text's goes, as before.
    - Public API: `CUT_TEXTS_KEPT` is public, as the other limits are;
      `TextWork::texts_cut` counts texts cut into groups (a cut hashes
      the text's bytes about twice). A caller that builds a `TextWork`
      field by field no longer compiles; none in Storvald or FanRust
      does.
    - The comments of `LAYOUTS_KEPT` and `LAYOUT_TEXT_BYTES_KEPT` give
      the bytes measured above.
    - Measured 2026-12-12 by Claude: as above, the bench program built
      on the code before and after, run in turns, two rounds each:

      | case | before | after |
      |---|---|---|
      | 1 MB drawn in three frames, a status line laid out, the text scrolled two lines | 222 to 229 ms, 255 groups laid out | 0.26 to 0.28 ms, none |
      | the status line's measure, after 1 MB drawn | 2.68 to 2.72 ms | 0.033 to 0.035 ms |
      | two texts of 160 KB side by side, scrolled a line a frame | 67 ms a frame, 84 groups laid out a frame | 0.10 to 0.11 ms, none |
      | 200 paragraphs drawn from kept quads, a frame | 0.470 to 0.486 ms | 0.456 to 0.484 ms |
      | 1 MB drawn from kept quads, a frame | 0.199 to 0.200 ms | 0.199 ms |
      | 2,000 labels laid out one a frame, past `LAYOUTS_KEPT` | 0.0166 to 0.0167 ms a label, 24,001 allocations | 0.0166 to 0.0167 ms, 24,003 |
      | 20 words typed at the end of 1 MB, one a frame, its first screen drawn | 1.664 to 1.667 ms a word, 769 allocations | 1.643 to 1.650 ms, 751 |

    - Allocations: 2 once per engine, the two lists the engine makes
      room with, kept (`room_own`, `room_old`); before, a drop for a
      text of several groups made a list of them, so typing into a text
      past a limit allocates one less a key. Memory: 16 KB more for
      1,024 labels kept (0.3 %), the frame number each lay-out holds.
    - Tests in `tests/text_engine.rs`, each red with its rule broken
      (12 rules broken one at a time, each red where expected):
      `a_long_text_on_screen_keeps_its_lay_outs_when_a_label_is_laid_out`
      (red: no use kept from this frame and the one before; no note on
      a draw from kept quads; a cut's use not given to its groups),
      `two_long_texts_on_screen_keep_each_others_lay_outs` (red: the
      same, and a call answered from a text's kept cut counting as no
      use), `past_the_kept_lay_outs_the_ones_used_longest_ago_are_dropped`
      (red: newest first; a lay-out made, or one measured again, counting
      as no use), `before_a_first_frame_a_limit_drops_every_other_lay_out`
      (red: lay-outs before a first frame counting as used),
      `a_long_text_on_screen_keeps_its_cut_when_many_texts_are_cut`
      (red: every cut dropped at the limit),
      `a_long_text_back_on_screen_is_cut_again_and_keeps_its_lay_outs`
      (red: no cut made again on a draw), and
      `a_text_measured_before_a_frame_starts_keeps_its_lay_outs_through_it`
      (red: only the frame being drawn counting). The text's own groups
      kept: `a_word_added_to_a_long_text_lays_out_its_last_paragraph`
      (red when not).
    - Storvald's tests 2,021, each package alone 1,722; FanRust's
      2,698; all passed.
    - GitHub's run of `6f3c2fc` (2026-12-12): the perf job green, no
      instruction count moved past 0.11 % (opening the list page +0.10 %
      and +0.11 %, the most); Windows and the packages green; Linux and
      macOS red, as since before 2026-12-06.
  - DONE 2026-12-12 (Claude): every point of the proposal is built and
    its three checks pass (`a_hover_lays_out_no_text`,
    `a_word_added_to_a_long_text_lays_out_its_last_paragraph`,
    `a_short_text_is_laid_out_once_for_its_measures_and_its_draw`). The
    looks of a run come with RT2: there, too, a look that only paints
    stays out of the lay-out's key.

- P2 · <span style='color:red'>TODO</span> · **RT7: A long text: megabytes, maybe gigabytes.**
  The user's goal 3: "Support for large texts (MBs+ maybe GB),
  including editing potentially."
  USER SEES: today a text is one string laid out whole.
  What the sizes ask for:

  | Size | What works |
  |---|---|
  | a label, a paragraph | RT2's one string and runs |
  | kilobytes to a few megabytes (a Markdown file, a long reply) | a list of blocks, each a paragraph (RT2) or a row with a node; only blocks in view are laid out; a block not seen yet has a guessed height |
  | hundreds of megabytes and more | the file is mapped, not read; the text is pieces that point into the file; a paragraph is made only for lines in view; line ends are counted in the background |

  - One string with one run list does NOT stretch to a long text: an
    insert in the middle moves every later byte and every later run.
  - **A rope** is a balanced tree whose leaves are small pieces of the
    text and whose inner nodes hold sums (bytes, lines). An insert and
    "which piece holds line N" cost a walk down the tree. Zed's is a
    tree of chunks of up to 128 bytes, each with a bit per byte for
    line ends and tabs, and sums of bytes, letters, lines and the
    longest line. The Rust crates `ropey`, `crop` and `jumprope` are
    ropes of plain text.
  - A rope crate keeps TEXT only. Heights, runs and rows with nodes
    need a second tree kept in step with it. Zed's own tree takes any
    item with any sum, which is the tool for "blocks with their bytes,
    their lines and their heights" in one tree. It is a crate of its
    own since 2026 (`gpui_sum_tree`, Apache-2.0). Zed's rope and its
    text buffer are GPL and not published: not for use here.
  - No editor in Rust that was looked at opens a file of gigabytes
    without reading it whole: Zed refuses a file of 6 GB or more,
    Helix reads the whole file into its rope. See "What is out there".
  - A gigabyte of text is ten to twenty million lines. A struct per
    line would cost more memory than the text. So in a file that big a
    leaf is a PIECE of many lines, and a paragraph exists only near the
    view.
  PROPOSED by Claude, not agreed:
  - The long text is a type of its own (a document), not a Label with a
    long string. It is asked by range ("the blocks between y1 and y2",
    "the bytes of block N"), never handed out whole, so what is under
    it can change with no change to callers.
  - Built first: a list of blocks, for the Markdown view and a reply
    (kilobytes to megabytes).
  - Built when a program needs it: the tree and the mapped file.
  Open, the user's to rule:
  8. Is a gigabyte file a case to build for now, or one the API must
     only leave room for? PROPOSED: leave room, build for megabytes.
     DECIDED 2026-12-09 (the user): "gigabytes leave room: yes".
  9. The tree, when it comes: a rope crate with a second tree,
     `gpui_sum_tree`, or a small tree of our own (a few hundred lines,
     no new dependency). Needs a trial.
  Check: open a 10 MB text and time its first screen; scroll to its
  end; the engine's counts show only the blocks in view laid out.
  DESIGN, confidence medium.
  - Measured 2026-12-11 by Claude (RT6, how long kept lay-outs live):
    a kept lay-out holds about 40 bytes for each byte of its text. A 1
    MB text laid out whole, in groups, holds 40 MB; at that rate 10 MB
    of text would hold about 400 MB. So "only blocks in view are laid
    out" is what keeps a long text's memory in bounds too, not only its
    first screen's time.
  - DECIDED 2026-12-12 (the user, "Build as proposed" for RT9 and RT7
    together): the long text is a type of its own, asked by range; the
    list of blocks is built now, for the Markdown view and a reply; the
    tree and the mapped file wait for a program that needs them.
  - PROPOSED by Claude 2026-12-12, for the user, not built: how a view
    lays out only the blocks in view. Not decided while the user was
    away: it is a new kind of node, days of work, and RT12's viewer
    grows out of it.
    - **A. A kind of its own, `Document`** (name not settled):
      `Document notes markdown=true, width=fill, height=fill { Run h1
      font_size=28 }` scrolls itself, and code writes
      `host.ui.set_markdown(NAMES.notes, &file)` as for a Label. The engine
      keeps each block's height (laid out, or guessed from its letters
      and the width), lays out and draws the blocks in view only, keeps
      what is in view still when a guess above it is corrected, and lays
      out the rest while the program waits. A link in it is pressed as on
      a Label.
      - For: one line in the file and the call a Label takes; the engine
        sees every block, so the scroll bar, the still view and a press
        are right; RT12's selection, caret and code view grow from it.
      - Against: the layout, the draw, the hit and the scroll learn a node
        that holds many texts: the biggest change since the List.
    - **B. A Scroll that gogo fills with a few Labels**: a space above,
      some Labels, a space below; at each scroll the runtime gives the
      Labels the blocks in view and sizes the spaces from the heights.
      - For: a Label already lays out, draws and presses a link; less new
        engine code.
      - Against: a Label changes its text while the reader scrolls (a
        layout of it in that frame); a corrected guess moves the content
        unless the scroll is set back by hand; nodes the file never
        wrote; RT12's selection across blocks would cross Labels.
    - Claude's pick: A, the long-term way.
    - Also for the user: the theme word for code's font (in the proposal
      the user agreed to): gogo would read a page value of a fixed name
      that the file never declares as gogo's. `Run code font=$mono`
      already does it where the reader sees it. Proposed: no theme word;
      a Markdown Label's `Run code` gives code its font.
    - The user, 2026-12-13: "Document control sounds good. What are other
      options considering long term ergonomics, ideal case, performance,
      selection, editing?"
      PROPOSED by Claude 2026-12-13, not agreed. The other shapes:
      - **Label grows up**: a Label with a long text lays out only what
        is in view. Against: a Label that turns into a scroller past
        some length; `height=hug` of 10 MB needs every height.
      - **B above, a Scroll of Labels.**
      - **A List of blocks**, a template for each kind of block: a List
        already lays out only the rows in view (D121); a code block's
        template could hold a copy Button. For: every block's look is
        plain gogo. Against: a selection across rows needs the rows to
        talk to each other (Flutter's `SelectionArea`), and a row that
        scrolls out is dropped with its part of the selection; nodes for
        every block in view; Enter in a paragraph removes one row and
        adds two.
      - **The program keeps the text, the view asks by range** (a trait:
        how many blocks, a block's text, a guessed height): for a file of
        gigabytes or an editor with its own rope. Goes with any shape.
      - Claude's pick: A, one `Document` that lays out its text blocks
        itself, so one selection and one caret cover them all, and whose
        other blocks (a picture, a table, a code block's copy Button)
        are nodes from a template, each laid out as one block, as Apple's
        TextKit 2 (views for attachments) and WPF (`BlockUIContainer`)
        do. It keeps its own text by default; the range API leaves room
        for a program's.
      Choices inside A, each with Claude's pick:
      - Scrolling: it scrolls itself and takes statics (a header above
        the text that scrolls with it), as a List does (D121).
      - Reading: one fast pass finds where blocks end; a block's marks
        are read when it first comes into view.
      - Heights: a block laid out keeps its height; others are guessed
        from their letters and the width; the line at the top of the
        view stays still when a guess above it is corrected (browsers'
        scroll anchoring). Sums in a list for megabytes; a tree when an
        edit in a long text must move them.
      - Memory: lay-outs only near the view (RT6 measured 40 bytes kept
        for a byte laid out: 1 MB laid out whole holds 40 MB).
      - Selection: two places in the SOURCE text (a byte newtype), not in
        laid-out lines, so selecting all of 10 MB and copying it lays
        nothing out. Copy gives the words as shown (no stars), as a
        browser does; code may ask for the source. Mouse: drag, double
        click a word, triple click a paragraph, shift click; touch: a
        long press and two handles.
      - Editing: the source text is the truth. An edit changes the
        source; only the blocks it touches are read and laid out again;
        undo is a list of source changes; a caret and a selection are
        anchors that move with edits (Zed's word). Plain and code text
        first (RT8); Markdown edited in place later (the block with the
        caret shows its marks, as Typora and Obsidian do). The other
        model, blocks as the truth (WPF's `RichTextBox`, ProseMirror),
        makes Markdown an export and needs an editor of structure.
      - Looks: the same slot words as a Label (RT9, the user's review
        2026-12-13).
      - Code: `set_markdown` and `set_text` (the call says Markdown or
        plain: a log with stars must not turn italic); a call that adds
        to the last block, for a reply that grows; the selection;
        scrolling to a place; a link's press on `on:run_activate=`.
      - Name: `Document`. The docs call a `.gogo` file "a document" in a
        few places ("document-level" styles): those would say "file".
      - Build order: a read-only view of megabytes (blocks, guessed
        heights, scroll, links, looks); selection and copy; pictures
        (RT9, C) and other blocks; editing (RT8); the tree and the mapped
        file when a program needs gigabytes.
      Check (added): a 10 MB Markdown file's first screen timed; a scroll
      to its end with only blocks in view laid out; select all and copy
      with no lay-out; a reply fed word by word lays out one paragraph a
      frame.
      - DECIDED 2026-12-13 (the user): "Document - yes per your proposal,
        build". Looks: the user kept `Run h2` (RT9, the review of
        2026-12-13), so a `Document`'s parts are its `Run h1` … children,
        as a Label's are, not slot words.
      - Built 2026-12-13 by Claude, step 1 of the build order: a
        read-only view of megabytes.
        - First, the blocks a long text is read into (`ec9716d`): a link
          was a format of its own, so a text of 10 MB with a link a
          paragraph made 25,000 formats, each new run searched them all,
          and a text with more than 65,536 links stopped the program. A
          link is now kept beside its run (`Blocks::link_runs`). Measured
          on the PC, release build, 10 MB of Markdown (196,784 blocks):
          `read_markdown` 1.32 s before, 99 ms after; pulldown-cmark's own
          parse of it is 80 ms.
        - `Document` (`crates/gogo-ui/src/document.rs`): code writes its
          text (`set_markdown`, `set_text`, the new `append_markdown`); it
          keeps the text as blocks and lays out the blocks in view and half
          a view above and below; every other block's height is guessed
          (half an em a letter, 1.25 ems a line). A guess corrected above
          the view moves the offset by as much, so what shows stays
          still, and a drag or a glide on the Document moves with it
          (`Runtime::scroll_shifts`). Scrolled to its end, it stays at its
          end. It scrolls itself, as a List does; its other children are
          statics above the text; its `Run h1` … format its parts; a link
          in it is pressed and opened as on a Label (`on:run_activate=`,
          `link_url`). The blocks in view are drawn from a few of the
          page's rich texts, given back when a block leaves the view.
        - DECIDED by Claude while building, for the user's review:
          1. **The whole text is read at once**, not "a block's marks read
             when it first comes into view" as proposed: 10 MB reads in
             99 ms, 80 ms of it pulldown-cmark's parse, which finding the
             blocks' ends needs anyway; reading the marks later would save
             about 20 ms.
          2. **The bar's lane is kept while the text is shorter than the
             view** (`bars=never` keeps none): a reply that grows past the
             view is not laid out again 4 epx narrower when its bar shows.
             Visible: a short text sits 4 epx short of the right edge.
          3. **Room between blocks**: `spacing=`, 0.75 em unwritten; a
             third of it between two items of a list, half as much again
             above a heading, none between two lines of plain text.
          4. **Plain text is a block a line** (`BlockKind::Line`, a new
             kind of block), its stars and hashes letters.
          5. **A Document takes no `text=`** (G2002, with its own message):
             its text is code's. A text a file writes stays a Label's.
          6. **The draw reads the offset the Document's lay-out settled
             on**, not the look's, which learns of a correction a frame
             later: a correction shows in the frame it is made.
          7. **Scrolled to its end, a Document stays at its end** when a
             guess near the end is corrected or its text grows: a reader
             at the bottom of a reply sees its newest words, as in a chat.
             Only for a text that scrolled: a reply that still fits its
             view keeps its start in view. Found by this build's test: a
             Document scrolled to its end showed its last paragraph just
             under the view once the guesses near the end were corrected.
          8. **G9015 also for a Document**: inside a Scroll, under an
             anchored or hug stack, or with its own `height=hug`, its text
             has no room (its own size is its statics').
          9. `on:hover=`, `on:wheel=` and `on:pointer=` on a Document are
             G0072, as on a Scroll; `on:run_activate=` is heard.
          10. **`Blocks::block` gives a block's words without its links**;
              the new `Blocks::write_block` gives one block as a rich text
              with its links and their addresses.
          11. Its looks: an item of a list moves in 1.6 em a list, its
              bullet or number in that room; a quote 1 em a quote, a 3 epx
              bar each, in the text's color at 30 %; a block of code on a
              plate of code's tint, 8 epx of room, 4 epx corners, its runs'
              own backgrounds dropped; a rule a line 1 epx tall.
        - Names: `Document`, `Kind::is_scroller`,
          `Runtime::append_markdown`, `PageUi::append_markdown`,
          `Blocks::write_block`, `Blocks::kind`, `BlockKind::Line`,
          `layout::document_lane`; inside the crate `DocumentView`,
          `ViewPlace`, `Measure`, `LaidOut`, `ShownBlock`, `DocumentLook`,
          `read_plain`, `Runtime::read_documents`,
          `Runtime::lay_out_documents`, `Runtime::scroll_shifts`.
        - Breaks: `Kind` has `Document` (a `match` on it needs an arm);
          `BlockKind` has `Line`; `Blocks::block` drops the links;
          `set_markdown`, `set_text` and `link_url` answer for a Document;
          G2028's, G0072's and G9015's words name the Document.
        - Limits: an offset is an `f32`: 10 MB is about 8 million epx
          tall, where an offset moves in steps of about 1 epx (the tree
          for gigabytes, later, keeps them in `f64`). A Document's text is
          not read back (`text_of` answers for a Label).
        - Not built yet, the next steps: selecting and copying its text;
          pictures (RT9, C) and other blocks; editing (RT8); gigabytes.
        - Tests: `documents.rs` (12: the blocks near the view alone, the
          end reached, the view still when a guess above is corrected, a
          drag and a glide that go on while guesses are corrected, a link
          pressed where it shows, plain text, a reply that grows lays out
          its last block, a reply at the end keeps its end in view, few
          rich texts, a part's `Run`, the build's words and warnings);
          `markdown.rs` (a text of 70,000 links, a link that looks
          plain). 23 rules broken one at a time, each red.
        - Storvald's full run 2,164 passed, its packages run 1,843 and FanRust's 2,834, all passed; the perf suite's allocation counts passed; clippy has nothing on the changed lines (it found one needless clone, dropped). GitHub's run of `46c75c2`: Windows' and the packages' tests passed, Linux and macOS red as before (SV119); perf red, a still frame 6 instructions dearer, cause in [todo-perf.md](todo-perf.md) PF17.
        - Found while building, not changed (the user's to rule): on a
          Label, code's Markdown (`set_markdown`) is read again for a
          theme, a language or a page value, but not when code writes a
          part's `Run` (`set_prop(h1, FONT_SIZE, …)`): the heading keeps
          its old size. Checked 2026-12-13. A Document reads its parts'
          formats every frame and has no such gap. TODO.
      - Step 2, selecting and copying: DECIDED by Claude 2026-12-13, the
        details of what the user agreed to ("Selection: two places in the
        SOURCE text …"), for the user's review; being built.
        - A place is a byte of the text code wrote (a newtype); a block
          keeps where each piece of its words came from in that text, so
          a place maps to the words shown and back, exactly where the
          words are the text's own, at the start of a piece where they
          are not (an escape, an entity, a line end read as a space).
        - The text engine answers two new questions of a block's words:
          which letter a point is on, and the rectangles a range of them
          covers on its lines. Only the blocks in view are asked;
          selecting all of 10 MB and copying it lays nothing out.
        - Mouse: a press and a drag select (the wheel scrolls); a double
          click selects a word, a triple click a block, a shift click
          moves the selection's end; a drag past the view's edge scrolls.
          Touch: a drag scrolls; a long press selects a word and shows two
          handles to drag, as an Input's does.
        - Copy (the host's copy door, `Input::selected_text`): the words
          as shown, no stars and no bullets, a line break between two
          items of a list or two lines, an empty line between other
          blocks. Code reads the selection's places and the text between
          them as written.
        - A pressed Document takes the keyboard: Ctrl+A selects all,
          Escape drops the selection. The highlight is
          `selection_color=`, as an Input's.
      - Built 2026-12-13 by Claude, step 2 of the build order.
        - The text engine answers three questions of a rich text as it is
          drawn: the letter a point is on (`TextMeasure::rich_index_at`),
          the word (`rich_word_at`), and the rectangles a range of letters
          covers (`rich_range_rects`). gogo-text lays the paragraph out
          once more and asks `parley`'s selection (`parley::editing`),
          moved as the draw moves each line (its centering, half a line
          gap up) and with an isolated run's marks left out.
        - Each piece of a Document's words keeps where it came from in the
          text code wrote (`SourceMap`, inside the crate); a selection is
          two places in that text (`SourceByte`). A press asks for a place
          (`SelectAsk`), and the next frame's lay-out finds the letter in
          the blocks it shows; the selected words of each shown block are
          marked once and kept while the block stays in view.
        - Mouse: a press and a drag select; a double click a word, a
          triple click a block, and a drag after them goes on by words or
          by blocks; a shift click moves the end; a drag past the top or
          the bottom scrolls, and the end follows. Finger: a drag scrolls;
          a press held still half a second selects the word, shows two
          handles and raises the edit bar (Copy, All); a handle drags its
          end; a tap on the text drops the selection.
        - A pressed Document has the keyboard: Ctrl+A, a copy
          (`Input::selected_text`), the back key or Escape.
        - Code reads `Runtime::selected_places`, `selected_source` (the
          text as written) and `selected_words` (as shown, what a copy
          gives); TurboDot's `PageUi` has the three.
        - DECIDED by Claude while building, for the user's review:
          1. **A selection's end falls before the marks that close its
             words, its start after the marks that open them**: a
             selected **bold** word reads back as `bold`, not `bold**`;
             a click is that pair, so a drag either way starts right.
          2. **The mouse's press on a link opens the link** and selects
             nothing, as a browser's; a drag that starts on a link
             selects nothing.
          3. **A selection stays when the keyboard leaves the Document**:
             a press on a Button beside it keeps it, so that Button's
             code reads it. A click or a tap on the text, Escape and the
             back key drop it. The back key drops it before it goes back,
             as on a phone.
          4. **The edit bar on a Document shows Copy and All**, docked at
             the selected words, not at the whole text: a Document can be
             taller than the window.
          5. **Ctrl+X on a Document copies** and deletes nothing: the host
             reads one selected text for a copy and a cut, and a
             Document's text is code's. Visible: a cut leaves the words.
          6. **`selection_color=` unwritten is the text's color at a
             quarter** (an Input's is white at a quarter, on its dark
             plate): it shows on a light page and a dark one.
          7. **A drag past the edge scrolls 10 epx a second for each epx
             past it**, at most 2,400 epx a second.
          8. **A Document takes the keyboard, so Tab stops on it.** Arrow
             keys move the keyboard on, as from a Scroll; they do not
             scroll the text (not built).
          9. **A copy drops the room an item moves in**: a list's items
             copy as lines, a nested item as a line too.
          10. **The offsets a Document's lay-out moves are summed, a sum a
              Document**, and a glide follows them in its own step, not at
              every tick: a still frame asks nothing more (the cost
              GitHub's run of `46c75c2` found, [todo-perf.md](todo-perf.md)
              PF17).
        - Names: `SourceByte`, `Runtime::selected_places`,
          `Runtime::selected_source`, `Runtime::selected_words`, the same
          three on `PageUi`, `Page::selection_box`, `Input::drop_selection`,
          `PageStack::drop_selection`, `TextMeasure::rich_index_at`,
          `TextMeasure::rich_word_at`, `TextMeasure::rich_range_rects`,
          `TextEngine::rich_index_at`, `TextEngine::rich_word_at`,
          `TextEngine::rich_range_rects`; inside the crates `SourceMap`,
          `SelectAsk`, `SelectUnit`, `Selection`,
          `markdown::read_markdown_mapped`, `Runtime::ask_select`,
          `DocumentView::resolve`, `DocumentView::mark`,
          `Input::press_document`, `Input::tick_document_press`,
          `Input::tick_flings`, `EDGE_SCROLL_PER_SEC`,
          `EDGE_SCROLL_MAX_EPX_PER_SEC`.
        - Breaks: `TextMeasure` has three more methods (each with an answer
          of its own: a measure that lays text out answers them);
          `Input::selected_text` and `Input::select_all` answer for a
          Document; `Program::back` drops a Document's selection first; a
          Document takes the keyboard (Tab stops on it); the edit bar
          hides Cut and Paste on a Document; `selection_color=` is a
          Document's word.
        - Limits: only the blocks in view show their highlight and handles;
          a copy of a selection of 10 MB makes one string of its words; a
          word is `parley`'s (Unicode's rules), so the test measure's
          (letters and digits) is not the drawn one.
        - Tests: `documents.rs` (+9: a mouse's drag, double, triple and
          shift clicks, Ctrl+A and a copy, a selection while a reply grows,
          a long press with its finger's drag and its handles, a finger's
          sideways drag, a drag past the bottom, the back key, marks made
          once while scrolling; and `selection_color=` builds); gogo-text's
          `rich_text.rs` (+1: a point on a drawn rich text, on one line,
          wrapped, centered, with an isolated run).
        - Found by the red check: a finger's sideways drag on a Document
          with a selection, which no scroll takes, moved the selection's
          end (a press that selected was told by its having no scroll). A
          press that selects is now marked as such (`Input::selecting`):
          the mouse's, a long press's, a handle's.
        - Perf: a Document's read of 10 MB with the map of its pieces,
          steady frames 107.5 to 107.9 ms before and 107.9 to 108.1 ms
          after (a release build on the PC); a compare of each text's
          letters made it 118 ms, so a text's own letters are told by
          their address in the source.
        - Storvald's full run 2,174 passed, its packages run 1,852 and
          FanRust's 2,844, all passed; clippy has nothing on the changed
          lines; 32 rules broken one at a time, each red. GitHub's run of
          `282c043`: Windows' and the packages' tests passed, Linux and
          macOS red as before (SV119); perf red on the list page's second
          first frame, +0.41 % that undoes step 1's −0.40 % (where the
          compiler put one function's code, [todo-perf.md](todo-perf.md)
          PF17); a still frame −1.32 %.
      - Step 3, pictures (RT9's C) and other blocks: PROPOSED by Claude
        2026-12-13, not agreed. Text themes (RT9) came first, built
        2026-12-13, so a picture's looks have a home. What a picture
        needs that is not there: a box in a line with no node, a size
        before it loads, and a loader for an address that is no
        `res://`. A README shows how it reads:
        ```markdown
        ![Storvald](docs/logo.png)

        Build status: ![ci](https://img.shields.io/badge/ci-passing-green)
        ```
        - P1. **A picture alone in its paragraph is a block of its own**,
          as wide as it is, scaled down to the text's width, never up. A
          picture among words is a box in their line, at its size, scaled
          down to the width; its line grows taller, as a `{name}` box's
          does. Both in a Document and on a Label.
        - P2. **Before its size is known, its words show** in its place
          (the `logo` of `![logo](…)`), as a browser shows a picture that
          has not loaded. Once the size is known its block is laid out
          again: a Document keeps what the reader looks at still, as for
          a corrected guess. A picture the build holds (`res://`) has its
          size when the program starts, so it never moves the text.
        - P3. **Which addresses load**:
          - `res://`: a picture the build holds. The build also takes
            every `res://` picture named in a `.md` file under its
            `res_root`, so a help folder of Markdown files with pictures
            needs no list in code.
          - A file: an absolute path loads as written; a relative one
            (`docs/logo.png`) against the folder code gives with the
            text: `set_markdown_in(readme, &text, folder)`. With no
            folder, a relative path shows its words.
          - The web (`https://`): off unless the program turns it on and
            gives the loader (`ui.load_web_pictures(fetch)`, a function
            the program writes; TurboDot has no web client). Off by
            default because a web picture tells its server the text was
            read, which is why mail programs block them.
          - A file is read and decoded on a thread of its own, as a
            `loading=lazy` picture is: no frame waits for it.
        - P4. **Its looks are the text theme's**, a new `picture` line:
          `picture max_width=480, max_height=360, corner_radius=8,
          halign=center` (a block picture's place; `left` unwritten, as
          GitHub shows one).
        - P5. **A picture far from the view lets its pixels go**, and is
          decoded again when it comes back; its size stays, so nothing
          moves. Needed for a long text with many pictures.
        - P6. **Selected and copied as its words**: a copy gives `logo`,
          `selected_source` gives `![logo](docs/logo.png)` as written. A
          picture inside a link (`[![ci](…)](https://…)`) is pressed as
          the link.
        - P7. **A file's text** (`text=rich"""…"""`) takes a `res://`
          picture, held by the build; another address does not build,
          because the file's author can name the file. (Today any
          picture in a file's text is refused.)
        - P8. **Other blocks, after pictures**: a table as a grid, its
          cells' words wrapping, its columns as wide as their words ask
          and the width allows, its first row bold, its looks a `table`
          line of the text theme (`border_color=`, `header_background=`,
          `padding=`); `~~words~~` drawn with a line through them (a new
          `TextFormat` word). A task's box stays "☐ "/"☑ " letters; raw
          HTML and math keep showing their source.
        - Claude's picks: all of P1 to P8, pictures first and tables
          after, each its own commit. PENDING - the user's word.
        - DECIDED 2026-12-13 (the user): "3 allow by default / All the
          rest lg. Go". P3 changed: a web picture loads with no word from
          the program. Claude's note, decided with it for the user's
          review: TurboDot has no web client, so it gains one (`ureq`, its
          own certificates) behind a cargo feature on by default, which a
          program turns off to load none; a download and a picture are
          capped (bytes, pixels) so a picture from the web cannot take
          the program's memory. P1, P2, P4 to P8 as proposed.
        - DECIDED 2026-12-13 (the user): the web client is `ureq` with
          rustls's `aws-lc-rs` crypto ("Go with ureq and aws per your
          recommendation"). The user asked for a client with post-quantum
          key exchange, a Rust-only one first, then about a build for the
          web (wasm), the OS's own web client and `reqwest`. What Claude
          found:
          - `ring`, the crypto Claude first built in, has no post-quantum
            key exchange; rustls marks its provider old (0.23.48) and took
            it out on its main branch 2026-12-05. It moves either way.
          - `aws-lc-rs`: rustls's default, post-quantum on
            (X25519MLKEM768), every target; a C library.
          - Rust only: `rustls-graviola` (no C, post-quantum; x86_64 and
            aarch64 only, refuses older CPUs, not audited); the RustCrypto
            providers have no post-quantum or say "do not use in
            production"; the rest are one person's, and young.
          - The OS's own web client: post-quantum by default on Apple only
            (iOS and macOS 26); Windows has it off until an admin turns it
            on, Android not yet. Worth another look when both turn it on.
          - `reqwest`: `aws-lc-rs` by default too, but a whole async stack
            (`tokio`, `hyper`) for one thread that downloads pictures one
            at a time.
          - In a browser (wasm; TurboDot does not build for it today) no
            TLS crate runs: the browser's `fetch` downloads, post-quantum
            where the browser has it, and a picture from another site
            shows only when its server allows it (CORS), else its words.
            So a download function a target, the browser's when TurboDot
            builds for wasm.
        - Built 2026-12-13 by Claude: pictures, P1 to P7. PENDING - P8
          (tables, strikethrough), its own commit; RT17, a picture's Label
          in a Row as tall as its whole picture. RT17 built 2026-12-13
          (`42825b3`); P8 built 2026-12-13 (below).
          - DECIDED 2026-12-13 (the user): RT16's and RT17's fixes first,
            then P8 ("Build the fixes, then p8").
          - Markdown's reader keeps a picture's words and its address
            (`Blocks::push_picture`); one alone in its paragraph is a
            `BlockKind::Picture`; one with no words shows its file's name.
            `Blocks::write_rich_with(out, bullet, pictures)` and
            `write_block_with(index, out, pictures)` show each picture
            whose size is known in its words' place, as one letter
            (U+FFFC) whose `LineBox` holds the picture (`image`,
            `corner`).
          - gogo asks the host through the layout's measure:
            `TextMeasure::find_picture(address, folder)` answers
            `FoundPicture::Ready { image, size }`, `Loading` or `Missing`;
            `pictures_serial()` changes when a loading one lands, and each
            text that waited is written again in that frame. A `res://`
            picture is known at start, so it shows in the text's first
            frame. `set_markdown_in(&page, node, &text, folder)` gives a
            relative path's folder (Runtime and TurboDot's `PageUi`).
          - The text theme's `picture` line: `max_width=`, `max_height=`,
            `corner_radius=`, `halign=`.
          - A Document's picture block: its height guessed from its size,
            laid out again when it lands with the view kept still; a
            selection maps a block's letters to its written words and back
            (a shown picture is one letter); a copy gives its words, its
            source ends at its `)`.
          - The text engine makes a picture smaller to the line's width
            (`picture_box_size`, one rule for every engine and draw); the
            renderer draws it inside the rich text, its corners rounded in
            both shaders.
          - A file's `rich"""…"""` text: `res://` pictures go into the
            build; another address is G2026. The build also reads every
            `.md` file under the resource folder for `res://` pictures.
          - TurboDot (`text_pictures.rs`): files and, with the feature
            `web_pictures` (on by default), web pictures read and decoded
            on one thread; the loop is woken when one lands; uploaded as
            they land; past the GPU budget, the one drawn longest ago that
            the frame does not draw lets its pixels go, decoded again from
            its kept file when it shows.
          - Found and fixed while checking, each a difference a user can
            see: a selection that ends at a picture, or an entity
            (`&amp;`), that ends its paragraph took the blank lines after
            it into `selected_source` (`SourceMap::note` dropped a piece
            with no words; it keeps it now). A wrapping Label that fills a
            Row as wide as its children was as wide as its picture's whole
            size, past the view: a picture counts 0 wide in the narrowest
            width now. A try at that Row's height (each wrapping Label's
            height taken at the width it folds to) made FanRust's settings
            rows and Storvald's list taller, and was taken back: RT17.
          - PF17's fix folded in: `text_theme=`'s check out of the build's
            hot path (`text_theme_prop`, cold).
          - Checked: 11 tests in `tests/pictures_in_text.rs`, 1 in
            `document.rs`, 1 in gogo-text's `tests/rich_text.rs`, 5 in
            TurboDot (`text_pictures.rs` 4, `pages.rs` 1). 69 rules broken
            one at a time, each red (4 runs; the first found 8 green: 6
            tests made to see them, 1 rule was not the real guard, 1 redraw
            was done twice and went). Storvald's full run 2,209 passed,
            its packages run 1,886, FanRust's 2,874; clippy clean on
            changed lines.
          - Not checked by a test: the shaders' rounded corners and the GPU
            budget letting pixels go (both need a GPU frame); a page drawn
            again when a picture lands (`Program::take_landed_pictures`);
            a download from the web (needs the network); the 32 MB cap on
            a file; a Document with no picture loading keeping its blocks
            when another text's picture lands (a cost, nothing shown).
        - DECIDED by Claude 2026-12-13 while building, for the user's
          review:
          - A picture alone in its paragraph is drawn as its block's one
            letter, inside the rich text, not as a picture draw of its
            own: a Label and a Document share one road (the text engine
            sizes it, the renderer draws it). Nothing shows differently.
          - A picture sits on its line's baseline, as a word: its line
            keeps the letters' room below it (a few epx under a picture
            alone in its paragraph, as a browser shows a picture in a
            line).
          - `picture halign=` places a picture alone in its paragraph on a
            Document only. On a Label the picture follows the Label's own
            alignment: a Label lays its text out as one.
          - A picture fades with its words: drawn at its text color's
            alpha, as an emoji is.
          - Caps: a file or a download of 32 MB at most; a picture of more
            than 100 million pixels is not decoded; one of more than 8
            million, or wider or taller than 4,096, is made smaller to
            fit; the pictures of texts hold 64 MB of the GPU at most. P5's
            "far from the view" is built as "past the budget, drawn
            longest ago": a picture scrolled away and back soon keeps its
            pixels.
          - The web client (the user's pick above): `ureq` 3.6.0 on
            `rustls` with `aws-lc-rs`, its own certificates
            (`webpki-roots`), 30 seconds a picture, ureq's own user agent.
            A program that sets `rustls`'s process-wide provider gets that
            one instead. Built and checked for Windows and for Android
            (arm64, armv7) with the NDK's compiler alone.
          - FanRust takes TurboDot with `default-features = false`: it
            builds no web client (it shows no Markdown pictures).
          - The build's read of `.md` files skips `target` folders,
            folders whose name starts with a dot, and folders fenced by
            `.ignore`; a picture a `.md` file names with no file stops the
            build, naming the `.md` file.
          - `file://` addresses read as paths; `data:` and any other
            scheme show their words.
          - A picture inside a link is pressed over its whole height (a
            run's press place reaches the top of its tallest box).
          - A picture's narrowest width is 0, as a web page's picture with
            `max-width: 100%` adds nothing to its text's narrowest width.
        - Breaks: `Blocks::write_rich_with_bullet` is
          `write_rich_with(out, bullet, pictures)`; `LineBox` gains
          `image` and `corner` (a literal of it must write them);
          `TextPart` gains `Picture` (`TextPart::ALL` has 15);
          TurboDot's default features add `web_pictures`. New:
          `FoundPicture`, `PictureBox`, `picture_box_size`,
          `TextMeasure::find_picture` and `pictures_serial` (with
          defaults), `Runtime::set_markdown_in`, `is_picture_loading`,
          `PageUi::set_markdown_in`, `Program::on_text_picture_landed`.
        - Built 2026-12-13 by Claude: P8, tables and a line through words.
          - Markdown's reader: a table is a block a row
            (`BlockKind::TableRow { is_head }`), its cells' words a tab
            apart, a tab inside a cell's words a space; its head row
            bold; each table's columns' alignments kept beside the blocks
            (`Blocks::table_columns`: `:-:` centered, `--:` at the right).
            `~~words~~` is `TextFormat::is_struck_through`.
          - A Label shows a row a line, "  |  " between its cells, no
            empty line between two rows.
          - A Document lays a table out as a grid: each cell a rich text
            of its own, in its column, at its column's alignment. The
            columns are worked out once a table, from all its rows' words:
            each as wide as its widest cell on one line when they all fit;
            else each its longest word, and the room left shared as each
            would be wider, as a web page lays a table out. A line above
            each row, at its left, right of each cell and below the last
            row; the head row on `header_background=`. A press, a link, a
            selection's marks and handles work per cell; a copy gives
            tab-separated rows.
          - The text theme's `table` line: `border_color=`,
            `header_background=` (a palette word too), `padding=`.
          - gogo-text makes the line through (`RunRectKind::Strikethrough`,
            at the font's own place for it); gogo-wgpu draws it over the
            letters, TurboDot's CPU frame under them in their color.
          - Found and fixed while checking, each a difference a user can
            see: a reply that grows below a table laid the whole table out
            again at each word, its rows out of view back to guessed
            heights, so the scroll bar jumped; a table read again keeps
            its rows and columns now when the whole table is the same.
            Other picture looks (`picture max_width=`) kept a table's old
            columns. A table in a quote showed its words plain; they take
            the quote's look now, as GitHub shows them.
          - Checked: 11 tests in `document.rs`, 4 in `tests/markdown.rs`
            (one, "a table shows its source", replaced), 1 in
            `tests/text_themes.rs` and 2 of its refusals, 1 in gogo-text's
            `tests/rich_text.rs` and a case in another, 1 GPU picture test
            in gogo-wgpu, 1 CPU picture test in TurboDot. 57 rules broken
            one at a time, then 7 again: the first run found 7 green, each
            given a test, and the compiler's list of words a palette word
            is a color on was missing `header_background`. Storvald's full run 2,229 passed, its packages run 1,904, FanRust's 2,894, all passed, the count file unchanged; clippy clean on changed lines. After the run, clippy's 12 older warnings in five of the files P8 touched were fixed, and those crates' tests (the GPU's too) and the count gate run again, passed.
          - Not checked by a test: `header_background` in
            `PropKey::is_color` (no node takes the word, so no animation or
            item value reaches it); the GPU's line drawn over the letters
            rather than under (the same color, so no pixel differs).
        - DECIDED by Claude 2026-12-13 while building, for the user's
          review:
          - A row is one block, its cells a tab apart in its letters: a
            copy and `selected_words` give tab-separated rows, which a
            spreadsheet takes as a table.
          - gogo's looks with no `table` line: lines 1 epx in the text's
            color, dimmer (as a quote's bar and a rule); 0.35 em of room
            around a cell's words; no plate under the head row, which is
            bold.
          - A table only as wide as its columns when they fit, as GitHub
            shows one; it fills the width when they do not.
          - A triple click in a cell selects that cell's words, not its
            row.
          - A picture in a cell counts 0 wide in its column's narrowest
            width, as one alone in its paragraph does.
          - A table in a quote takes the quote's look on its words, with
            no bar beside its rows.
          - A long table's columns come from all its rows once, when one
            of its rows first comes into view: a table of thousands of
            rows measures each of its cells then, once.
          - A Label shows no column alignment: it lays its text out as one.
          - No `.gogo` word strikes through (a `Run` has no
            `strikethrough=`, a text theme no such word): Markdown's `~~`
            and `TextFormat` alone, as agreed. PROPOSED, not built: a
            `strikethrough=` on a `Run` and a text theme's parts, if
            wanted.
        - Breaks: `BlockKind` gains `TableRow { is_head }`,
          `RunRectKind` gains `Strikethrough` (a match on either must name
          it); `TextFormat` gains `is_struck_through` (a literal of it must
          write it); `TextPart` gains `Table` (`TextPart::ALL` has 16);
          `PropKey` gains `HeaderBackground`. New: `Blocks::table_columns`.

- P2 · <span style='color:orange'>PENDING</span> - the user's review of the names and the choices · **RT8: Editing.**
  Today an Input is one line of plain text; a key in it allocates 3 to
  7 times (the field's text is copied to a list of letters at every
  key).
  USER SEES: no editor for a long or a rich text.
  Not designed. What the points above must leave room for:
  - A caret and a selection are places in a block that stay right when
    text is put in before them (Zed calls them anchors).
  - A key changes one paragraph, and one paragraph is laid out again.
  - Composed input (an IME), undo as a list of small changes, copy and
    paste of a piece with its looks.
  - parley has an editor for one plain text (`PlainEditor`: caret
    moves, selection, composed input). It lays its whole text out, so
    it fits a field, not a long text.
  DESIGN.
  - The user, 2026-12-18: "maybe we add file editing? if we go about file
    editing, what are various approaches, existing crates (from what you
    remember and web search), pros and cons of each? […] let's design the
    editing".
  - The ways weighed 2026-12-19 (Claude; crates read on the web, none
    tried):

    | Way | For | Against |
    |---|---|---|
    | **A. `Document` learns to edit** | find, selection, line numbers, colors, drawing the view alone and the `.gogo` preview are there; every gogo program gets it; no new library to start | the caret, typing, undo and composed input are ours to write |
    | B. An editor crate under our drawing | undo, several carets, word moves are written | none is both established and published: see below |
    | C. The `Input` of many lines, as it is | days less work | lays all its text out at each key, has no undo, no line numbers, no colors: right for a prompt, wrong for a file |
    | D. A web view with Monaco or CodeMirror | a whole editor at once | a browser in the program: a second look, slower start, more memory, not gogo |
    | E. Another program's editor (VS Code, or `hx` and `edit` in our terminal) | almost no work | the person leaves the page; no Markdown view, no preview beside it |

    Editor crates: `cosmic-text` 0.19 brings a second text engine;
    `helix-core` is not published (a 0.0.0 stands in its place) and needs a C
    compiler; `floem-editor-core` 0.2.0 is of 2024 and Lapce itself uses a
    later one from Git; `editor-core` 0.5.0 lays text out on a grid of cells;
    `scrive-core` 0.3.3 has the right shape and began in 2026-07. Zed's
    `rope`, `text` and `editor` are GPL-3.0. Microsoft's `edit` keeps its
    buffer inside its program.
  - The text's form. Measured 2026-12-19 on the PC, a letter typed in the
    middle of one `String` with a list of where its lines start, both moved:
    12 us in 1 MB, 117 us in 10 MB, 4.4 ms in 100 MB. The largest source file
    here has 0.75 MB. So the form `Document` has stays, and `source_of` goes
    on giving one `&str`, which a rope cannot. A rope (`ropey` 2.0 is a beta,
    `crop` 0.4.3) waits for files of hundreds of megabytes (RT7). Not measured:
    the runs and the lay-out of the line that changed.
  - PROPOSED by Claude 2026-12-19, not agreed: A.
    - `Document code editable=true`. Beside it `Input` stays the field of a
      form. Refused: a new kind (`CodeEditor`), as a page would swap one node
      for another to edit what it shows.
    - The source text is the truth (decided 2026-12-13 for the Document's
      growth). An edit reads and lays out the lines it touches. Undo is a list
      of small changes (the place, what went, what came), letters typed in one
      go undone in one go; each has the place of the caret before it.
    - `on:edit=` hears each change, as on an `Input`.
    - Storvald: code opens ready to type in. A Markdown file opens as it reads,
      and "Edit" shows its source in the same place, the same lines in view.
      Typing in the text as it reads (Typora, Obsidian) comes later, if at all.
    - Saving: Ctrl+S, and by itself when the person leaves the file, closes
      the window or sends Claude a message, so Claude never works from an old
      text. A dot on the tab until then. Undo goes on past a save. The file
      keeps its line ends, its byte order mark and its encoding; it is written
      beside the old one and takes its place, as `settings.rs` does.
    - Claude or another program saves the file while it has unsaved changes:
      changes in different lines are put together (`similar` 3.3.0 merges
      three texts, Apache-2.0, no dependency), and a bar says so; in the same
      lines the bar shows both and asks.
    - Steps: 1. all of the above for plain text, with tab stops (RT12), Enter
      that keeps the indent, Tab and Shift+Tab on selected lines, composed
      input. 2. Colors for other languages than gogo: `syntect` 5.3 with its
      pure Rust part and `two-face` 0.5.3 for more languages, read on another
      thread, the state kept every so many lines; tree-sitter 0.27 is exact
      and reads a change alone, but needs a C compiler for itself and each
      language. 3. Replace, move and copy lines, several carets, the bracket
      that matches. 4. A language server (`gen-lsp-types` 0.11, which
      rust-analyzer uses; `lsp-types` has had no change since 2024).
    - Open for the user: A; the saving; Markdown behind "Edit".
  - DECIDED 2026-12-19 (the user): "I like way A". And, the same day: "maybe we
    have a dedicated crate for editor core that we make and maintain"; "goals:
    ergonomics, performance - especially startup, multi-cursor is always nice,
    similar experience to VS code even better, easy to maintain"; of
    `scrive-core` (MIT, "vibe coded"): "maybe we can reuse code after analyzing
    for issues? […] vs starting fresh?", then "if it matches Zed we have to be
    careful - better start from scratch perhaps"; of colors: "curious if we can
    do our crate or reuse syntect. partial syntax highlighting e.g. to show
    current screen first might be best for performance".
  - `scrive-core` 0.3.3 read and run 2026-12-19 (Claude): 9,900 lines of code,
    579 tests of its own, all passed; 400 random runs of edits, undo and redo
    agreed with a plain `String`. No code of Zed's found in it: compared with
    12 files of Zed's `rope`, `text` and `editor`, the longest run in common is
    31 words of code, two one-line functions; not one comment is shared. The
    names are Zed's (`sum_tree`, `fold_map`, `Bias`). Zed's `sum_tree` was not
    compared: it is Apache-2.0. What speaks against it:
    - `f(x, g(y))` typed gives `f(x, g(y)))`: a bracket in a bracket loses the
      mark that lets its end be typed over.
    - A caret stops inside an emoji, a flag and a letter with an accent of its
      own, and Backspace takes a part of it ("a deliberate non-goal").
    - Up and Down count cells of one width; a Document's lines fold and its
      letters differ in width.
    - A file with both kinds of line ends is saved with one.
    - It knows no composed input. It brings a rope, folding, completion and
      `syntect`, which we would not use: 2,000 of its 9,900 lines are the part
      we need.
  - PROPOSED by Claude 2026-12-19, not agreed:
    - A crate of its own, written from scratch, `gogo-edit` (free on crates.io).
      `gogo-ui` builds on it, for `Document` and `Input` both, so `turbodot-…`
      would be the wrong way round. No dependency on gogo, on a font or on a
      window: text in, text and carets out. What needs the lay-out (the letter
      above a caret, the end of a folded line) it asks through a small trait.
      For: thousands of random edits tested in a second with no window; every
      `Input` gets undo, word jumps and several carets too; usable without
      gogo. Against: one more crate to publish, and an API to keep.
    - Several carets from the first day: a selection is a list that mostly has
      one, as adding them later changes every function.
    - VS Code's behavior is the measure. Its editor's tests are MIT: 406 cases in
      `cursor.test.ts`, `linesOperations.test.ts`, `multicursor.test.ts` and
      `wordOperations.test.ts`. Those that apply are written again as ours, with
      Microsoft's notice.
    - Start: a file opens as today, with nothing of the editor made; the first
      key makes it.
    - Colors: the user, 2026-12-19: "we don't have to be exact, so custom
      highlighter for speed might work". Our own, in the same crate, as "Ctrl+/" and the closing bracket
      need a language's comment and quote marks too. A language is a table: its
      keywords, its comment marks, its quotes. `gogo-ui`'s `syntax.rs` (gogo,
      diff) moves there. Measured 2026-12-19 on `compile.rs` (0.75 MB, 12,558
      lines), release builds:

      | | the whole file | 60 lines | a line's words |
      |---|---|---|---|
      | `syntect` 5.3 with `two-face`, pure Rust | 2.2 s | 41 ms | fine: 167,000 in the file |
      | a trial scanner of our own, 60 lines of code | 3.5 ms | 0.2 ms | coarser: 34,000 in the file |

      `syntect` adds about 3 MB to the program and 2 ms to load its languages,
      and has none for PowerShell or HLSL in that build. Ours is coarser: a type
      is a word with a capital, a function one before a `(`; a language inside
      another (JavaScript in HTML) needs work of its own.
      So a whole file is colored while it is read, on the reading thread. The
      user's "current screen first" is for files so large that this takes longer
      than a frame, and for `syntect` it would be a must. An edit colors its
      line again, and those after it until a line starts as it did before.
    - The steps of 2026-12-19 above change: several carets move into step 1.
  - DECIDED 2026-12-19 (the user): the name `gogo-edit`, yes; saving by itself
    when the person leaves a file or sends Claude a message, yes; Markdown opens
    as it reads, with "Edit", yes. "no need to reuse scrive-core since it may have
    serious bugs. Let's use VS code's mit tests". Then: "let's discuss what
    you're planning to implement, ideally overnight and then compact and wait for
    my go".
  - THE PLAN (Claude, 2026-12-19). The user, the same day: "go".
    Each step ends with its tests, red checks, docs, the performance counts, a
    commit and a push. Steps in order; a later one waits for the next night
    rather than be done in part.

    **RT8.1 `crates/gogo-edit`: the text, the carets, the commands.**
    - `TextEdit` holds the text (one `String`, its line ends as they are in the
      file), the carets, the undo list and the language's table. No window, no
      font, no gogo. One dependency, `unicode-segmentation` (which letters
      belong together: an emoji, a flag, a letter with its accent), added with
      `cargo add`.
    - One way in for every change: a list of (place, what goes, what comes),
      checked for overlap, applied as one, its undo made from the same list. It
      hands back what changed, so `Document` reads those lines alone.
    - Undo goes back a word at a time while typing, as VS Code's
      `shouldPushStackElementBetween`; a caret that moved ends a run. It brings
      back the carets too. A save point says whether the text is as saved.
    - Commands, with VS Code's keys on Windows:

      | What | Keys |
      |---|---|
      | letters, words, lines, the text's ends; with Shift they select | arrows, Ctrl+arrows, Home (first letter, then the line's start), End, Ctrl+Home, Ctrl+End, Page Up, Page Down |
      | delete a letter, a word, a line | Backspace, Delete, Ctrl with each, Ctrl+Shift+K |
      | a new line that keeps the indent, and opens a pair of brackets; one under, one over | Enter, Ctrl+Enter, Ctrl+Shift+Enter |
      | indent and back, the selected lines too; the file's own tabs or spaces | Tab, Shift+Tab, Ctrl+], Ctrl+[ |
      | undo, redo | Ctrl+Z, Ctrl+Y, Ctrl+Shift+Z |
      | cut, copy, paste; with nothing selected the whole line; several carets each get their part | Ctrl+X, Ctrl+C, Ctrl+V |
      | move or copy lines | Alt+Up, Alt+Down, Shift+Alt+Up, Shift+Alt+Down |
      | a caret more: where clicked, above, below, at the next same word, at every one | Alt+click, Ctrl+Alt+Up, Ctrl+Alt+Down, Ctrl+D, Ctrl+Shift+L |
      | a box of carets | Shift+Alt and a drag |
      | back to one caret | Esc |
      | the whole line, the whole text | Ctrl+L, Ctrl+A |
      | comment lines in and out; go to the matching bracket | Ctrl+/, Ctrl+Shift+\\ |
      | brackets and quotes close by themselves, are typed over, go together, and go around a selection | the bracket or the quote |

    - What depends on the lay-out (Up, Down, Page Up, Page Down, Home and End of a
      folded line, a box) asks a small trait, which `Document` answers and a test
      answers with letters of one width.
    - Checks: VS Code's cases, written again in Rust with Microsoft's notice in
      the file: `cursor`, `cursorMoveCommand`, `wordOperations`, `multicursor`,
      `linesOperations`, `moveLinesCommand`, `copyLinesCommand`,
      `lineCommentCommand`, `shiftCommand`, `bracketMatching`, `cursorUndo`,
      `editableTextModel`: about 600. A list says which do not apply and why
      (another keyboard, a language's own rules, word wrap of VS Code's). Beside
      them random edits and random keys against a plain `String`, undone to the
      start and redone to the end.

    **RT8.2 `Document editable=true`.**
    - Typing, a press, a drag, a double and a triple click, the edit bar's Cut
      and Paste; several carets and selections drawn; the caret's line kept in
      view. `on:edit=` hears each change. Code reads and writes by
      `source_of`, `edit_text` (one step of undo), `undo`, `redo`, `is_changed`.
    - Nothing of it is made before the first key: a file opens as it does today.
    - A key reads and lays out the lines it touches; every other line keeps its
      lay-out, its height and its color. Today a new text is read whole.
    - Composed input (Japanese, an accent typed with two keys) shows at the
      caret while it is composed, with the list of choices beside it: today
      TurboDot hears the finished text alone.
    - The caret does not blink: a still window draws no frames.
    - Checks: the perf suite gets "a letter typed in 1 MB": allocations, lines
      laid out, instructions. The start's counts may not rise.
    - Docs: REFERENCE, COOKBOOK, the Document card, the error numbers.

    **RT8.3 Storvald edits files.**
    - Code files are ready to type in. Markdown shows "Edit" over it and
      Ctrl+Shift+V goes there and back, the same lines in view. An empty file
      opens, where it says "This file is empty." today.
    - Saving: Ctrl+S, and by itself when another tab, another page or another
      program is picked, the file is closed, a message goes to Claude, Claude
      starts, or the window closes. A dot stands in the place of the tab's cross
      while a change is not saved. A file that cannot be written says why, stays
      open, and the window asks before it closes.
    - Saved as it was: line ends, the mark before the first letter, UTF-16.
      Written beside the old file, then put in its place. A text that is not UTF-8
      opens to read alone and says so: saving it would spoil its letters.
    - The file changes on the disk (Claude's edit): with nothing unsaved the new
      text comes in as one step of undo, so Ctrl+Z brings back what Claude took.
      With unsaved changes the two are merged (`similar`, `cargo add`); the same
      lines changed in both: a bar shows both and asks "Keep mine", "Take
      theirs".
    - Find gets Replace (Ctrl+H), Ctrl+G goes to a line, the preview of a
      `.gogo` file follows the typing.
    - The person's own rules and skills: "Change it" opens the copy ready to
      type in.
    - Checks: a project of a test's own, with no window; pictures for the eye.

    **RT8.4 Colors of other languages.**
    - The scanner and its tables in `gogo-edit`: Rust, C#, C, C++, Java, Kotlin,
      JavaScript, TypeScript, Go, Swift, Python, GDScript, PowerShell, shell,
      TOML, YAML, JSON, XML and HTML, CSS, WGSL, HLSL, Godot's and Unity's
      shaders, Markdown's source. gogo and diff move there as they are. The
      colors are those a `.gogo` file has now.
    - A file is colored whole while it is read; one where that takes longer than
      a frame shows the lines in view first. An edit colors its line, and those
      after it until a line starts as it did.
    - Markdown's blocks of code get the same colors, in a chat too.
    - Checks: a table of words per language; the time of 1 MB in the perf suite.

    **RT8.5 Every `Input` on `gogo-edit`.**
    - Undo, redo, Ctrl+Left and Ctrl+Right, emoji taken whole, in a field of one
      line and of many. A key no longer copies the field's text to a list of
      letters. Enter, Up, Down and the phone's keyboard stay as they are.
    - Last, and alone in its commit: FanRust has many fields. Then the pin, checked
      both ways.

    Not in it, each for later: typing in Markdown as it reads; a language
    server; folding; lines that do not fold at the pane's edge (a Document folds
    them today); a phone's soft keyboard in a Document; text not yet saved kept
    over a crash.
    Names to review at the end: `gogo-edit`, `TextEdit`, `editable=`,
    `edit_text`, `is_changed`, "Edit", "Keep mine", "Take theirs".
    The user's part: `gogo-edit` is published before `gogo-ui` at the next
    `cargo publish`. Storvald must be closed for its release to be built.
  - RT8.1 built 2026-12-19 by Claude: `crates/gogo-edit` (`TextEdit`,
    `EditCommand`, `Move`, `Caret`, `Changes`, `Language`, `Indent`,
    `TextRows`, `MonospaceRows`, `Copied`). Every command of the table, undo a
    word at a time with the carets, composed letters, a save point, the file's
    own indentation and line ends.
    - VS Code's cases: 310 run, from 13 of its files, and pass; not the 600
      planned. The others are about settings, a language's own regular
      expressions, commands with no key on Windows and extensions;
      `tests/vscode/README.md` names them and the five places where gogo is
      different on purpose (an emoji goes whole; spaces after the caret do not
      start a new line; a bracket before a string gets no closing one; no
      quotes closed in a comment; a folded line's rows start at the edge).
    - Random keys: 400,000 runs of 30 presses once, 3,000 in each test run.
      They found seven faults no written case has: a file with both kinds of
      line ends whose lines moved, the same word found inside a letter, a blank
      line noted twice, places kept over an edit, a caret asked inside a
      letter, a composed letter after a blank line.
    - 13 rules broken one at a time, each red. Time in a release build: a
      letter typed into 1 MB 18 µs, into 8 MB 0.1 ms; Ctrl+Shift+L for 4,872
      places 1 ms, a letter typed at all of them 0.9 ms.
    - More than planned: Ctrl+U puts the carets back; Tab on a blank line goes
      to the depth of the lines before it at once. Lines that change their
      depth when they move into a block: RT8.8.
  - RT8.2 built 2026-12-19 by Claude: a `Document` with `editable=true` is a
    code editor (REFERENCE.md, "A text to type in"). Code beside it:
    `edit_text`, `undo`, `redo`, `is_changed`, `mark_saved`, `on:edit=`.
    - A key reads, colors and lays out its own line. In a release build with
      its real font: 1 MB, a letter 0.03 ms and its frame 0.17 ms, Enter's
      frame 0.3 ms; 8 MB, a letter 0.7 ms and its frame 1.6 ms. A string opened
      at the top of 1 MB colors the rest again in 0.8 ms; of 8 MB, taken back,
      0.12 s at worst: the slowest key there is.
    - The performance suite counts a letter and Enter in 1 MB of code
      (`letter_typed`, `line_typed`), and no count of the start moved.
    - Letters an input method composes show at the caret, its list of choices
      beside them, in a Document; in an `Input` too since RT8.10.
    - More than planned: `on:change=` when the keyboard leaves a text that
      changed, as an `Input` has it, so a program knows when to save; and
      `place_at_top` with `set_place_at_top`, for a Markdown file that is read
      and typed in by turns.
    - Two faults found on the way, the first there before: a short text that
      got lines above an unchanged end (an empty file that Claude fills) showed
      its end alone; a blank line's mark was drawn twice as a selection grew.
    - Differences from VS Code: the caret does not blink; long lines fold;
      Ctrl+Up and Ctrl+Down do nothing (they scroll there); an accent typed
      before its letter shows only with the letter on Windows. The bracket that
      matches the one at the caret has a frame since RT8.7.
    - `gogo-ui` now always builds `gogo-edit` and `unicode-segmentation`, with
      no feature on too. `Input::key` and TurboDot's `PageStack::key` take what
      measures text.
    - 28 rules broken one at a time, each red.
  - RT8.3 built 2026-12-19 by Claude: Storvald edits files
    (`src/file_page/editing.rs`, `src/text_file.rs`, `src/merge.rs`).
    - A file of code is typed in where it shows. Over a Markdown file, "Edit"
      shows it as it is written and "Done" as it reads, the same part in view;
      Ctrl+Shift+V does the same. An empty file is there to type in.
    - Saved at Ctrl+S and each time the person leaves the text: for another
      file, the tree, a chat, another page, another program, the close. A dot on
      the tab until then. A file only looked at stays once it is typed in.
    - Written beside the file, then put in its place (`ReplaceFileW` on
      Windows), with its line ends, its mark, its UTF-16, its attributes and
      what it may do. A read-only file is left as it is. A text that is not
      UTF-8 is only read, and says so.
    - What another program writes comes in as one step of undo, the caret at its
      letter. With changes not saved, the two are merged by lines (`similar`);
      lines that both changed, or lines right beside each other, show in a bar:
      "Keep mine", "Take theirs". A file deleted meanwhile is not made again by
      itself: "Save it again", "Drop my changes".
    - A pane, a project's tab and the window stay open over what cannot be
      saved, and say what it is.
    - Ctrl+H replaces (one, all), Ctrl+G goes to a line, Ctrl+F follows the
      typing. A `.gogo` file's page follows the typing, before any save.
      "Change it" opens the copy ready to type in.
    - 42 rules broken one at a time, each red; 3,000 merges of chance in each
      test run. Pictures: `target/pictures/typing_*.png`.
    - Found by the pictures: the places Ctrl+F lights were as many letters off
      as were typed, as the Document moved them twice.
    - A new file, a file renamed or deleted from the tree: since RT8.11.
      What was typed and not saved outlives a Storvald that is ended by force
      since RT8.12.
  - RT8.4 SHIPPED 2026-12-19 by Claude: 24 languages, each a
    table (`crates/gogo-edit/src/languages.rs`), read by one scanner
    (`colors.rs`); a file's language by its name, a Markdown block's by its tag.
    - gogo's and a change's scanners stay in `gogo-ui`: the first reads the
      parser's keywords. A `gogo` block in a Markdown file that is typed in has
      its colors since RT8.9.
    - A megabyte of Rust is read in 12 ms with its colors, 2 ms without, on
      another thread. The lines in view first was planned for files that take
      longer than a frame, and is left out: it would win 10 ms on a megabyte,
      85 ms on 8 MB, the most Storvald opens.
  - RT8.5 SHIPPED 2026-12-19 by Claude: every `Input` edits with a `TextEdit`.
    - New in a field: Ctrl+Z and Ctrl+Y a word at a time, Ctrl with an arrow,
      Backspace or Delete by words, an emoji or a letter with its accent as one
      letter for the arrows, a press and a handle. A double click selects what it
      does in a Document.
    - As before: Enter, Up, Down, `max_length=`, a paste, the phone's keyboard,
      what `edit`, `change` and `key` say. Nothing of a code editor: no bracket
      that closes itself, no indentation, no second caret.
    - A text that code writes or a phone's keyboard sends starts anew: nothing
      to undo in it.
    - A letter typed allocates 11 times more than before (a step of undo) and
      takes as long: 6 µs in a short field, 0.3 ms with 100 KB in it. A press
      finds its letter by halves and not letter by letter.
    - Letters being composed (an accent typed before its letter, Japanese) show
      in it since RT8.10.
  - ASKED 2026-12-19 (the user): "also for gogo preview - I'l like it to happen
    instantly, without having to save"; "check all code for editing for
    inefficiencies e.g. O(N^2) or exponential complexity, duplicate code, etc.."
    - The preview. Found: the page of the file that is typed in did follow each
      letter, 1 to 14 ms later on FanRust's pages, also in a window that draws
      only the frames the program asks for. A page that `uses` the file typed in
      waited for its save: `look.gogo` or a file of widgets typed in beside the
      page. Fixed: what is typed in any open `.gogo` file goes to every page
      made from it (`crates/storvald/src/typed_gogo.rs`).
    - With it: the page changes in the frame that shows the letter (a frame
      waits for it, 4 ms at most; FanRust's largest pages take 11 ms and come a
      frame later). A word half typed keeps the last good page, and its mistake
      shows half a second after the last letter: shown at each letter, it
      pushed the page down and back.
    - Found and fixed in the editing: `(` typed at 10,000 places took 10 to
      15 s (each caret read 100 KB, and every closing mark was compared with
      every caret); 1,100 places selected in one line of 36 KB took 11 s to draw
      (the line was laid out once for each); lines moved, copied and deleted at
      many carets compared each caret with each line. `brackets.rs` reads a line
      once (`LineScan`), and `brackets_at_caret`, which nothing used, is gone.
    - One line of 1 MB (a minified file) with 28,000 carets: to select them all
      did not end in 70 s, now 0.3 s; Enter took 45 s, now 12 ms; Ctrl+Right
      2.2 s, now 3 ms. All places of a text are asked of the text engine at once
      (`TextMeasure::rich_range_rects` takes many ranges), and found in one walk
      along each line.
    - Found by the way and fixed: a Hebrew word selected at the end of a folded
      line had no highlight (`parley`'s `Selection::geometry` finds none).
    - A line of 1 MB took 0.5 to 0.7 s a letter, with one caret too, as a line
      was laid out whole, three times a frame: cut into pieces since RT8.6.
    - Left as it is: lines that both changed are compared again when the bar
      shows them and when they are answered (0.2 s each at most), as the text
      may have been typed in between.
  - ASKED 2026-12-19 (the user): "Do the features, also keep unsaved files
    buffer like VS code. Build [long] line fix. Cleanup docs re: editing. […]
    Time app startup time with multiple tabs open with various features
    together like markdown gogo big one line file etc etc on screen all at
    once". The plan (Claude, the same day):

    **RT8.6 A very long line is cut into pieces.** The view lays out the pieces
    near it and no more; the text, the carets and a copy know nothing of it.
    Check: a letter typed in a line of 1 MB lays out one piece.
    - SHIPPED 2026-12-19 (Claude): a line of more than 6,000 bytes is cut into
      blocks of 4,000 where a word ends (`crates/gogo-ui/src/document/pieces.rs`).
      A letter in a line of 1 MB 13 to 24 ms (was 500 to 700), most of it the
      colors of the whole line; Down, End and a click 1 to 2 ms.

    **RT8.7 The bracket that matches.** With the caret at a bracket, it and its
    partner get a frame, in an editable Document.
    - SHIPPED 2026-12-19 (Claude): `TextEdit::brackets_at`, at 64 carets in view
      at most, up to 100,000 letters away. A bracket in a string or a comment
      belongs to one in the same.

    **RT8.8 Lines that move take the depth of their new place** (Alt+Up,
    Alt+Down), as VS Code's: into a block one deeper, out of it one less. Not
    in a language whose depth is its meaning.
    - SHIPPED 2026-12-19 (Claude), by brackets: the depth changes by as much as
      the brackets around the two places differ, in every language but plain
      text and Markdown. A Python line that moves into an `if` keeps its own,
      and goes one deeper inside of a `(`.

    **RT8.9 gogo blocks colored in typed Markdown.**
    - SHIPPED 2026-12-19 (Claude): gogo and changes (`diff`), through
      `Language::words_beside`.

    **RT8.10 Letters being composed show in an `Input`** too (an accent typed
    before its letter, Japanese), with the list of choices beside them.
    - SHIPPED 2026-12-19 (Claude): with a line under them, as in a Document. Not
      tried with a real Japanese keyboard.

    **RT8.11 Files are made, renamed and deleted in the side pane.**
    - "…" on a row of Files, shown under the mouse and on the picked row, opens
      a menu: "New file", "New folder", "Rename", "Delete". On the row "Files"
      itself: the first two. Keys: F2 renames, Delete deletes.
    - A name may have folders in it (`docs/new/plan.md`): they are made. A name
      that is taken, or that the PC does not allow, is said under the field.
    - Deleted means in the PC's recycle bin, after one question. An open file
      that is renamed stays open in its place; a deleted one closes.
    - The mouse's right button is not heard by a row: gogo has no event for it.
      PROPOSED to the user, not built: `on:menu=`, raised by the right button, a
      long press and the keyboard's menu key.
    - DECIDED 2026-12-19 (the user): "Don't build ... menu. Have right click
      instead. Lets design". The "…" is CUT. What the disk is asked (make,
      rename, the recycle bin) is written and waits for the design.
    - DESIGN, with the user: a right click on a row opens a menu at the mouse
      ("New file", "New folder", "Rename", "Delete", "Copy path"), with an
      outline on its row; Esc, a press beside it and another program close it;
      Up, Down and Enter; the menu key, Shift+F10 and a long press open it. F2
      and Delete work on the row without it. The name is typed in the row
      itself, as in VS Code.
      In gogo, two ways: A, an event `on:menu=` and a `Popup` the page's code
      places and closes; B (Claude's recommendation), a control `Menu` with
      `MenuItem`s (`keys=F2`), written inside what it belongs to, which gogo
      opens, places and closes, with `on:open=` for the row's key.
      Open: A or B; the name in the row or in a box; whether a delete asks
      first; tabs and the text in the same round or later.
    - DECIDED 2026-12-19 (the user): the name is typed in the row; "ask for all.
      If no recycle bin, mention permanent delete"; tabs and the text "not yet".
    - The user, on A or B: "what if we have different context menus based on
      item?" Claude's answer, waiting for their word: B, the `Menu` written
      inside the row's template (`template TreeItem for_type=file { … Menu {
      MenuItem … } }`), so each kind of row has its own. The innermost one under
      the mouse opens; a handler gets the row's key; `visibility=$can_rename`
      for small differences; one `widget` for a menu of two templates; a
      `repeat` in it for items known at run time, filled in `on:open=`. gogo
      makes it once, not once a row.
    - DECIDED 2026-12-19 (the user): "Go b".
    - SHIPPED 2026-12-19 (Claude): `Menu` and `MenuItem` in gogo
      (`docs/REFERENCE.md#menu`), and in Storvald a menu on each file and
      folder (`crates/storvald/ui/file_menu.gogo`) and on the row "Files". A
      file in Todos or in "Skills & rules" has "Copy path" alone. A new file
      goes into the folder that was clicked, or beside the file, and opens to
      type in.
    - What keeps a name from being one stands under the field while it is
      typed. A press beside the field takes the name, as in VS Code.
    - A renamed file that is open stays where it was, at the same line and
      caret; its steps of undo are gone. What was typed in it is saved first.
    - The question says "Permanently delete …" on a drive with no bin: a
      stick, a memory card, a drive of another PC. Windows asks itself where
      a file is too large for the bin, or the bin is turned off.
      - FIXED 2026-12-19 (the user: "my D drive has "delete files immediately"
        (I think...) but Storvald says "you can get it back from Recycle
        Bin""): a drive whose bin is turned off says "Permanently delete …"
        too. The question looked only at what kind of drive it is; the setting
        of each drive, and of the whole PC, is read now.
    - Found by the pictures, and fixed in gogo: a `Popup` in a box that is gone
      stayed on the page, in its corner; `theme { Button corner_radius=6 }`
      drew square corners.
    - Not built: a menu on a tab and in the text ("not yet"); a deleted file
      brought back by Ctrl+Z in the side pane; cut, copy and paste of files, or
      a file dragged into another folder.

    **RT8.12 What is typed and not saved outlives Storvald**, as VS Code's "hot
    exit". A second after a letter it lies in Storvald's own folder; it is
    deleted once the file is saved. At the next start the file shows it, not
    saved yet, merged with what another program wrote meanwhile. So the window
    closes with no question about a file that could not be saved.
    - SHIPPED 2026-12-19 (Claude): `crates/storvald/src/kept_typing.rs`, a file
      each in `unsaved/` beside Storvald's settings. A project opens with every
      file that has such typing, with a dot, also when it was not among the
      open ones; Ctrl+Z takes the typing out at once. A file nobody looks at is
      saved when the next file is opened, unless another program wrote it.
      Where nothing can be kept (a full disk) the window asks, as before.
    - Not in it: a text that has no file yet ("Untitled").
    - Found by its test, there before: a text read on a thread that code changed
      before its first frame (`set_read_text`, then `edit_text`) showed without
      the change, and the next edit stopped the program.

    **RT8.13 The start with many files on screen at once**, timed.
    - SHIPPED 2026-12-19 (Claude): from the start of the program to the window
      on screen, release, 1600 x 1000, the middle of 10 runs
      (`scripts/start-times.ps1 -AsLeft <folders>`: Storvald as it was left
      there, with the tabs and layout of that folder):
      - one small file: 58 ms.
      - five files side by side (Markdown of 154 KB, a `.gogo` file beside its
        preview, 1 MB of JSON in one line, 605 KB of Rust, a picture of
        4.2 MB): 107 ms, was 145.
      - the same with 20 more tabs behind them: 117 ms, was 151.
    - What it took: the files were read one after another, each waited for. Now
      they are read at the same time, and the first frame waits for all of them
      together, 10 ms at most. The picture shows about 40 ms after the window.
    - What is left is the side pane's rows (17 ms) and the five texts' own
      lines.
      - Timed part by part the same day: `docs/todo-perf.md`, PF19.
      - NOW 2026-12-19, after PF19: one tiny file 60 ms, the five files 88,
        with three folders open and 20 tabs behind them 97. Every case is in
        the first table of `docs/todo-perf.md`; the five files under 60 ms
        are LATER there (PF20).

    **RT8.14 Many thousand carets at once** (ASKED 2026-12-19, the user: "Fix
    the 28000 carpets perf too"): Ctrl+Shift+L in one line of 1 MB puts
    28,000 carets into it, and one press of Down then takes 954 ms.
    - SHIPPED 2026-12-19 (Claude): 25 to 30 ms, End the same (was 198). Each
      caret took the piece it left and the piece it came to out of the one that
      was kept (two are now: 205 ms); the rest was shaping every letter of the
      line. In a font whose letters are all as wide their places are counted
      (`crates/gogo-text/src/fixed_pitch.rs`): the same for 400,000 texts of
      chance, 3.3 million rows, as `parley` gives. 10,000 carets in 0.7 MB of
      code: 4.5 ms (was 132); 100,000 in 7 MB: 70 ms (was 1.3 s). One caret in
      that line: 0.17 ms (was 0.9).
    - Left as it is: a letter typed at 100,000 carets in 7 MB reads the whole
      file again, 0.1 s.

    **RT8.15 A file scrolls on past its end** (ASKED 2026-12-19, the user:
    "I'd like to be able to scroll docs one screen past ending like VS code
    does").
    - SHIPPED 2026-12-19 (Claude): `scroll_past_end=true` on a `Document`, off
      where it is not written (a chat stops at its newest words). Storvald has
      it on a file's text and on a Markdown file as it reads, as VS Code does:
      the last line, of Markdown the last block, comes up to the top of the
      pane. A file that another program adds to fills the empty room first and
      moves the text after that; one that got shorter than where it was
      scrolled to shows its end (it showed nothing before, in every Document).
      Page Down and Ctrl+End stop at the last words, four empty rows under
      them. Checks: `a_document_scrolls_past_its_end_when_its_file_says_so`,
      `a_text_changes_while_its_reader_is_past_its_end`,
      `the_caret_at_the_texts_end_has_room_under_it`,
      `a_file_scrolls_on_past_its_end`.

    **RT8.16 The arrows move the text before the caret is at the edge** (ASKED
    2026-12-19, the user: "up/down arrows in document scroll not at top of
    screen but 4 lines away").
    - SHIPPED 2026-12-19 (Claude): a key that moves the caret to another row
      keeps four rows in view beyond it, on the side it goes to; fewer in a
      view of less than nine rows. Claude's choices, for review: it holds for
      every key that changes the row (Enter, a paste, undo, Ctrl+Home), in
      every `Document` that is typed in; a letter typed, or Left and Right in
      one row, moves nothing, and neither does a click or a step away from the
      edge. Checks: `an_arrow_keeps_four_rows_before_the_views_edge`,
      `the_view_follows_the_caret`.

    **RT8.17 The text stays where it is as its pane gets another width**
    (ASKED 2026-12-20, the user: "as I resize editor it scrolls up").
    - SHIPPED 2026-12-20 (Claude): the line at the top of the view stays at
      the top, as far into its rows, at each width and each size of letters;
      a text at its end stays at its end. Found: every line has another
      height in another width, and the view kept its distance from the text's
      start, so a narrower pane showed earlier lines. In every `Document`, a
      chat and a Markdown file too. Check:
      `the_line_at_the_top_stays_there_in_another_width`; 3 red checks.

- P2 · <span style='color:red'>TODO</span> · **RT9: Markdown and other text made at run time.**
  USER SEES: Storvald's own window shows a Markdown file and an AI's
  reply with their stars and pound signs.
  PROPOSED by Claude 2026-12-08, not agreed: Markdown is not a part of
  the language. A reader outside gogo turns a Markdown text into blocks
  (RT7) with runs (RT2); TurboDot gets a widget that shows them, with
  its looks in a `style` an app can change. A reply that grows adds to
  the last block. No widget and no handler can come out of such a text
  (goal 7); a link reports its address to one handler.
  The readers looked at: `pulldown-cmark` (hands out the pieces one by
  one with their places in the source, no tree in memory) and, for a
  reply that arrives in pieces, `mdstream` (built on it; says which
  blocks are final and which may still change). Not tried.
  Check: a picture test of a Markdown file with a heading, a list, a
  code block and a link; a reply fed word by word counts one paragraph
  laid out a word.
  DESIGN, confidence medium.
  - DECIDED 2026-12-12 (the user): "Build as proposed": `pulldown-cmark`
    (its latest version) turns Markdown into blocks with runs; a
    TurboDot widget shows them, its looks in a `style`; only blocks in
    view are laid out; a reply that grows adds to its last block;
    Storvald's window uses it. The other choices were a small reader of
    Storvald's own and a plan with no build.
  - DECIDED by Claude 2026-12-12 (overnight), for the user's review,
    found before building step 5:
    - **The list of blocks is gogo's** (`gogo_ui::Blocks`: each block a
      kind and a rich text, asked by number, the last one grown in
      place); **the Markdown reader is TurboDot's**, behind a feature
      `markdown`, so a program with no Markdown builds no
      `pulldown-cmark`.
    - **Kinds of block**: paragraph, heading 1 to 6, quote, list item (its
      depth, its number or a bullet), code block, rule. A table, a
      picture and raw HTML show their source text as a paragraph in this
      build: a table and a big picture are RT7's rows between
      paragraphs, later.
    - **Looks come from the program**, as one value (`MarkdownLooks`: a
      look for each heading, code, a quote, a link), with a default; a
      program fills it from its styles with `style_look` (RT5). A widget
      in TurboDot cannot name a page's own `TextStyle`.
    - **Only blocks in view are laid out**: gogo's `List` and `repeat`
      measure every row, so the view keeps a few rows and gives them the
      blocks in view as the reader scrolls, with a guessed height for
      the blocks above and below. Built after the reader.
  - The user, 2026-12-12 morning, on the decisions above: "I like the
    markdown reader in gogo, and have it just work. I consider it
    fundamental part of gogo ui. OK to have feature but enabled by
    default so it just works". DECIDED (the user): the reader is
    gogo's (`gogo-ui`), behind a feature `markdown` that is on by
    default; a program that wants no `pulldown-cmark` turns it off
    (`default-features = false`).
  - The looks of Markdown, the user: "ok-ish. need more discussion. can
    we have some defaults in gogo itself? or turbodot is better?".
    PROPOSED by Claude the same day, with the reader in gogo:
    - The defaults are gogo's and follow the text they are in: a
      heading is bold and bigger than the text by a browser's ratios
      (2, 1.5, 1.17, 1, 0.83 and 0.67 for headings 1 to 6); code takes
      a code font the theme names (a new theme word), else the text's
      font on a tinted background; a link is underlined in the text's
      color; a quote is the text's color, dimmer. With no line
      written, Markdown looks right in any theme.
    - A `.gogo` file changes them as it changes a sentence's words: by
      `Run` children named after the parts (`h1` to `h6`, `code`,
      `link`, `quote`), styles working on them as on any `Run`; a name
      that is no part does not build.
    - Code that reads Markdown itself fills a `MarkdownFormats`, its
      default the same as gogo's.
    - TurboDot adds nothing of its own: a TurboDot program writes its
      looks in its `.gogo` file as any program does.
    PENDING - the user's call, and with it the `.gogo` spelling of a
    Markdown text.
  - Only the blocks in view laid out, the user: "ok. how do other
    frameworks do it?". Claude's answer the same day: the same way, a
    guessed size for what is not laid out yet, corrected when it is:
    iOS's `UITableView` (`estimatedRowHeight`), Android's
    `RecyclerView`, Flutter's `ListView.builder`, CodeMirror 6 (a map of
    line heights, guessed off screen), CSS's `content-visibility: auto`
    (`contain-intrinsic-size`). Their known flaw: the scroll bar grows
    and shrinks, and a guess corrected above the view moves what is in
    it; browsers keep what is in view still (scroll anchoring,
    `overflow-anchor`). So the view, when built: a guess from the
    block's letters and the view's width, not one fixed height; a
    corrected guess never moves what is in view; blocks laid out while
    the program waits, so the scroll bar settles.
  - The user, 2026-12-12 midday, on the three points above: "ok".
    DECIDED (the user): the formats' defaults are gogo's, a `.gogo`
    file changes them by `Run` children named after the parts, code
    fills a `MarkdownFormats`; the view as answered.
  - DECIDED by Claude 2026-12-12 (the user away), for the user's
    review, found while building the reader:
    - **`Blocks` is one string, one list of runs and one table of
      formats for every block**, each block its start in them; a block
      reads as a `RichStr`. A file of megabytes is thousands of blocks:
      a `RichText` a block would allocate thousands of times.
    - **gogo's formats come from the text's size and color**
      (`MarkdownFormats::new(font_size, color)`): a format's size is
      written in epx, so a heading twice the size needs the text's size.
      A format of a part goes on top of the block's (`overlay`): a bold
      word in a heading is the heading's size and bold. A part's format
      that names a style takes the style whole.
    - **A Label shows a short text whole**: `Blocks::write_rich` writes
      one rich text, an empty line between blocks, a line break between
      items of a list, "• " or "1. " before an item (four spaces a level
      deeper), "▍ " before a quote's words, "———" for a rule. Before the
      view, this is how a reply shows.
    - **What shows as its source**: a table, raw HTML, math. A picture
      shows its words (its file is not read). Strikethrough shows plain
      (a format has no strikethrough yet). A task's box is "☐ " or
      "☑ ". A footnote's mark is "[name]".
    - **gogo-ui's first dependency**: `pulldown-cmark` 0.13.6, its own
      default features off (no HTML writer), behind gogo-ui's `markdown`
      feature, on by default. README.md and the crate's description said
      "no dependencies"; they say now that its one is Markdown's, and how
      to turn it off. A difference flagged for the user.
    - Not in this build: the view that lays out only the blocks in view,
      a press on a Markdown link (a run code makes has no press yet,
      RT10's `on:run_activate=`), the `.gogo` spelling with `Run`
      children per part, a code font of the theme.
  - Built 2026-12-12 by Claude (`78e296d`), as decided above:
    `gogo_ui::Blocks` and `BlockKind`; `gogo_ui::markdown::read_markdown`
    and `MarkdownFormats` (feature `markdown`, on by default);
    `Blocks::write_rich` for a Label. Docs: REFERENCE.md "Markdown
    (`gogo_ui::markdown`)", its example cut from
    `docs/examples/host_tour.rs` (`markdown_tour`); README.md and the
    crate's description name the one dependency. Tests:
    `crates/gogo-ui/tests/markdown.rs` (6), the `Blocks` example. 6 rules
    broken one at a time, each red.
    Storvald's full run 2,116 passed, its packages run 1,796 and FanRust's
    2,787, all passed; clippy has nothing on the changed lines (one new
    warning elsewhere: `cargo-turbodot`'s `enum Parsed` grew past
    clippy's 224 bytes, a line this step did not touch).
    - PENDING - the view that lays out only the blocks in view (RT7); a
      press on a Markdown link; the `.gogo` spelling; Storvald's window
      showing its files and replies with it; GitHub's run.
      - A press on a Markdown link: built 2026-12-12 by Claude with RT10's
        links code writes (`7bb5932`). Each link gets an id from 0 and
        keeps its address; on a Label TurboDot opens it with no code.
  - DECIDED by Claude 2026-12-12 (the user away), for the user's review,
    found before building the `.gogo` spelling of a Markdown text:
    - **A Label says it shows Markdown with `markdown=true`**, and code
      writes the Markdown: `host.ui.set_markdown(NAMES.reply, &reply)`.
      `set_text` stays plain: a call that reads marks says so where it
      is called.
    - **No Markdown string in a `.gogo` file**: a text an author writes is
      `rich"…"`, which has bold, italic, links, values and pictures and is
      translated whole. Markdown is for text made at run time (RT9's
      title), so there is one way to write an author's text.
    - **`Run` children named after the parts** (`h1` to `h6`, `code`,
      `link`, `quote`) give the parts their formats, over gogo's
      defaults, as decided above. Each word a `Run` writes replaces the
      default's: `Run h1 bold=false` makes a heading plain. A `Run` with
      another name, or with `url=` or `on:activate=`, does not build on a
      Markdown Label (G2037), nor does `text=rich"…"` beside
      `markdown=true`: a press on a Markdown link is the Label's
      `on:run_activate=`.
    - **A theme change reads the parts' formats again**: the Label keeps
      the Markdown code wrote, and reads it again in the new theme, as a
      style's format in code's text is read again.
    - gogo's defaults follow the Label's own size and color at the write.
    - Not in this build: a theme word for a code font (`Run code font=…`
      in a style file does it meanwhile); a picture in Markdown.
  - Built 2026-12-12 by Claude (`7278c91`), as decided above.
    - `markdown=true` is a Label's word (new last in the table of
      words). `Runtime::set_markdown(&page, node, source)` and TurboDot's
      `host.ui.set_markdown(NAMES.notes, &text)` keep the Markdown; the
      frame reads it between the resolve and the layout, with the parts'
      `Run`s as that frame resolved them, and lays it out in the same
      frame. A new theme variant, language or page value reads every
      Markdown Label again. `set_text`, `set_rich`, `append_rich` or
      `set_key` after it drops the Markdown.
    - G2037 (new): a child that is no part's `Run`, a part's `Run` with
      `url=`, `on:activate=` or a `when`, `text=rich"…"` beside
      `markdown=true`. A part's `Run` is not G2028.
    - Found while building: no first write of an empty text is needed to
      lay the Label out in the frame that reads the Markdown; the check
      that would have caught a frame late stayed green without it, so it
      was left out, and `set_markdown` takes the page to read only.
    - Docs: REFERENCE.md "Markdown" (a Label that shows Markdown);
      gogo-errors.md G2037; gogo-design.md's kind words. The host tour
      shows Markdown on a Label (`docs/examples/host_tour.rs`).
    - Tests: `markdown_labels.rs` (4). 6 rules broken one at a time, each
      red. Storvald's full run 2,139 passed, its packages run
      1,818 and FanRust's 2,809, all passed, with the clippy cleanup of the
      files the links touched (`4d9ca62`: a struct for a child page's
      wiring, named types, items above the test modules; the workspace's
      warnings 304 to 263, gogo-ui's library 15 to 8). Kept: three
      functions of the input with 8 or 9 arguments, which a struct of a
      frame's parts would fix in every function of the input at once.
    - PENDING - GitHub's run.
    - GitHub's run of `fa57a44` (2026-12-12): Windows' and the packages'
      test jobs passed (Linux and macOS red as before, SV119). The perf
      job red: a still frame +1.10 % and a slid frame +0.79 %
      (TurboDot's `frame_pages` +18, after the tidy's loop), leaving a
      page and coming back +0.57 %, opening the controls page +0.21 %
      (a `Runtime` four fields bigger). Kept for the round's end
      ([todo-perf.md](todo-perf.md) PF17).
    - GitHub's run of `57d5d27` (2026-12-12): the perf job red. A slid
      frame +0.31 % (2,286 to 2,293 instructions) and leaving a page and
      coming back +0.20 % (98,838 to 99,036), both in glibc's `memcmp`
      alone (+7, +210): the class of `fd95f68`'s rise (RT10, PENDING -
      the user's call). Below the line, one change in gogo's own code:
      the compare of a `Placement` went out of line, as the new modules
      moved what the compiler inlines (a slice compare of
      `[Option<Epx>; 4]` +8,844 instructions in a scroll step,
      `LookCopy::diff` −2,814: +0.18 %). Fixed in `a773045`:
      `Placement`'s compare written out, each margin on its own. Windows'
      and the packages' test jobs passed (Linux and macOS red as before,
      SV119).

  - The user, 2026-12-12 evening, on the review list: "A Label shows
    Markdown only from code. You can't write Markdown text into a .gogo
    file. hmm. why not? I thought we had examples with gogo rendering
    rich"..." test". On G2037's `text=rich"…"` beside `markdown=true`:
    "why not accept extended markdown of sorts with the {name} and other
    styles? pros/cons? ergonomics and performance important". On
    `set_markdown` read at the next frame: "maybe we name it
    set_markdown_next_frame then with this explanation in doc comment".
    - PROPOSED by Claude 2026-12-12, not agreed: **one mark language.**
      - The same marks mean the same in a file's `rich"…"` and in code's
        `set_markdown`: bold, italic, links, escapes, and Markdown's
        blocks (headings, lists, quotes, code). A file's `rich"""…"""`
        may hold blocks.
      - Names belong to the file: `{name}`, `{$value}` and
        `[words](name)` are read only in a file, where the build checks
        them. In text that arrives at run time they show as written, and
        a link's target is always an address. A reply or a file the user
        opens does not know the page, and must not run its handlers or
        show its values.
      - `[words](https://…)` in a file links to the address with no
        `Run`; a bare name still names a `Run`.
      - `markdown=true` goes: any Label takes `set_markdown`, and `Run`s
        named `h1` to `h6`, `code`, `link` and `quote` format those parts
        on any Label. G2037 keeps only a part `Run` with `url=`,
        `on:activate=` or a `when`. A file's `rich"…"` and a later
        `set_markdown` on one Label: the later write shows, as with
        `text=` and `set_text`.
      - Speed: a one-paragraph sentence (nearly every Label) stays on
        gogo's own reader, which allocates nothing. A text with a block
        mark is read by pulldown-cmark at the build and at a language
        change. A test table reads each input with both readers and
        compares, so the two cannot drift apart. Without the `markdown`
        feature, a file text with blocks does not build.
      - Against: a text with blocks is one translation key, so a
        translator gets the whole text; a long help text belongs in a
        `.md` file per language, which code reads.
      - DECIDED 2026-12-12 (the user): "yes to all three, build them. 4 - ok to keep as it was". Building.
    - PROPOSED by Claude 2026-12-12, not agreed: **keep the name
      `set_markdown`**, with a doc comment that says when it is read and
      what `text_of` and `rich_of` return until then. Against
      `set_markdown_next_frame`: the text is not a frame late. It is read
      before the next frame's layout and shows in that frame, as a
      `set_text` does; only a read back before that frame sees the old
      text. A sentence's value, `set_theme_text` and a `Run`'s
      `set_prop` work the same way (the frame builds them), so a suffix
      on one call would say the others are immediate. It waits for the
      frame so a reply that grows word by word is read once a frame, not
      at every word.
      - DECIDED 2026-12-12 (the user): "yes to all three, build them. 4 - ok to keep as it was": `set_markdown`
        stays, with the doc comment.
  - Built 2026-12-12 by Claude (`c61253e`), as decided above: one mark language.
    - The lexer keeps a rich string's lines (`keep_lines`): the indent its
      lines share taken off, a deeper indent kept. A plain string folds
      its lines as before.
    - The build picks a reader for each `rich"…"`
      (`sentence::is_markdown_text`): a text with a block (a heading, an
      item of a list, a quote, a fence of code, a rule, an empty line) or
      a mark gogo's sentence reader does not read (`` `code` ``,
      `_italic_`, `~~struck~~`, a tag, an entity, a picture, a line that
      ends in `\`) is read by Markdown's reader with the file's names
      (`markdown::read_markdown_in_file`, the `FileNames` the build and
      the frame each fill in); every other text is a sentence, its line
      ends spaces, read by gogo's reader, which allocates nothing.
      `Sentence::is_markdown` keeps the choice; a translation is read the
      same way as its English text.
    - A file's Markdown text is checked as a sentence is: a `Run`, a child
      or a value it names must be there (G2027, G2029, G2030), and a mark
      letter Markdown left as a letter does not read (G2026).
    - The sentence reader reads `[words](https://…)` as a link to an
      address (any target that is no bare name), each link an id from 0
      in the order the sentence writes them; it escapes any ASCII
      punctuation, as Markdown does; a star beside a space marks nothing
      and does not read (G2026), as Markdown leaves it a letter.
    - `markdown=` is gone: any Label takes `set_markdown`, and a `Run`
      named `h1` to `h6`, `code`, `link` or `quote` formats those parts on
      any Label, in a file's text and in code's Markdown. G2037 keeps only
      such a `Run` with `url=`, `on:activate=` or a `when`. A part's
      `Run` is listed with the sentence's `Run`s, so code that changes it
      builds the text again.
    - G2038: a text with Markdown's blocks in a program built without the
      `markdown` feature.
    - `Blocks::push_box_with`: a box in a block, which `write_rich` hands
      on, for `{name}` in a heading or an item of a list.
    - `set_markdown`'s doc comment says when it is read, and what
      `text_of` and `rich_of` return until then (the user's point 4).
  - DECIDED by Claude 2026-12-12 while building, for the user's review:
    - **An empty line in a `rich"""…"""` starts a paragraph**, shown
      after an empty line (`\n\n`), as Markdown's paragraphs are; it was
      one line break (`\n`). A plain `"""…"""` string is as it was.
      Visible difference: a rich text with an empty line shows one more
      empty line. No `.gogo` file of Storvald or FanRust had one.
    - **`` `code` ``, `_italic_`, `~~struck~~`, a tag and an entity in a
      file's text are Markdown's marks**, where they were letters.
      `snake_case` stays letters, as in Markdown.
    - **A star beside a space does not build** in a sentence (`* a *`
      made " a " italic): Markdown shows it as letters, and a file's text
      refuses a mark that marks nothing.
    - **A picture in a file's Markdown text does not build** (G2026): a
      picture in a line is `{name}`. In code's Markdown a picture shows
      its words, as before.
    - **A sentence may name a part's `Run`** (`[words](code)`): its words
      take that `Run`'s format.
    - **A link to an address takes the link part's format**: underlined,
      each word `Run link` writes in place of that, in a sentence as in
      Markdown.
    - **`Runtime::link_url` reads what the Label shows** (`rich_of`): a
      link Markdown wrote this frame has its address before the next
      frame's resolve. Found by this build's test: it asked the resolved
      `text=`, which a Markdown write changes a frame later.
    - **`docs_examples` builds with the `markdown` feature only**: its host
      program shows Markdown, and `cargo check --no-default-features
      --all-targets` did not build since 2026-12-12 (`78e296d`, the Markdown reader). The
      `Runtime`'s Markdown fields exist only with the feature (they were
      warnings without it).
    - Names: `is_markdown_text`, `read_markdown_in_file`, `FileNames`,
      `markdown_names`, `Sentence::is_markdown`, `SentenceMarks::url`,
      `Blocks::push_box_with`, `keep_lines`, `check_part_runs`,
      `part_link_format`, `SentenceNames`, G2038.
    - Breaks: `markdown=` is no word (G2001); `SentenceMarks` has `url`;
      `Sentence` has `is_markdown`; a `Run` named after a part with a press
      or a state does not build on any Label; `Runtime::link_url` answers
      for any rich text a Label shows.
    - Tests: `markdown_labels.rs` (10: a file's text with blocks and the
      file's names, a sentence's link to an address, a sentence over
      several lines, a file's Markdown text checked, code's Markdown with
      no names, a part's `Run` changed by code, a part's `Run` on any
      Label); sentence.rs's `a_sentence_reads_the_same_with_markdowns_reader`
      (the two readers on one table of sentences: letters, formats, boxes,
      links), `a_block_or_a_markdown_mark_needs_markdowns_reader`,
      `an_address_links_and_any_punctuation_escapes`,
      `a_link_to_an_address_gets_an_id_and_its_address`. 18 rules broken one at a time, each red.
    - Storvald's full run 2,150 passed, its packages run 1,829 and FanRust's 2,820, all passed; the perf suite's allocation counts passed; clippy has nothing on the changed lines (it found `markdown_names` returning three lists as one tuple, now a struct of them). Tidied in the files touched: two doc comments that sat on the item above their own (`build_sentence`'s, `hash_shown`'s). PENDING - GitHub's run.
    - GitHub's run of `cad5f43` (2026-12-13): green. Against `5ccf2d1`, no
      count rose past 0.09 % (opening the list page again +0.081 %,
      compiling the controls page +0.060 %); leaving a page and coming
      back −0.34 %. Windows' and the packages' test jobs passed (Linux and
      macOS red as before, SV119).
  - The user's review 2026-12-13 of the build above:
    - "Hmm "run h2..." feels like hidden action at distance. Options?"
      What goes wrong: a `Run` is a part of the sentence that the text
      points at (`[words](name)`); `Run h2` is the look of every
      second-level heading, and only its name says so. A `Run` named
      `code` for `[see the code](code)` also restyles every piece of
      code in the Label.
      PROPOSED by Claude 2026-12-13, not agreed:
      - A. Keep `Run h2`: nothing new; the name carries the meaning.
      - B. **Slot words, as the built-in Slider's**: `Label notes
        slot.h2.font_size=22, slot.link.font_color=$accent`, in a
        `for=Label` style too, and `theme { Label .Notes }` for every
        Label. For: gogo's one way to restyle a part of a control
        (D109); the build checks the part and the word (G3002 lists
        them); a theme gives every Markdown text the app's look, which
        also answers the code-font question under RT7
        (`slot.code.font=$mono` in the theme's Label style); a `when` on
        the Label can change a part (`when selected
        slot.link.font_color=white`, for a picked row); `Run code` is a
        plain `Run` again. Against: a Slider's slots are boxes, these
        are letters (text words only); several words on one part repeat
        its prefix (a style holds them); code changes a part through a
        `$token`, not by setting a `Run`'s word as today (a setter later
        if a program needs one).
      - C. A line word in the Label's body: `format h2 font_size=22`
        (lowercase, like `when`). For: reads as what it does. Against: a
        second way to restyle a part beside `slot.`.
      - D. Theme only: `theme { h2 font_size=22 }`. Against: set far
        from the Label, and one look for every Label.
      - Claude's pick: B.
      - DECIDED 2026-12-13 (the user): "1 go with A. Although how do I
        restyle all h2 in the app from one .gogo?" `Run h2` stays.
        Today there is no way: each Label writes its own `Run h2`, a
        `$token` in a shared file gives them one value
        (`Run h2 font_size=$h2Size`) but not one line.
        PROPOSED by Claude 2026-12-13, not agreed: a `for=Label` style
        may hold a part's `Run` (`style Doc for=Label { Run h2
        font_size=22 }`), and `theme { Label .Doc }` gives it to every
        Label: the spelling of A, in the place gogo already has for an
        app's looks. A Label's own `Run h2` wins over its style's, word
        by word, as a node's own words win over its style's.
      - The user, 2026-12-13: "Rt9 - I'm thinking new format or style
        keyword. The markdown style surface is large enough imo for it.
        How do we do global styles in gogo like accent colors or light
        dark theme?" Answered from REFERENCE.md "Themes", "Named colors"
        and "Theme type defaults": `$tokens` with `theme dark { … }`
        blocks, the built-in color names that flip under `dark`, page
        defaults (`theme { font_size = 15 }`), and every control of a kind
        (`theme { Button .AppButton }`); nothing holds Markdown's parts.
        PROPOSED by Claude 2026-12-13, not agreed, in place of the
        `for=Label` style above: a keyword of its own, `markdown`, for
        the looks of Markdown's parts, given to every Label and Document
        by a page default and to one node by a word:
        ```gogo
        markdown Reader {
            h2 font_size=22, font_color=$accent
            link font_color=$accent, underline=false
            code font="res://fonts/Mono.ttf"
            code_block background=$codeTint, corner_radius=4
        }
        theme { markdown = Reader }
        Document changelog markdown=Plain
        ```
        Why a keyword and not a style: the parts are text looks (`h1` to
        `h6`, `code`, `link`, `quote`) and block looks a `Run` cannot
        hold (a block of code's plate, a quote's bar, a list's bullet and
        room, a rule, the room between blocks, pictures and tables
        later); a style holds `when` and `transition` only. Why not
        `format`: code's word for one run's look is `TextFormat`, and
        this is many parts and blocks. A part is a line inside the
        block, from a closed list the build checks (an unknown part
        lists the real ones). `$tokens` in it follow the theme variant.
        Forks for the user: (1) the word: `markdown` (Claude's pick) or
        `format`; (2) `Run h2` on a Label and a Document: kept as a
        one-node change (A, the user's earlier pick), or dropped once
        `markdown` exists (one way to do one thing; a one-off is
        `markdown Notes extends=Reader { h2 font_size=20 }`), Claude
        leans to dropping; (3) block looks in the same block (Claude's
        pick) or a second keyword. Not built.
      - The user, 2026-12-13: "1. What about text_style? 2. Drop it 3. Go
        with your recommendation".
        - DECIDED 2026-12-13 (the user), fork 2: a part's `Run` (`h1` to
          `h6`, `code`, `link`, `quote`) on a Label and on a Document goes
          once the keyword is built; a one-off is a block that extends
          another. A `Run` a file's text names (`[words](name)`) stays:
          it is no part of Markdown.
        - DECIDED 2026-12-13 (the user), fork 3: block looks (a block of
          code's plate, a quote's bar, a list's bullet and room, a rule,
          the room between blocks, pictures later) go in the same block.
        - Fork 1, the user's question: `text_style`? Claude's answer: keep
          `markdown`. The code already says "text style" for something
          else: `enum TextStyle` names a file's style that gives text a
          format (`TextFormat::of_style(TextStyle::Link)`), one look for
          one run. This block is the looks of every part of Markdown and
          of its blocks, so `text_style Reader { h2 … }` would name two
          things one way, and reads as one look (a caption, a title, as
          Flutter's `TextStyle` is). `markdown Reader` says what it is
          for: the marks a file's `rich"…"` and code's Markdown share
          (D300 in FanRust's decisions). PENDING - the user's word on the
          name; not built.
      - The user, 2026-12-13: "Markdown word - it's not only for markdown,
        also for rich text. We may add more extensions to it later. And
        it is restyling text. What other words or combination of words
        can we use?" Agreed: the block restyles the parts of any rich
        text, a file's `rich"…"` as much as code's Markdown, and will
        take more parts. Words looked at, each as the block's keyword,
        the page default and a node's word:
        - `prose` (`prose Reader { … }`, `theme { prose = Reader }`,
          `Document readme prose=Plain`): short; Tailwind's word for
          exactly this, the looks of written content's headings, links,
          code, quotes and lists, whatever wrote it. A web word: a reader
          who does not know it learns it from the block's lines.
        - `typography`: a designer's word (Material, Tailwind's plugin);
          reads as "text looks" at once. Long on a node's line, and it
          suggests the body text too, which stays `font=` and
          `font_size=` (a `body` part could join it later).
        - `text_theme`: Flutter's `TextTheme`, named text roles. Clashes
          with gogo's `theme` (variants): `theme { text_theme = Reader }`.
        - `typeset`: how a text is set, its looks and its room; a rarer
          word.
        - `text_looks`, `rich_look`, `text_parts`: two words where gogo's
          keywords are one; `parts` names what is restyled, not that it
          is a look.
        - `text_style`: taken by the code (`enum TextStyle`, one run's
          look).
        Claude's pick: `prose`, then `typography`. PENDING - the user's
        word; not built.
      - The user, 2026-12-13: "Maybe text_theme and theme keywords? E.g.
        text_theme test ... theme .. text = test". Claude's answer: the
        shape is the one proposed (a named set, a page default that picks
        it, a node's word that overrides it), but `text =` cannot pick
        it: inside a theme block `text = #E8E6E1` already sets the
        built-in `text` color (a mode token), and on a node `text=` is
        its content, so a node could not pick a set with the same word a
        page default does (every theme entry is spelled as the node's
        word: `font`, `font_size`, `font_color`). `text_theme` works with
        `text_theme` as its entry and node word too:
        `text_theme Reader { … }`, `theme { text_theme = Reader }`,
        `Document readme text_theme=Plain` (Flutter's
        `ThemeData.textTheme`). Its risk: `text_theme dark { … }` reads
        as a dark variant that switches by itself; the build would refuse
        a text theme named as a theme variant, its message naming
        `theme dark { text_theme = … }`. Claude's order: `prose`, then
        `text_theme` with that guard. PENDING - the user's word; not
        built.
      - DECIDED 2026-12-13 (the user): "Go with text_theme and the
        guard." `text_theme Reader { … }` declares a set; `theme {
        text_theme = Reader }` (and a variant's block) picks it for the
        page; `text_theme=Plain` on a node picks another; the build
        refuses a text theme named as a theme variant. Being built,
        before step 3 of the Document (pictures), whose looks go in it.
        - Built 2026-12-13 by Claude: `text_theme Reader extends=Base,
          spacing=12 { h2 font_size=22 … }`. Its lines: `h1` to `h6`,
          `code`, `link`, `quote` (a `Run`'s text words: `font`,
          `font_size`, `font_color`, `background`, `bold`, `italic`,
          `underline`); `code_block` (`background`, `corner_radius`,
          `padding`); `quote_bar` (`color`, `width`); `rule` (`color`,
          `height`); `list` (`indent`, `bullet`); `spacing=` on the
          block's own line. Picked by `theme { text_theme = … }` (a
          variant's block for that variant), a box's `theme
          text_theme=…` line for everything under it, and a Label's or a
          Document's own `text_theme=`; the nearest pick wins. New errors:
          G6007 (the guard: `dark` and every `theme <name> { }` of the
          build), G6008 (a pick that names nothing, is no name, or sits in
          a `when`), G6009 (a line out of shape), G6010 (`extends=` names
          nothing or comes back), G6011 (no name, or a name twice). G2037
          retired: a part's `Run` is G2028, its message pointing to a text
          theme. Checks: tests/text_themes.rs (17 tests);
          markdown_labels.rs and documents.rs moved onto text themes; 41
          rules broken one at a time, each red (the first run found two
          green: a test whose variant also changed the bullet, so it never
          saw a look that lays nothing out drawn alone; a bullet of no
          letters, which G8002 never asks a key of; both tests made to
          see them).
          Docs: REFERENCE "Text themes", gogo-errors, gogo-spec,
          gogo-design's kind words, the host tour. Pushed as `6c774b0`;
          GitHub's run: Windows' and the packages' tests passed, Linux
          and macOS red as before (SV119); perf red on compiling the
          controls page, +0.21 %, the check every property passes for
          `text_theme=` ([todo-perf.md](todo-perf.md) PF17, to fix with
          the next code commit).
        - DECIDED by Claude 2026-12-13 while building, for the user's
          review:
          - A Document's own `spacing=` is now the room under its statics
            only, as a Column's is between its children; the room between
            its blocks is its text theme's `spacing=` (0.75 em unwritten,
            as before). VISIBLE: a Document that wrote `spacing=` gets
            gogo's room between its blocks.
          - A Label takes a text theme's part words and its `bullet=`. The
            block looks (`code_block`, `quote_bar`, `rule`, `indent=`,
            `spacing=`) are a Document's: a Label writes its text as one
            rich text, its quotes and rules as letters ("▍ ", "———").
          - A `when` does not pick a text theme (G6008): the looks are read
            when a text is built. Code may (`set_prop_raw(node,
            PropKey::TextTheme, …)`); the text is built again.
          - A name declared twice is refused across `uses` files too
            (G6011): a variation is a block with `extends=`.
          - `bullet=` is a mark, as gogo's own `•` is: shown as written in
            every language. G8002 asks no key of it, letters and all, and
            a key on it is refused (G6009): nothing would show it.
          - A block of code's plate falls back to code's `background=`
            when `code_block` writes none, as before.
          - The theme word for code's font (asked above, under RT7's
            proposal): `text_theme Reader { code font=$mono }`; no word
            of its own.
          - Names: `text_theme`; the part words `code_block`, `quote_bar`,
            `rule`, `list`; the words `indent=` and `bullet=`. Rust:
            `TextPart`, `TextThemeDef`, `Page::text_themes`,
            `PropKey::TextTheme`, `PropKey::Indent`, `PropKey::Bullet`,
            `Blocks::write_rich_with_bullet`.
          - API breaks: `StaticPage` has a new field, `text_themes` (an
            emitted page carries it; a page written by hand adds `&[]`);
            `compile::MARKDOWN_PARTS` is gone.
    - "Why a picture ![]() no longer build? Am I missing something?"
      It never built in a file: before `c61253e`, `![logo](logo.png)` was
      refused ("`(logo.png)` after `[…]` names no `Run`"). What changed
      is that a file's text now reads Markdown's other marks; a picture
      is the one mark still refused, so an author does not see the word
      "logo" where a picture was meant. Code's Markdown shows the
      picture's words, as before. What a picture needs that is not
      there: a box with no node (a picture in a line is a node today,
      RT4); a size (Markdown gives none, and the size is known only once
      the picture is loaded); a loader for the address (`res://` and
      files load today; a web address is new, and loading it tells that
      server the text was read, which is why mail programs block such
      pictures).
      PROPOSED by Claude 2026-12-13, not agreed:
      - A. Keep: a file refuses it, code shows its words.
      - B. A file only: the build turns `![logo](res://…)` into a
        `{name}` box with an `Image` it makes. Saves one line over what
        works today; a node the file never wrote, with no name for code.
      - C. **A picture as a part of the text**: the text keeps a picture
        box (address, words, size once loaded); TurboDot loads `res://`
        and files; a picture alone on its line is a block; a web address
        loads only when the program turns it on and gives the loader.
        Works in a file and in code's Markdown, which is what a README or
        a help page needs. Built with the `Document` (RT7).
      - Claude's pick: C with the `Document`; a file refuses a picture
        until then (a refused text that later builds breaks no program).
      - DECIDED 2026-12-13 (the user): "2 build c".
    - "Fanrust - I push": FanRust's commits are the user's to push.
    - The `Document` question: under RT7.

- P2 · <span style='color:red'>TODO</span> · **RT10: A tap on a part of a text.**
  USER SEES: a link in a sentence is a Button between two Labels today.
  PROPOSED by Claude 2026-12-08, not agreed:
  - A `Run` with `on:activate=` is pressed as a Button is: `hovered`,
    `held`, `disabled` and `focused` are its states, Tab reaches it.
  - A finger counts on the run's letters on every line the run is on.
    Under a finger the place that counts grows toward 44 epx high where
    the lines around it leave room; under a mouse it is the letters.
  - A run made in Rust reports its id to one handler of the Label
    (`on:run_activate=`).
  Check: a tap test on a link that is broken over two lines.
  DESIGN, confidence medium.
  - The user, 2026-12-09: "maybe hyperlink support too?". PROPOSED by
    Claude the same day and DECIDED (the user: "Run and hyperlink
    support as you suggested - sounds good"): a `Run` takes `url=`.
    - `Run terms .Link url="https://example.com/terms"/termsUrl`: a tap
      opens the address in the system's browser, with no handler in
      code (TurboDot's `open_url`, `crates/turbodot/src/app.rs`).
    - The address is a string with a key, so a language can have a
      page of its own.
    - `on:activate=` stays for what happens inside the app. Both on
      one `Run` is a build error.
    - The address is not written in the sentence (`[terms](https://…)`
      is not read): every translation would repeat it, and the
      parenthesis would mean two things.
    - Not ruled: the finger's 44 epx, the handler for a run made in
      Rust, a look for a link already opened.
  - DECIDED 2026-12-12 (the user): as proposed: a `Run` with
    `on:activate=` is pressed as a Button is; under a finger its place
    grows toward 44 epx where the lines leave room; a run made in Rust
    reports its id to one `on:run_activate=` handler. Not asked: a look
    for a link already opened (Claude's, overnight).
  - DECIDED by Claude 2026-12-12 (overnight), for the user's review,
    found before building step 4:
    - **A `Run` that can be pressed is a press surface whose place is
      its words' letters**, one rectangle for each line they are on. A
      hit, a hover, a press and a release read those rectangles as a
      Button's read its own one; `hovered`, `held` and `disabled` are the
      `Run`'s states, so `when hovered { font_color=… }` on a `Run`
      recolors its words, and a recolor lays nothing out.
    - **The rectangles come from the text engine after layout**
      (`TextMeasure::rich_places`), asked only for a Label whose text
      holds a `Run` that can be pressed, and kept in the frame's look:
      a hit needs no text engine, and a page with no such `Run` pays
      nothing.
    - **Each such `Run`'s words get a look of their own** (`TextLook`
      has a new field, `tap`), so two links of the same color are still
      two places. A look's `tap` neither lays out nor paints.
    - **Under a finger a run's place grows to 44 epx high**, centered on
      its line; where two grown places overlap, the run whose letters
      are nearer the finger wins. Under a mouse it is the letters.
    - **`url=`**: a release on the words is the `Run`'s `activate`, as
      for any press surface; a host opens the `Run`'s address when it
      has one, and TurboDot does (`open_url`), with no handler in code.
      `url=` and `on:activate=` on one `Run` is a build error.
    - Built first: a press with a mouse and a finger, hover, held,
      `activate` and `url=`. After them: Tab and Enter, and
      `on:run_activate=` for a run made in Rust.
  - DECIDED by Claude 2026-12-12 (overnight), for the user's review,
    found while building step 4: **words that are no link keep a
    finger's reach off theirs.** In "Read the [terms of use](terms)",
    broken after "terms", the grown place of "of use" on the second line
    reached up over "Read" on the first, so a finger on "Read" opened the
    terms. Now a finger on any letters takes those words: a link's, or
    nothing. The grown place counts only off every letter. For that the
    frame keeps the place of every run of a Label that has a link, not
    of the links alone; a Label with no link still keeps none.
  - Built 2026-12-12 by Claude (overnight, step 4): a press on a `Run`
    with `on:activate=` or `url=`, as decided above.
    - `Run guide .Link, url="https://…"/guideUrl` opens its address with
      no handler in code: TurboDot calls `open_url` on the `Run`'s
      `activate`; a host of its own reads `rt.url_of(&page, run)`. The
      address takes a key like any text.
    - Where the runs sit comes from the text engine after layout
      (`TextMeasure::rich_places`): one rectangle a run a line, for
      every run of a Label with a link. A line's rectangles reach
      halfway to the lines above and below, so a mouse between two
      lines of one link still finds it. They are found again only when
      the Label's size, its text box, its sentence or the text engine
      changed: a frame that moves no letter of a link asks nothing.
    - A press lifted on the sentence's other words takes nothing, by the
      rule a press follows.
    - `Program::tap(run)` taps the middle of a `Run`'s first line.
    - Fixed on the way: with TurboDot's `ads` feature, a page measured a
      rich text as its plain letters (a run in a bigger size did not make
      its line taller), since step 2. `set_screen` asked for the screen
      it has returns at once (GitHub's run of `fd95f68`, under RT5).
    - Breaks: `TextLook` has a new field `tap`; `gogo_text::RunRect`'s
      `is_background` is `kind: RunRectKind` (`Background`, `Underline`,
      `Place`); `TextMeasure::rich_places` is new (its default finds
      nothing); `gogo_ui::draw::hit_reaching` is new; `Kind::Run` is a
      press surface; `PropKey::Url` is new; `text_shape_box` moved from
      gogo-wgpu to gogo-text; `Resolved::tap_places` is new.
    - Docs: REFERENCE.md "Rich text in a `.gogo` file" (a `Run` can be
      pressed), the kinds table and the look's fields; gogo-errors.md
      G2032; gogo-spec.md's rich text row; gogo-design.md's kind words.
    - Tests: `run_taps.rs` (8), gogo-text's
      `a_text_with_a_link_hands_out_the_places_of_its_runs`, TurboDot's
      `a_rich_label_is_as_tall_as_its_biggest_run`, the tour's
      `a_link_in_the_help_pages_sentence_opens_a_page_or_an_address`
      (the help page has both kinds of link), the reload test
      `a_reload_that_adds_a_screen_word_poses_the_page_for_its_screen`.
      22 rules broken one at a time, each red. Storvald's full run
      2,094 passed, its packages run 1,778 and FanRust's 2,767, all
      passed.
    - Measured on this PC, the perf suite's scenarios counted by
      single-stepping them, against the code before this step: a still
      frame 3,535 to 1,837 instructions (−48 %), a slid frame 4,116 to
      2,418 (−41 %), leaving a page and coming back 98,661 to 76,037
      (−23 %), all from `set_screen`; a mouse move −0.69 %, a slider step
      −1.28 %, a text change −1.19 %; a scroll step +0.06 % (3,348,153
      to 3,350,288, in the draw's walk and the layout's compare of looks,
      which this step does not change: where the compiler put things);
      starting the program +0.03 %. The hit's walk over nodes on a page
      with no link is compiled on its own and costs what it did (4,404
      in a mouse move). Allocations: the perf suite's counts the same.
    - PENDING - Tab and Enter on a `Run`; `on:run_activate=` for a run
      made in Rust; GitHub's run.
    - GitHub's run of `2480e57` (2026-12-12): a still frame 3,569 to
      1,643 instructions (−54 %), a slid frame −46 %, leaving a page and
      coming back −20 %, a mouse move −0.97 %, a slider step −1.76 %, a
      text change −1.63 %. The perf job was red for opening the list page
      +0.39 % (and again +0.39 %): `memcmp` +7,010, the only function
      that moved. `url` went into the table of property words before two
      older words, and a lookup that reads the table in order compares
      one more word; my notes of 2026-11-24 (D145) say new words go last.
      `url` is last now (step 4's next commit). Windows' and the
      packages' test jobs passed. PENDING - GitHub's run after it; Tab
      and Enter on a `Run`; `on:run_activate=`.
    - GitHub's run of `0060cfd` (`url` last, 2026-12-12): green, and the
      list page's open did not come back (1,833,454 instructions, +0.39 %
      on `fd95f68`): `url`'s place was not the cause. `memcmp` fell in
      every other scenario (a still frame −286, a first frame of the
      list page −2,884) and rose only in the list page's two opens
      (+7,010, +6,734). On this PC the open runs the same calls and 527
      fewer instructions of gogo's own code. Not found: no change of
      step 4 compares more strings there. Maybe where the open's strings
      sit in memory (glibc's `memcmp` takes a longer road near a page's
      edge, and step 4 made two structs bigger), not proven. PENDING -
      the user's call: look further (a Linux machine with Valgrind would
      say which call), or accept it.
      - DECIDED 2026-12-12 (the user): accepted ("accept list page open
        costs").
  - The user, 2026-12-12 morning, on the decisions above: kept; Tab
    and Enter "ok for now, will need to work with kbd later". On `url=`
    with `on:activate=` being a build error: "what if we allow both and
    have on:activate return true/false for handled? long term
    ergonomics implications? perf?". Claude's answer the same day:
    - A page's `handle` serves every event of the page and returns
      nothing. A `bool` back would be written in every arm of every
      page's `handle`, for one case, and `true` reads both ways ("I
      handled it, do not open" or "go on, open").
    - The web's way asks nothing of those who do not need it:
      `<a href onclick>` runs the handler, then opens the address,
      unless the handler called `preventDefault()`.
    - PROPOSED: both allowed. The handler runs first; then TurboDot
      opens the address, unless the handler called
      `host.keep_url_closed()` (name not settled). A handler that asks
      first ("You are leaving the app") keeps it closed and opens it
      later itself (`host.platform.open_url(url)`). A host of its own
      picks its order.
    - Cost: nothing a frame; one check of one flag at a press.
    - PENDING - the user's call.
  - The user, 2026-12-12 midday: "what if we pass a parameter to
    "prevent default" rather than some random global that we have to
    remember". DECIDED by Claude the same day, for the user's review:
    the event the handler gets carries it, as the web's does:
    `event.prevent_default()` on the `PageEvent` a page's `handle` gets.
    Both `url=` and `on:activate=` on one `Run` build (G2032 is no
    longer raised); the handler runs first, then the address opens
    unless the handler called `event.prevent_default()`. A page's
    `handle` keeps its shape: `PageEvent` gets a lifetime that a
    signature need not write. A host of its own reads `url_of` and
    picks its order.
  - Built 2026-12-12 by Claude (`e760017`, `7eafd63`): G2032 retired;
    a page's handlers run first, then TurboDot opens the address unless
    one of them called `event.prevent_default()`. The tour's guide link
    has a handler that keeps the address closed with no network (test
    `a_link_with_a_handler_opens_its_address_unless_the_handler_keeps_it_closed`,
    2 rules broken one at a time, each red). Breaks: `PageEvent` has a
    lifetime and a field of TurboDot's own, so code that hands a page an
    event itself makes it with `PageEvent::new(handler, kind, node)`
    (FanRust's four tests that wrote it field by field call it now).
    Not built: a widget's own code cannot keep the address closed (it
    gets no page event); a page's handler of the widget's signal can.
  - DECIDED by Claude 2026-12-12 (the user away), for the user's review,
    found before building `on:run_activate=` for a run code writes:
    - **Code gives the words of a link an id**:
      `text.push_link("try again", LinkId(1), &link_format)`. A press on
      those words sends the Label's `on:run_activate=` handler the id:
      `Label status on:run_activate=retry` makes `Handler::Retry(LinkId)`.
      The id is code's own, so code reads it as it likes (a row's
      number, a place in a list of addresses).
    - **An address can go with the id**:
      `text.push_link_to("guide", LinkId(2), "https://…", &link_format)`.
      After the page's handlers TurboDot opens the address, unless one of
      them called `event.prevent_default()`: what a `Run`'s `url=` does.
      Needed so a link in Markdown opens with no code at all: the reader
      gives each link an id and keeps its address with the words.
    - **One field says what a press on words presses**:
      `TextFormat::tap` is `Option<Tap>`, `Tap::Run(node)` for a
      sentence's `Run` and `Tap::Link(id)` for code's words, so a format
      cannot be both.
    - **A finger's 44 epx and "words that are no link keep a finger off"
      hold for code's links as they do for a `Run`.**
    - **Code's links have no `hovered` or `held` look yet**: a look
      follows a node's states, and code's words are no node. A mouse over
      them changes nothing on screen. A difference flagged for the user;
      a later item, with Tab and Enter.
  - Built 2026-12-12 by Claude (`7bb5932`), as decided above, with one
    change found while building: no `push_link_to`. An address is a call of
    its own, `text.set_link_url(LinkId(2), "https://…")`, because a link
    made of two pushes (a bold word inside it, as Markdown writes) has one
    address.
    - `RichText::push_link(words, LinkId, &format)` and
      `RichText::set_link_url(LinkId, url)`; `Blocks` has the same two and
      `Blocks::link_url`; `RichStr::link_url`. A Label's
      `on:run_activate=retry` makes `Handler::Retry(LinkId)`; the event is
      `EventKind::RunActivate(LinkId)`, on the Label.
    - A press is a `Run`'s: a finger's reach around the words, a lift on
      other words or on another link takes nothing.
    - The Markdown reader gives each link an id, its place among the links
      from 0, and its address. TurboDot opens a link's address after the
      page's handlers, unless one called `event.prevent_default()`; a host
      of its own reads `rt.link_url(&page, label, link)`.
    - The frame places the words of code's links only for the Labels whose
      rich text holds one (a list kept at `set_rich`): a page whose code
      writes no link pays one check a frame.
    - `Program::tap_link(label, link, t)` for tests; `LinkId` is in
      TurboDot's prelude.
    - Breaks: `TextFormat::tap` is `Option<Tap>` (`Tap::Run(node)`,
      `Tap::Link(id)`); `TapPlace::run` is `TapPlace::tap`, an
      `Option<Tap>`; `EventKind::RunActivate` is new, so a `match` over
      every kind needs an arm; `HandlerValue::ValueLink` is new; a
      `RichStr` and a `RichText` hold their links' addresses.
    - Docs: REFERENCE.md "Rich text from code" (a link in the words),
      "Markdown" (a link opens its address) and the events table;
      gogo-spec.md's events; the events card; gogo-errors.md G0072.
    - Tests: `code_links.rs` (5); `markdown.rs`'s
      `a_markdown_link_has_an_id_and_its_address`; rich.rs's
      `a_link_is_a_format_of_its_own_and_keeps_its_last_address`; the
      tour's `a_link_code_wrote_opens_its_address`; two examples in the
      docs of `RichText`. 13 rules broken one at a time, each red.
      Storvald's full run 2,135 passed, its packages run 1,814 and
      FanRust's 2,805, all passed.
    - PENDING - a `hovered` and `held` look for code's links; Tab and Enter
      on a link (with a `Run`'s); GitHub's run.
    - GitHub's run of `5176b98` (2026-12-12): Windows' and the packages'
      test jobs passed (Linux and macOS red as before, SV119). The perf
      job red for leaving a page and coming back +0.27 % (98,762 to
      99,027): glibc's freeing of memory and `memcmp`, gogo's own code
      +12. Kept for the round's end ([todo-perf.md](todo-perf.md) PF17).

  - The user, 2026-12-12 evening, on links code writes taking their
    address in a call of its own (`set_link_url`): "why not single
    call?"
    - PROPOSED by Claude 2026-12-12, not agreed: add
      `push_link_to(words, LinkId, url, &format)`, one call for a link of
      one format with an address. It is `push_link` then `set_link_url`,
      so nothing new is kept and it costs nothing more. The two calls
      stay for a link of several formats (a bold word inside), which has
      one address. Not taken: the address in `TextFormat` (each format
      would hold a string, and formats are compared at every push);
      `LinkId`s handed out by the text (a handler matches a link by an
      id code chose).
      - DECIDED 2026-12-12 (the user): "yes to all three, build them. 4 - ok to keep as it was". Building.
  - Built 2026-12-12 by Claude (`7188476`): `RichText::push_link_to` and
    `Blocks::push_link_to`, `push_link` then `set_link_url`. The tour's
    test and REFERENCE.md's example write a link with it; REFERENCE.md
    says when `push_link` and `set_link_url` are the calls instead.

- P2 · <span style='color:red'>TODO</span> · **RT11: Order of building.**
  PROPOSED by Claude, not agreed. Each is one unit with its own tests:
  1. The engine: paragraphs kept, the two kinds of looks, a short
     label's small kept form (RT6). No change to the language.
  2. One paragraph with runs through the engine and the renderer (RT2),
     reached from Rust first (RT5).
  3. The written form (RT1) with translation (RT3).
  4. Taps (RT10), then boxes in a line (RT4).
  5. Blocks and the Markdown widget (RT7, RT9); Storvald's window shows
     its files and replies with it.
  6. Later: the tree and the mapped file (RT7), editing (RT8).
  DESIGN.
  - DECIDED 2026-12-12 (the user): steps 2 to 5 in this order, built
    overnight 2026-12-12, each one unit with its own tests, pushed to
    Storvald when checked. Step 1 (RT6) is DONE.
  - The user, 2026-12-12, before a night away: "I'll be out for the
    night - let's discuss as much as possible now so you can build
    all/most stuff independently over the next 8 hours. and if anything
    missed - immediately add it to tracker to survive compact for
    decision when I wake up, do as you propose, then when I'm back we
    can discuss and undo or keep some decisions".
    So, for the night: a fork found while building is decided by
    Claude, written here at once as "DECIDED by Claude 2026-12-12
    (overnight), for the user's review", and built; the user keeps or
    undoes it in the morning.
  - The user, 2026-12-12 morning, went through the 35 overnight
    decisions as Claude listed them in the chat: all kept. Notes and
    questions went to their points: RT2 (costs accepted), RT4 (a box
    named twice; `valign` ok for now), RT5 (`TextFormat`), RT9 (the
    reader in gogo, on by default; the looks; the view), RT10 (`url=`
    with `on:activate=`; keys later; the list page's open accepted),
    RT14 (bold and italic drawn), RT15 (isolate marks).
  - The user, 2026-12-12 midday: "finish RT4, then move on to do the
    rest of what we discussed. I'll be out for few hours, let's follow
    similar process to last night's". So the overnight rule holds for
    these hours. Order picked by Claude: RT4; `TextFormat` (RT5); `url=`
    with `on:activate=` (RT10); a format that names its style (RT5); a
    box written more than once (RT4); isolation in the layout (RT15);
    Markdown and its view (RT9, RT7); a box in a rich text code writes
    (RT4).
    - Claude, 2026-12-12 afternoon: isolation (RT15) moved before a box
      written more than once (RT4), and Markdown's reader before it too:
      a box drawn at several places needs a place for each in the frame,
      more work than thought; isolation and the reader are what the
      user asked for first.
    - Built 2026-12-12 afternoon and pushed together: `TextFormat`
      (RT5), `url=` with `on:activate=` (RT10), a format that names its
      style (RT5), isolation in the layout (RT15). Storvald's full run
      2,109 passed, its packages run 1,789 and FanRust's 2,780 (its four
      tests that wrote a `PageEvent` field by field call
      `PageEvent::new`), all passed; clippy has nothing on the changed
      lines.
    - GitHub's run of `1c57e09` (2026-12-12): perf green, every count
      within 0.1 % of `732777c`'s run (a first frame of the controls page
      +0.092 %, of the list page +0.073 %, opening the list page +0.067 %,
      compiling the controls page −0.068 %, starting the program
      +0.041 %; a still frame and a slid frame the same). Windows' and
      the packages' test jobs passed (Linux and macOS red as before,
      SV119).

- P2 · <span style='color:red'>TODO</span> · **RT12: Storvald as a viewer and an editor of code and rich text.**
  The user, 2026-12-11: "I'm also thinking of using storvald as
  potential viewer and copy/paste of code text and/or editor of code
  or rich text. Not sure when exactly. but something to consider
  during analysis." And: "let's track all of these and keep them in
  mind while designing and analyzing."
  USER SEES: Storvald's window cannot show a source file to read,
  select and copy from, and nothing edits more than one line.
  What it asks of the other points (Claude 2026-12-11, PROPOSED, not
  agreed):
  - RT6 and RT7: a source file is thousands of short lines, each a
    paragraph. Every timing of a long text is made on code as well as
    on prose.
  - RT8: an editor of code is a long text with a caret. RT8's places
    that stay right when text is put in before them, and one
    paragraph laid out again per key, hold for code as for prose.
  - A selection runs over many lines and paragraphs; a copy gives
    plain text for code and the looks too for rich text (goal 11).
  - Code's colors (a keyword blue, a comment green) are looks that
    only paint (RT6): coloring a file lays nothing out again.
  - The engine lays a tab out as one space (`ParleyParts::build` in
    `crates/gogo-text/src/parley_parts.rs`); code needs tab stops.
  - A face whose letters are all one width, and long lines that do
    not wrap and scroll sideways.
  Check: open Storvald's largest source file and time its first
  screen; select 100 lines and copy them.
  DESIGN.
  - BUILT in part 2026-12-17 (FanRust D329): a Document numbers the lines
    of a plain text (`line_numbers=true`) and colors a `.gogo` file's
    words (`TextReader::read_code`, colors that only paint, as above);
    Storvald finds words in a file (Ctrl+F). PENDING - the rest above:
    tab stops, lines that do not wrap, editing.
  - Lines that do not wrap: since RT32.

- P3 · <span style='color:red'>TODO</span> · **RT13: Pictures and previews inside code.**
  The user, 2026-12-11: "another idea I have - code with embedded
  images e.g. // img src="abc.jpg" in rust code (this is example,
  likely not final) may be displaying the image inline or to the side
  etc. or even html previews."
  USER SEES: a comment that names a picture shows as its letters.
  What it asks of the other points (Claude 2026-12-11, PROPOSED, not
  agreed):
  - Three places for a picture: in a line (RT4's box in a line),
    between two lines (RT4's row between paragraphs, which Zed calls
    a block), and beside the text, in a column that scrolls with its
    line.
  - The viewer's own reader of the code finds the comment, as RT9's
    Markdown reader finds a link: the file names a picture, and
    never makes a widget or runs a handler by itself (goal 7). A
    preview of HTML is a row between lines that holds a page.
  - The file stays as it is: the picture is shown, never written into
    the text, so a copy gives the comment's letters.
  DESIGN.

- P3 · <span style='color:orange'>PENDING</span> - a family of separate files under one key, and a system family's own bold · **RT14: Bold and italic are drawn, not laid out.**
  Today `bold=true` and `italic=true` draw the font's regular letters
  thicker or slanted (RT6, RT2): the words take the room the regular
  letters take, and a hover that turns words bold lays nothing out.
  USER SEES: bold words a little tighter than a font's own bold face
  would set them; `bold=true` never picks a bold face the program has.
  Ways, when needed: `bold=true` takes the font's bold face when the
  program has one (laid out, so its room is right), else the drawn
  bold; or a word on a `Run` that asks for the real face.
  Check: a picture test of one word in the drawn bold and in a real
  bold face, and the width each takes.
  DESIGN, confidence medium.
  - The user, 2026-12-12: "ok for now, add it to tracker as P3 to
    investigate later if needed" (the overnight decision: color,
    underline, background, bold and italic only paint).
  - The user, 2026-12-13: "Afterwards let's discuss having real bold,
    if selected (e.g. from system fonts or bundled font)". Afterwards
    means after RT18 (the outline bold) and RT20 (the tour's Text page)
    are built. Talked over together with RT19 (room kept for bold).
  - PROPOSED by Claude 2026-12-13, not agreed, for the talk: a font key
    names one file today, so a bold face has nowhere to come from. A
    `font_family` block names a family's faces once
    (`font_family Reader { regular = "res://…Regular.ttf", bold =
    "res://…Bold.ttf", italic = …, bold_italic = … }`, then
    `theme { font = Reader }`); a system family loaded by code brings
    its bold and italic members with it. `bold=true` and Markdown's `**`
    then draw the family's bold face, laid out in it (its own widths);
    a family with no bold member keeps the outline bold (RT18). Cost: a
    text whose bold is a real face is laid out again when a word turns
    bold (a hover); drawn bold stays paint only. Later, the same block
    can name more weights (`medium`, `light`) for a `font_weight=`.
  - The user, 2026-12-13, on the `font_family` block: "is there some
    ergonomic/consolidation thing to do? I feel like we added a bunch
    new keywords".
  - PROPOSED by Claude 2026-12-13, not agreed, in place of the
    `font_family` block: no new keyword. A font key names a family, not
    one file, and each face's file says its own weight and slant (its
    OS/2 table), so nobody maps files to roles by hand.
    1. A variable font file is a whole family: `font="res://Inter.ttf"`
       gives a real bold with nothing more written.
    2. A folder is a family: `font="res://fonts/Roboto/"` takes every
       face in it. Two faces of one weight and slant, or faces of two
       family names, are a build error.
    3. In code, `add_face` under a key that has a face adds a member (a
       system family brings its members already).
    `bold=true`, Markdown's `**` and `key.styled(true, false)` take the
    family's bold face when it has one, laid out in it; else the drawn
    bold (RT18). Weighed and not proposed: words beside `font=`
    (`font_bold=`), which cascade apart (a `code font=` inside would
    keep the outer family's bold); a `font(regular=…, bold=…)` value in
    a `$name`; the block (a keyword and a namespace for what the files
    say themselves). Cost: every face in the folder is built into the
    program; what a reader of the `.gogo` file does not see is which
    faces the folder holds.
  - The user, 2026-12-13: "I like the file idea, but the folder is 'one
    thing to do 2 things' - not rusty. hmm". The variable file stays
    liked; the folder is not agreed: `font=` would then name a file in
    one place and a set of files in another.
  - PROPOSED by Claude 2026-12-13, not agreed, the folder withdrawn:
    `font=` names one file, always, and the language gets nothing new.
    A real bold comes from (1) a variable font file, whose bold is
    inside it; (2) code, where `add_face` under a key that has a face
    adds a member, each file saying its own weight and slant; (3) a
    system family, which brings its members. A font with one plain
    face keeps the drawn bold. Left for the day a program needs a
    family of separate files written in a `.gogo` file: a declared font
    in the shape `text_theme` and `atlas` have (`font Reader { regular
    = "…", bold = "…" }`, then `font = Reader`), the word `font` again
    and no new keyword. To check before building: that gogo-text's
    glyph cache draws a variable font at a weight.
  - AGREED by the user 2026-12-13: "yes, build it - variable fonts
    first, auto room". Work list:
    1. gogo-text draws a variable font file at a weight: `bold=true`,
       Markdown's `**` and `key.styled(true, false)` take the file's own
       bold (its `wght` axis at 700) and are laid out in it; a file with
       a slant or italic axis gives a real italic the same way.
    2. A font file with no such axis keeps the drawn bold and the drawn
       slant (RT18), as today.
    3. RT19's room: a text a `when` can turn bold or italic is as wide
       as its widest face, with no word written.
    4. A picture test, the tour, the docs.
    Not in this round (`font=` still names one file): a family of
    separate files added by code under one key, and a system family's
    own bold member.
  - SHIPPED (2026-12-13, Claude): work list 1 to 4.
    The engine: a face added from a file records the file's own bold
    weight (a `wght` axis that reaches 600 or more past the regular
    weight: 700, or 900 for a regular of 600 or more, or the axis's end)
    and whether it slants its own letters (an `ital` axis, or a `slnt`
    axis that leans right). A text's lay-out is kept by its face and the
    styles the face has of its own (`laid_key`), so a drawn bold still
    lays nothing out again. A rich text asks each format's own weight
    and slant. A letter that comes from another font, one with no bold,
    is thickened in a text whose bold is its face's own
    (`RunFont::is_emboldened`). New calls: `TextEngine::has_own_bold`,
    `has_own_italic`. A face from a system family keeps the drawn bold
    (PENDING above).
    Test fonts added to `assets/Fonts`: `Sora Variable.ttf` (111 KB, a
    weight axis) and `Geologica Variable.ttf` (349 KB, a weight and a
    slant axis), both under the SIL Open Font License.
    Checks, each red with the file's own style switched off:
    `a_variable_fonts_bold_is_its_own_and_is_laid_out`,
    `a_variable_fonts_bold_text_is_drawn_where_it_is_measured`,
    `a_variable_fonts_slant_is_its_own`,
    `a_letter_from_a_font_with_no_bold_is_drawn_bold_in_a_bold_text`
    (`tests/text_engine.rs`),
    `a_bold_run_in_a_variable_font_is_laid_out_in_its_own_bold`
    (`tests/rich_text.rs`). Measured: Sora's bold is 7 px wider in 245
    at 24 px, about 3 in 100 (the 5 in 100 said before was a guess).
    The tour's Text page shows a picked choice in Sora's own bold
    (`target/pictures/text_page.png`, looked at by Claude).
  - Seen by a user of an app already built: nothing changes unless the
    app adds a variable font file with a weight axis and asks for bold
    (`**`, a `Run`'s `bold=`, a text theme's `bold`, `key.styled`). Such
    a text is then in the file's own bold, and wider.

- P3 · <span style='color:lightgreen'>DONE</span> · **RT15: A value's isolate marks in the text code reads.**
  Today a sentence's `{$name}` is kept apart from the words around it
  by two invisible letters, U+2068 before it and U+2069 after it (RT1,
  step 3), and they are part of the text. For
  `Label status text=rich"Saved to **{$file_name}**"`,
  `rt.text_of(&page, status)` returns
  `"Saved to \u{2068}notes.md\u{2069}"`, not `"Saved to notes.md"`.
  USER SEES: nothing on screen. A test that compares `text_of` with
  "Saved to notes.md" fails; a copy of the words (RT8, later) would
  carry the two letters into another app.
  How others do it (looked up 2026-12-12):
  - Fluent (Firefox's translations) puts the same two letters around
    every value by default (`useIsolating: true`); programs turn it off
    to compare text.
  - MessageFormat 2 (Unicode's) isolates every value by default too
    (`bidiIsolation`: `"default"` or `"none"`).
  - Android leaves it to the program (`BidiFormatter.unicodeWrap`).
  - HTML's `<bdi>` and CSS's `unicode-bidi: isolate` isolate in the
    layout, with no letter in the text: the page's text reads clean.
  Ways:
  A. Strip them in `text_of` only. Cheap; `rich_of` and the letters a
     renderer gets still hold them.
  B. (the ideal) Keep the letters clean and mark the value's run as
     isolated: the text engine adds the isolation where it lays the
     text out, as `<bdi>` does, and nothing else ever sees it. A
     selection, a copy and a screen reader read clean text.
  Check: `text_of` of a sentence with a value equals its words alone,
  and the right-to-left picture test (RT3) still shows "notes.md"
  whole.
  DESIGN, confidence medium.
  - The user, 2026-12-12: "ok, add P3 tracker entry for possibly
    stripping marks in text_of, with examples. how do other frameworks
    do it? what's ideal correct long-term case?"
  - The user, 2026-12-12 midday: "do the ideal long term way now".
    DECIDED (the user): way B, built now.
  - DECIDED by Claude 2026-12-12 (the user away), for the user's
    review, found before building way B:
    - **Isolation is a word of a format**, `TextFormat::is_isolated`, so
      code isolates a user's name in a chat line as a sentence isolates
      `{$name}`. A run whose format is isolated never grows into the run
      before it: two values side by side stay two isolates.
    - **The text engine adds the two marks in its own copy of the
      letters** when it lays a rich text out (and when it makes its
      lines, which read the same copy): the page's letters, `text_of`
      and `rich_of` hold none. A rich text with no isolated run is laid
      out from its own letters, as before.
    - **Isolation does not make a text "laid out"** (`is_laid_out`, a
      font or a size): a sentence with a value is still measured as its
      plain letters, which the marks never widened; the lay-out's key
      (`rich_keys`) counts it.
  - Built 2026-12-12 by Claude (`19e51e2`): `TextFormat::is_isolated`;
    a sentence's value is a run in an isolated format; the text engine
    lays such a run out between U+2068 and U+2069 in its own copy of the
    letters (`laid_out_letters`), and makes its lines from the same copy.
    `text_of` of "Saved to **{$file_name}**" is "Saved to notes.md".
    Tests: gogo-text's
    `an_isolated_run_keeps_its_direction_apart_with_no_mark_in_its_letters`
    (a Hebrew sentence: laid out as the letters with their marks, and
    the "!" moves without them), `rich.rs`'s
    `an_isolated_run_never_grows_into_the_run_before_it`, the sentence
    tests' letters with no mark. 4 rules broken one at a time, each red.
    Breaks: `TextFormat` has a new field; `text_of` and `rich_of` of a
    sentence with a value return no marks.

- P2 · <span style='color:lightgreen'>DONE</span> · **RT16: A Label's first Markdown shows a frame late.**
  `Runtime::write_markdowns` writes a Label's Markdown in the frame,
  after that frame's resolve. The first write makes the Label's own
  rich text (`set_rich_by_id`, a new `RichId`) and sets its `text=` for
  the next resolve, so that frame's layout lays the old text out. A
  later write changes the rich text in place, which the same frame's
  layout reads (`pending_rewrites`). `set_text` shows in its own frame.
  USER SEES: for one frame after code first shows Markdown on a Label,
  the Label keeps its old words at their old size; what sits after it
  moves a frame late.
  Found 2026-12-13 by a probe while checking pictures: `Label notes
  text="Hi"` in a column, then `set_markdown(…, "Hello **there**
  friend")`: 22 epx wide in that frame, 198 the next; `set_text` 198 at
  once.
  Check: a Label's size in the frame of its first `set_markdown`.
  PROPOSED by Claude 2026-12-13: the first write reaches that frame's
  layout as a later write does. PENDING - the user's word.
  BUG, confidence high.
  - DECIDED 2026-12-13 (the user): "Build the fixes, then p8".
  - DONE 2026-12-13 (Claude): `set_markdown`, `set_markdown_in` and
    `append_markdown` take `&mut Page`, as `set_text` and `set_rich`
    do (a break), and make a Label show a rich text of its own at once
    (`show_own_rich`): the frame's Markdown write is then a change in
    place, which that frame's layout reads. Between `tick` and the
    frame, `rich_of` gives that rich text empty. Check:
    `a_labels_first_markdown_shows_in_the_next_frame`
    (`tests/markdown_labels.rs`), red with the fix taken out.

- P2 · <span style='color:lightgreen'>DONE</span> · **RT17: A Row is as tall as its wrapping Label measured with no width.**
  A Row asks each child its size with no width (`stack_min`,
  `layout.rs`), and a wrapping Label that fills it answers its longest
  word's width and its height on one line, words and pictures at their
  whole size (`text_extent`). With words alone the Row is one line tall
  and a Label that folds to more lines sticks out below it. With a
  picture the Row is as tall as the whole picture, though the Label
  shows it smaller.
  USER SEES: `Row width=400 { Rectangle 20x20; Label wrap=true,
  width=fill }` with a 1000 by 500 picture in its words: the Label is
  380 wide and 500 tall, its picture drawn 380 by 190, empty room
  under it (probe 2026-12-13).
  Tried 2026-12-13: the height taken at the longest word's width made
  FanRust's settings rows (`the_toggles_seed_from_fan_…`) and
  Storvald's list (`the_list_is_on_the_left_…`) taller; taken back.
  Check: that Row's height with a picture, and with words that fold.
  PROPOSED by Claude 2026-12-13: a Row measures a wrapping child's
  height at the width it gives it, after it shares its width out.
  FanRust's rows change where a Label folds. PENDING - the user's word.
  BUG, confidence high.
  - DECIDED 2026-12-13 (the user): "Build the fixes, then p8".
  - DONE 2026-12-13 (Claude): a Row's height is each child's at the
    width the Row gives it (`row_cross`, `layout.rs`): its room split as
    `place_stack` splits it, a written width less its padding, or its
    children's own widths for a Row as wide as they are. Seen: a
    wrapping Label that folds in a Row makes the Row as tall as its
    lines (it stuck out below); one with a picture makes it as tall as
    the picture it shows. FanRust's settings rows and Storvald's list
    keep their heights: their Labels get the room, one line. Checks:
    `a_row_is_as_tall_as_its_wrapping_label_folds`
    (`tests/layout_rules.rs`), `a_row_is_as_tall_as_its_labels_picture_shows`
    (`tests/pictures_in_text.rs`). Each of RT16's and RT17's rules
    broken alone went red (2 runs; the first found 4 green: 2 tests
    made to see them, an `overlay` check that no Row can need went, a
    `hug(n)` child's width that changes no height kept so `place_stack`
    finds its answer kept). Storvald's full run 2,212 (the count gate passed once its count was written again: the controls page's first frame measures 253 nodes, 229 before, as a Row asks each child at the width it gives it; its allocations stay 386) passed, its
    packages run 1,889, FanRust's 2,877; clippy clean on changed
    lines.

- P2 · <span style='color:lightgreen'>DONE</span> · **RT18: Drawn bold smears small letters.**
  Today a bold word is the regular letters' pixels spread out by
  `round(size × BOLD_GROW_PER_PX)` pixels, at least 1, on every side
  (`embolden` in `crates/gogo-text/src/lib.rs`, called from
  `parley_parts.rs`): at 14 px that is 1 pixel all round, up and down
  too. swash, the library that draws the letters, can thicken a
  letter's outline before it draws it (`Render::embolden`, FreeType's
  way, which browsers use for a font with no bold face).
  USER SEES: in Storvald's skills page (14 px) bold words look
  smeared: letters a pixel taller and wider, the holes in "e" and "a"
  filled in. FanRust's text tool draws its bold the same way.
  Tried 2026-12-13: the outline bold at the same strength; the picture
  of the skills page is clean (both pictures sent to the user). In
  gogo-text only `a_run_is_drawn_bold_or_in_its_own_face` went red: it
  checks the bold's size in pixels.
  Check: a test that draws a bold word at 14 px and finds its letters
  no taller than the regular ones.
  BUG, confidence high.
  - DECIDED 2026-12-13 (the user): "Yes, do outline bold, fanrust
    change is ok too".
  - DONE 2026-12-13 (Claude): a faux bold letter's outline is thickened
    before it is drawn (`swash_image`, `parley_parts.rs`), at the same
    strength (`BOLD_GROW_PER_PX`): each side of a stroke 0.6 px at 24 px.
    swash grows a letter right and up, so it keeps its baseline; it is
    drawn half its extra width to the left, as its advance stays the
    regular one. The raster spread (`embolden`) is gone. Seen: Storvald's
    bold reads clean. FanRust's text tool: bold is thinner below 40 px
    (at 14 px 0.7 px against 2 px), about as heavy from 40 px up, and no
    longer sinks below the baseline. Check:
    `a_faux_bold_letter_keeps_its_baseline` (`tests/text_engine.rs`), red
    with the spread (its bottom a pixel lower); bold's pixel sizes written
    again in 2 tests. Storvald's full run 2,231, packages 1,905, FanRust's
    2,896, all passed; the count file unchanged; clippy clean on changed
    lines, and 2 older warnings in `tests/text_engine.rs` fixed.

- P2 · <span style='color:lightgreen'>DONE</span> · **RT19: A word that turns bold keeps its width.**
  The user, 2026-12-13: "a 'reserve space for bold' that can ensure
  when text switches from normal to bold it's length doesn't change
  (will change by default). Can be useful for tabbed and other uis
  where clicking on a tab to select it might change text to bold and
  if no reserved space cause overlap."
  Today a drawn bold never changes a word's width: bold only paints
  (RT14), so nothing moves. It matters once a real bold face is laid
  out (RT14), whose letters are wider: the words then take more room
  when bold.
  USER SEES, with a real bold face and no room kept: a row of tabs
  where the picked tab's words turn bold; a click makes that tab wider,
  and the tabs after it jump right, or the words run into the next tab.
  Ways, to be weighed when talked over: a word on a Label that keeps
  the room its words take in bold whether they are bold or not; or a
  style that measures with the bold face and draws with either. Web
  pages do it with a hidden bold copy of the words.
  Check: a Row of two tabs; picking the first keeps the second where
  it was.
  DESIGN, confidence medium.
  - PROPOSED by Claude 2026-12-13, not agreed, for the talk: a Label
    word `bold_room=true`. The Label is as wide as its words in bold,
    bold or not; its words sit in that room at its `halign`. A tab
    style writes it once: `style Tab bold_room=true { when selected
    bold=true }`. Cost: one more measure of such a Label, kept with its
    lay-out. Not needed while bold is drawn (RT18): drawn bold never
    changes a width.
  - The user, 2026-12-13: "then let's revisit the bold room discussion
    again", after RT21, RT22, SV157 and SV158 are built.
  - The user, 2026-12-13: "what's best ergo wise? rust-y performant and
    maintainable?"
  - PROPOSED by Claude 2026-12-13, not agreed, in place of
    `bold_room=true`: no word. A text that a `when` can turn bold or
    italic (`when selected bold=true`, on the node or in its style) is
    always as wide as the widest of those faces. The build sees the
    `when`s and marks the node, so a text with no such `when` pays
    nothing. A flip then shapes that text's words again inside a box
    that does not change: the page is not laid out, where a box that
    grows lays out its row. With `wrap=true` the lines break as the
    widest face breaks them. Bold that code writes, or that is in the
    text itself (`**`), changes the width as any change of text does. A
    word to opt out only when someone needs the box to grow.
  - The user, 2026-12-13: "is it unexpected action as you propose? or
    good to have default? I'm thinking". Not agreed.
  - Claude's answer 2026-12-13, not agreed: a good default, because it
    is what happens today. Bold is drawn now, so a `when` that turns
    words bold moves no box in any program; with a real face and no
    room kept, those same files would start to jump. The rule in one
    line: bold and italic are looks, as a color is, and a look never
    moves a box; `font_size` is a size, and does. What a user can see
    of it: a text a `when` can turn bold is a few pixels wider at rest
    than its plain words (about 5 in 100), which shows only where a
    plate hugs words that sit at its left; centered words, a Button's,
    look as before. It lands with RT14 (no width differs until then).
  - AGREED by the user 2026-12-13: "yes, build it - variable fonts
    first, auto room". The room is kept with no word written: a text a
    `when` can turn bold or italic is as wide as its widest face. Built
    with RT14's variable-font bold.
  - FOUND by Claude 2026-12-13, while building: no box took `bold=`.
    The word was a `Run`'s and a text theme part's alone, so the file
    the answer above shows (`when selected bold=true` on a tab) did not
    build, and "it is what happens today" was wrong for a file: only
    code could turn a Label bold (`key.styled`).
  - DECIDED by Claude 2026-12-13, for the user's review: `bold=` and
    `italic=` are words of every box that shows text (Label, Button,
    Input, Check, Radio, Toggle), beside `font_size=`. No new word. Not
    handed down: a Label inside a bold Button writes its own. A box with
    no text refuses them and names the boxes that take them.
    - DECIDED 2026-12-13 (the user): "bold= italic= stay". The two
      words stay words of every box that shows text.
  - SHIPPED (2026-12-13, Claude): a box whose `when` writes `bold=` or
    `italic=` (on the box or in its style) is measured in each font its
    `when`s can show it in and takes the widest and the tallest
    (`Node::BOLD_ROOM`, `ITALIC_ROOM`, marked at the build;
    `style_room` in the layout). A box with no such `when` pays nothing.
    A bold code writes (`prop::BOLD`) keeps no room: the box grows.
    The words reach the text engine as a style ending on the box's font
    key (`Resolved::font`); the styled keys are texts of the page
    (`Page::font_styles`, `note_font`).
    Checks (`tests/text_styles.rs`): `a_tab_a_when_turns_bold_keeps_its_room`
    (red with the room off), `a_bold_label_is_drawn_and_measured_in_its_bold_key`,
    `code_turns_a_box_bold_and_it_grows` (red when only marked boxes are
    read), `a_box_with_no_text_takes_no_bold`; the tour's
    `a_picked_choice_turns_bold_and_moves_no_choice`, with Sora (red
    with the room off: the picked Radio grew 1 epx and the next moved).
    Round `bold1`, RT14 and RT19 together: Storvald's full run 2,273,
    packages 1,931, FanRust's 2,929, all passed; clippy clean on changed
    lines. The count file differs in one line, of the build: compiling
    the controls page takes 3,290 allocations, was 3,267 (the styled
    font keys); every count of a running page is as before.
  - Differences from the answer above, for the user's review:
    1. A flip of a kept box runs the kept layout for that box, which
       finds its size unchanged. The answer said the page is not laid
       out.
    2. A wrapped text breaks its lines in the font it shows in. The
       answer said the lines break as the widest font breaks them
       (RT26).
    3. A `Run` a `when` turns bold gets no room (RT26).
  - DONE 2026-12-14 (Claude): differences 2 and 3 are closed by RT26,
    which was what kept this PENDING: a wrapped text takes its bold
    look's lines, and a `Run` keeps each word's bold room.

- P2 · <span style='color:lightgreen'>DONE</span> · **RT20: Rich text has no recipe, no example to run and no card.**
  REFERENCE.md describes every rich-text feature, and the docs test
  builds its examples. COOKBOOK.md has no recipe for any of them; the
  tour (`examples/tour`) shows only the help page's sentence with two
  `Run` links; `docs/cards` has no card for `Document`, `Run` or
  `text_theme`, and `Label.md` does not say a Label shows rich text or
  Markdown.
  USER SEES: someone who wants a link in a sentence, an AI's reply
  shown as it arrives, or Markdown in the app's own colors finds no
  "How do I" recipe and nothing to run and look at.
  Plan, agreed 2026-12-13:
  - one Text page in the tour (`cargo run -p turbodot-example-tour`):
    a Document with a sample Markdown that uses every part (headings,
    bold, italic, a line through, code, links, a quote, nested,
    numbered and task lists, a code block, a rule, an aligned table, a
    bundled picture and a web picture); a text theme for every part,
    and a dark look with its own text theme behind a switch; a button
    that streams a reply a few words at a time; a button that quotes
    what the reader selected; a Label that shows Markdown; a sentence
    with `Run` links;
  - COOKBOOK recipes, their Rust cut from the tour, each with a tour
    test;
  - cards: `Document.md`, `Run.md`, `keyword/text_theme.md`, and rich
    text and Markdown in `Label.md`.
  Check: the tour's tests pass on the Text page; the docs test builds
  every new example.
  DOC, confidence high.
  - DECIDED 2026-12-13 (the user): "build all thr tour, cookbook,
    cards".
  - DONE 2026-12-13 (Claude): the tour's Text page
    (`examples/tour/ui/text_page.gogo`, `ui/text_sample.md`, a picture
    `ui/pictures/hills.png` made for it; its button "Text" on the
    window's list). Its sample has every part but a web picture: the
    tests use no network, and the recipe tells of web pictures in words.
    The dark switch is a `Toggle` on the page; `host.ui.set_theme_variant`
    and `host.ui.link_url` are new in TurboDot for it. Eight COOKBOOK
    recipes, their Rust cut from the tour: a sentence with a link,
    Markdown on a Label, a text theme with a dark look, a long text, a
    reply as it arrives, select and quote, pictures and tables, a link
    handled in code. Cards: `Document.md`, `Run.md`,
    `keyword/text_theme.md`, and rich text in `Label.md`; REFERENCE
    points to the page. Checks: 5 tour tests (the sample, a reply, a
    quote, the dark text theme, a link to a page), each red with its
    mechanism broken (3 tried), and the GPU test
    `the_text_page_is_drawn_light_and_dark`, which leaves its pictures in
    `target/pictures`. Found while building: RT22 (a task's box) and RT23
    (a built picture in a text never shown), and in FanRust's
    docs/todo-storvald.md SV157 (dark for a whole program) and SV158 (a
    Toggle's handler takes no value). Storvald's full run 2,236 passed,
    its packages run 1,905 and FanRust's 2,896; the count file unchanged;
    clippy clean on changed lines, and 5 older warnings in TurboDot's
    `pages.rs` and the tour's `main.rs` fixed; the GPU tests of the tour
    and of Storvald passed on this PC (Vulkan).

- P3 · <span style='color:lightgreen'>DONE</span> · **RT21: Code in Markdown is not in a monospace font.**
  A text theme's `code font=` names the font for code (RT9). Storvald
  bundles only Roboto Regular, whose letters differ in width, and sets
  no `code font=`.
  USER SEES: in Storvald's skills page, text lined up in columns with
  spaces inside a code block (make-todo's table shapes) does not line
  up.
  PROPOSED by Claude 2026-12-13, not agreed: bundle Roboto Mono
  (Apache 2.0, one more font file) in Storvald and add
  `code font=` to its text theme.
  Check: a picture test of a code block whose columns line up.
  DESIGN, confidence high.
  - DECIDED 2026-12-13 (the user): "Do rt22 21 sv157 sv158, then let's
    revisit the bold room discussion again".
  - DONE 2026-12-13 (Claude): Roboto Mono 3.001 (`RobotoMono-Regular.ttf`
    of github.com/googlefonts/RobotoMono, unchanged) is in
    `crates/storvald/assets/` and `assets/Fonts/`, each with its
    license's `OFL.txt` and a README line. Storvald's skills page and the
    tour's Text page write `code font=` in their text themes; COOKBOOK's
    text theme recipe shows it. Checks: `code_shows_in_the_text_themes_
    code_font` (gogo-ui) and `code_on_the_text_page_shows_in_a_font_of_
    one_width` (the tour). Storvald's program grew by the font's 126 KB.
    A line that holds code is a little taller: Roboto Mono's lines are.
  - DECIDED by Claude 2026-12-13, for the user's review: Roboto Mono is
    under the SIL Open Font License 1.1, not Apache 2.0 as proposed;
    Google publishes it under no other license. The license lets a
    program carry the font with its `OFL.txt` beside it, which both
    folders do. The crate's license field is RT24.

- P2 · <span style='color:lightgreen'>DONE</span> · **RT22: A task's box in Markdown is a letter most fonts lack.**
  gogo's Markdown reader writes a task's box as a letter, "☐ " or "☑ "
  (RT9, `read_markdown`). Roboto has neither. Storvald finds them in the
  operating system's symbol font (`add_fallback_font_file`); the tour
  loads none.
  USER SEES: in the tour's Text page (`examples/tour/ui/text_sample.md`),
  "– ▯ a task done": an empty box, the same for a task done and one to
  do. The same in any app whose fonts lack the two letters, and on a
  phone or a PC with no such system font.
  Check: a picture test of a task done and one to do, with Roboto alone:
  a square, and a square with a check mark, in the text's color.
  PROPOSED by Claude 2026-12-13, not agreed: gogo draws the box itself,
  as it draws a quote's bar: a square a little smaller than the line's
  small letters, a check mark in it for a task done, in the text's color;
  a text theme's `task` line for its size, color and corners. A copy
  still gives "☐ " and "☑ ". For the tour until then: load the symbol
  font in its window as Storvald does, or a TurboDot call both use
  (`Program::add_system_symbol_font`).
  DESIGN, confidence high.
  - DECIDED 2026-12-13 (the user): "Do rt22 21 sv157 sv158, then let's
    revisit the bold room discussion again". Order: SV158, SV157, RT21,
    RT22; then RT19's talk again.
  - DONE 2026-12-13 (Claude): the Markdown reader keeps a task's letter,
    "☐" or "☑", in the blocks (a copy gives it), and every writer shows
    a box in its place (`TaskMark`, `RichText::push_task`,
    `Blocks::push_task`). The GPU draws the square's outline and a check
    mark (a new kind in `ui.wgsl`); TurboDot's first frame, drawn on the
    CPU, draws the same, in its words' color. A text theme's `task`
    line takes `size` (`color` and `corner_radius` were built, then
    dropped for RT25 before the push). Checks, each red without its part:
    `task_boxes.rs` (3 tests: the box in a line, a Document's tasks and
    their copy, a Label's), `a_tasks_box_takes_its_text_themes_look`,
    `a_tasks_box_is_drawn_with_its_check_mark_once_done` (gogo-wgpu, a
    GPU test) and `the_cpu_draws_a_tasks_box_with_its_check_mark_once_done`
    (TurboDot).
  - DECIDED by Claude 2026-12-13, for the user's review: (1) the box is
    0.8 of the text's size, about a capital letter's height, not "a
    little smaller than the line's small letters" as proposed: that is
    about 7 px in 15 px text. (2) A task in a list of bullets shows its
    box with no bullet before it, as GitHub and VS Code's preview do; a
    numbered task keeps its number. The box sits where the item's words
    start, not in the bullet's room.

- P3 · <span style='color:lightgreen'>DONE</span> · **RT24: The storvald crate's license names no font license.**
  The workspace's `license = "MIT OR Apache-2.0"` is every crate's
  (`Cargo.toml`), `storvald`'s too. Since RT21 the `storvald` package
  holds Roboto Mono, under the SIL Open Font License 1.1, with its
  `OFL.txt` beside it.
  USER SEES: crates.io's page for `storvald` says "MIT OR Apache-2.0";
  a tool that checks the licenses of a program's crates (cargo-deny)
  never hears of the OFL.
  PROPOSED by Claude 2026-12-13, not agreed: `storvald`'s own
  `license = "(MIT OR Apache-2.0) AND OFL-1.1"`, an expression
  crates.io takes. Only `storvald` carries the font in its package; the
  repository's `assets/Fonts/` copy is in no package.
  Check: `cargo publish --dry-run -p storvald` reads the field.
  DESIGN, confidence medium: the user's call, before the next publish.
  - DECIDED 2026-12-13 (the user): "RT24 - fix".
  - DONE 2026-12-13 (Claude): `crates/storvald/Cargo.toml` has its own
    `license = "(MIT OR Apache-2.0) AND OFL-1.1"`; every other crate
    keeps the workspace's. Checked: `cargo package -p storvald` writes
    that line into the package's `Cargo.toml`, with `assets/OFL.txt` in
    the package. `cargo publish --dry-run -p storvald` packages; its
    build of the package fails for another reason: it builds against
    crates.io's `turbodot` 0.6.0, older than this repository's (it knows
    no `text_theme`), and `storvald` 0.6.0 is on crates.io already. A
    publish needs the next version of every crate, in order: the user's.

- P2 · <span style='color:lightgreen'>DONE</span> · **RT25: A task's box is no Check.**
  RT22 draws a task's box in the renderer: a square and a check mark,
  sized and colored by a text theme's `task` line. It is no control.
  USER SEES: a notes app that restyles its checkboxes (`style` on
  `Check`) still shows Markdown's tasks in gogo's drawn square; a tap on
  a task does nothing; on a phone the 12 px square is hard to hit.
  PROPOSED by Claude 2026-12-13, for the user's question "is it better
  to draw in-engine or as a .gogo control that can be restyled?": the
  ideal is a real `Check` in the line. A Document or a Label makes
  `Check` nodes for the tasks it shows and reuses them, as a `repeat`
  reuses its rows; the line's box holds the node. A text theme's line
  names the style: `task style=TaskCheck`. A tap is sent to code,
  `on:task_toggle=`, with the task's place in the Markdown; code
  rewrites `[ ]` to `[x]` in its own text (gogo edits no text until
  RT8). `task color=` and `corner_radius=` say what a `Check` style
  says: dropped before anyone writes them; `size=` stays (the line's
  room). The drawn box stays where no node can be: a rich text code
  writes itself (`RichText::push_task`), and it looks like gogo's own
  `Check`. A "drawn-only control" template, with no node, was ruled
  out: a third kind of thing beside nodes and draws.
  Check: a test that a Markdown task shows a `Check` in its line,
  restyled by the text theme's style, and that a tap reaches
  `on:task_toggle=` with the task's place; a long Document makes
  `Check` nodes only for its shown tasks.
  DESIGN, confidence medium.
  - DECIDED 2026-12-13 (the user): "drop them and build teh long term
    with Check path".
  - DECIDED 2026-12-13 (the user), asked by Claude: (1) the native
    `Check` (one with no body of its own) draws its box's border in its
    text color, so it shows on a light plate as on a dark one, and a
    checked one an accent-filled box with a white check mark, not a dot.
    Every native `Check` of every program changes; FanRust's all have
    bodies of their own. (2) With no `on:task_toggle=` on the Label or
    the Document, a task's `Check` shows and takes no tap: a read-only
    text stays read-only.
  - DECIDED by Claude 2026-12-13, for the user's review: the line names
    a style as a node's line does, `task .TaskCheck size=14`, not
    `style=TaskCheck`: `style=` is no property in gogo (G2001). A
    page's `theme { Check .AppCheck }` restyles a task's `Check` with
    every other one. Found while building: the native `Check`'s mark is
    20 epx whatever its size; a task's `Check` is the line's size, so
    the mark must fit a smaller `Check`. A Document lays its blocks out
    after the page's layout, so it places its tasks' `Check`s in that
    step, the same frame. Larger than "medium": a hidden `Check`
    template per page, a pool per Label and Document, the tap carried to
    code, the native `Check`'s look.
  - Build plan (Claude, 2026-12-13), in order; each step with its
    tests and docs:
    1. Drop `task color=` and `corner_radius=`: the words, their read
       (`markdown_formats`), `TaskLook::color`, the tour's line, the
       docs; `size=` stays.
    2. The native `Check`: its box's border in its text color; checked,
       an accent fill and a white check mark (a new `Draw::CheckMark`,
       drawn by gogo-wgpu's check kind and TurboDot's CPU frame); its
       mark no bigger than the `Check`.
    3. The build: `task .TaskCheck size=14` (the `task` line takes `size`
       and a style); a hidden `Check` template per page, gogo's and one
       per text theme with a `task` line, under the root and outside its
       children (as a repeat's template), so it is never shown.
    4. The run: a pool of `Check`s per Label and Document, cloned from
       its text theme's template, parented to the host, linked under it
       in the placed tree as a repeat's rows are (`repeat_rows`), each
       kept on its task while shown; its `selected` from the task's mark.
       A Label's tasks are node boxes in its line (the `{name}` road); a
       Document places its tasks' `Check`s after its blocks' lay-out
       (`lay_out_documents`, the text engine's `rich_boxes`), the same
       frame.
    5. The tap: with `on:task_toggle=` on the host, a tap flips the
       `Check` and sends `EventKind::TaskToggle(TaskToggle)` on the host:
       the task's place among the text's tasks, its new side, and the
       byte of its mark in the Markdown (`TaskToggle::write_into`
       rewrites `[ ]` and `[x]`). With none, the `Check` takes no tap.
    6. Code: `HandlerValue` for it, `Handler::TaskToggled(TaskToggle)`.
    7. The tour's Text page ticks its tasks; a COOKBOOK recipe;
       REFERENCE, the `Check` and `Document` cards, gogo-spec.
  - Step 1 DONE 2026-12-13 (Claude): the `task` line takes `size` alone;
    `task color=` builds with G6009 (`a_tasks_box_takes_its_text_themes_
    look`).
  - Step 2 DONE 2026-12-13 (Claude): `Draw::CheckMark { rect, color,
    thickness }`, its shape in `draw::CHECK_MARK_POINTS` and
    `CHECK_MARK_LINE_SHARE` (moved from `TaskMark`), drawn by gogo-wgpu's
    check kind and TurboDot's CPU frame. The native Check edges its box
    in its text color, fills it with accent and draws a white check mark
    when checked, and draws its box no bigger than itself. Checks, each
    red with its part broken: `check_look.rs`,
    `a_native_check_draws_a_check_mark_and_shows_on_a_light_plate`
    (gogo-wgpu, GPU), `the_cpu_draws_a_checked_checks_check_mark`
    (TurboDot). The spec's "Default look" and gogo-design updated. A
    native Radio keeps its white ring: FanRust's SV160.
  - Step 3 DONE 2026-12-13 (Claude): a text theme's `task` line takes
    one style (`task .TaskCheck size=14`; two are G6009, an unknown one
    G5002, one for another kind G3006, each at the `task` line). The
    build makes a hidden Check per page, gogo's, and one per style a
    `task` line names (a theme takes its parent's through `extends=`):
    `Page::task_templates`, `TextThemeDef::task_template`, made right
    after the root and before `finish`, under the root in none of its
    children, gone in the run. A page's `theme { Check … }` reaches them.
    Every page has one node more: the count file moved (2 to 3
    allocations a page's start, `nodes_placed` + 1, the node count;
    written again). Checks: `a_text_themes_task_style_makes_the_checks_
    template`, `a_task_lines_style_is_one_the_file_declares_for_a_check`;
    3 compile unit tests now name the template.
  - Step 4's shape, found while reading (Claude, 2026-12-13): a text's
    Markdown is read after the frame's resolve (`write_markdowns`,
    `lay_out_documents`), so a Check cloned there would miss that
    resolve's tables, one frame late. So the Checks are made BEFORE:
    `set_markdown` and `append_markdown` scan the text for task markers
    (an upper bound: a marker in a block of code counts too) and clone
    that many from the host's template (a Document at most
    `DOCUMENT_TASK_CHECKS`, the most a view shows; past it a task shows
    the drawn box). A theme variant that picks another template clones
    again, before the resolve (`read_styles_again`). After the resolve
    the run only hands Checks to tasks: the box's node, the Check's
    `selected` written into this frame's look too, its place, and its
    link into its host's PAINT chain (`PlacedTree`): draw and hit see it
    under its host, clipped with it and over its text; the layout's
    chains never hold it, so a Document never stacks it as a static. A
    Label's task boxes keep their own size and middle (`fill_line_boxes`,
    `place_line_boxes`); a Document writes its tasks' rects after its
    blocks' lay-out. The renderers draw the drawn box only for a task box
    with no node.
  - Step 4, the Label's half, DONE 2026-12-13 (Claude): `task_spots`
    (markdown.rs, the reader's own parser options) lists a text's tasks;
    `prepare_task_checks` runs before the resolve for each text code
    changed (`set_markdown`, `append_markdown`, `set_text`), and
    `reserve_task_checks` makes Check `i` for task `i` in a group for
    each template, setting it checked. `attach_label_tasks` hands a
    Label's task boxes their Checks after the Markdown is written;
    `PlacedTree::relink_text_placed` links the shown ones last in the
    host's paint chain, and a Label's in its layout chain too (it places
    them only when it has children there). A task's Check fills its box
    (`fill_line_boxes`, `place_line_boxes`). Found: the declared-parent
    lint wants the clone's parent write noted. Checks:
    `a_labels_tasks_are_checks_in_their_lines`,
    `a_labels_checks_follow_its_markdown`,
    `a_tasks_check_wears_its_text_themes_style` (a variant's text
    theme's Checks in the frame it turns).
  - Step 4, the Document's half, DONE 2026-12-13 (Claude): each task in
    the blocks knows its place among the text's tasks (`BlockTask::
    index`, `Blocks::first_task_of`); a Document writes a shown block's
    task boxes with their Checks (`ViewPlace::task_checks`), lists where
    they sit when its shown blocks change (`place_tasks`, the text
    engine's `rich_boxes`), and the run writes each shown Check's rect
    every frame, moved by the offset (`lay_out_documents`). A group's
    shown Checks are a range now (a Document's are its shown blocks').
    A Document's Checks sit in its paint chain alone. Check:
    `a_documents_tasks_are_checks_that_scroll_with_its_text` (in the
    frame of the scroll; red without the rects written). Known limit: a
    Document's Checks do not follow the Document while it glides (an
    anim that moves it): they are placed after the layout, the glide
    after them.
  - Glide limit DONE 2026-12-13 (Claude), wider than written above: a
    Label's Checks jumped too. Each moved box glides on its own, and a
    flip of a widget's arrangement glides only that widget's nodes, so a
    task's Check (a clone, in no widget's list) jumped to where its text
    would land. Now a node a text places never glides on its own; it
    moves by as much as its host's glide moves the host, in the same
    frame (`move_text_placed_with_hosts`, after the glides in
    `glide_in_place`). An anim that moves the text (`translate`) already
    carried them: they sit in the host's paint chain, whose motion
    children inherit. Check: `a_tasks_check_glides_with_its_text` (a
    Label and a Document in a widget; red without the fix: the Label's
    Check 98 epx ahead of its line one frame into the glide).
  - Steps 5 and 6 DONE 2026-12-13 (Claude): `EventKind::TaskToggle(
    TaskToggle)` with `TaskToggle { index, is_done, at }` and
    `TaskToggle::write_into` (rich.rs). A tap or a key on a task's Check
    flips it and sends the event on its Label or Document
    (`push_check_flip` in input.rs, both of a Check's flips), not the
    Check's own `change`/`activate`. A task's Check is made with
    `interactive=false` unless its host has `on:task_toggle=`. The
    build: `task_toggle` among the events, G0072 on a kind other than a
    Label or a Document, `HandlerValue::ValueTask` (`Handler::Ticked(
    TaskToggle)`). `Runtime::task_check(host, index)` finds the Check
    that shows a task; TurboDot's `Program::tap_task(text, index, t)`
    taps it in a test. Checks, each red with its part taken out:
    `a_tap_on_a_tasks_check_reaches_its_texts_task_toggle`,
    `a_tasks_check_takes_no_tap_with_no_task_toggle`,
    `a_documents_task_check_is_tapped_where_it_shows`,
    `a_task_toggle_writes_its_side_into_its_text`,
    `task_toggle_is_a_texts_and_its_handler_carries_the_task`.
  - Step 7 DONE 2026-12-13 (Claude): the tour's Text page has
    `on:task_toggle=taskTicked`, whose code writes the tick into the
    text (`a_tapped_task_on_the_text_page_is_ticked_in_its_text`, red
    without the write). The GPU picture (`text_page.png`, light and
    dark) shows the done task's Check filled in the accent with a white
    check mark and the one to do edged in the text color. Docs: COOKBOOK
    "How do I let the reader tick a task?" and its text-theme bullet;
    REFERENCE's `task` row, the task bullet, the `task_toggle` event
    row; gogo-spec's `task` line, the event list and row; the Check,
    Document and events cards; G0072 in gogo-errors.md. The
    `run_activate` rows now name the Document too, as G0072 does.
  - Found in the round 2026-12-13 (Claude): step 4 made the placed
    tree's table of text-placed nodes on every page, task or not: 1 to 2
    more allocations a page's start (`expected_counts`). Now the table
    stays empty until a text places a node; the counts are as before,
    with no new count file.
  - The hidden Checks left the page's nodes 2026-12-13 (Claude; the
    user: "PF17 - fix", [todo-perf.md](todo-perf.md) PF17): step 3's one
    more node a page cost every page every frame. They wait in
    `Page::task_tail` and join the nodes at the page's first task.
    `TextThemeDef::task_template` is a place in `Page::task_templates`
    now, not a node.

- P1 · <span style='color:lightgreen'>DONE</span> · **RT23: A picture the build holds never shows in a TurboDot text.**
  A picture the build holds (`res://…`) is decoded and sent to the GPU in
  the first frame whose draws name it (`PictureLoader::upload_for_draws`,
  `crates/turbodot/src/pictures.rs`). The draws a frame names were read
  from `Draw::Image` alone (`PageStack::wanted_images`, `pages.rs`). A
  picture in a text (Markdown's `![words](res://…)` on a Label or a
  Document) is a box in a `Draw::RichText`'s line, so it was never sent.
  REFERENCE says such a picture "shows in the text's first frame".
  USER SEES: empty room the picture's size where the picture should be,
  on every frame.
  Check: `the_text_page_is_drawn_light_and_dark` (the tour, a GPU test)
  finds the sample picture's sun in the page's picture.
  BUG, confidence high.
  - DONE 2026-12-13 (Claude): a page's wanted pictures are read from
    picture nodes and from texts' lines alike (`add_drawn_pictures`,
    `pages.rs`). The walk runs only while some picture the build holds
    waits for its upload. The check is red without the fix. A sentence's
    `{name}` picture was never hit: it is a node, drawn as a picture
    node is.

- P3 · <span style='color:lightgreen'>DONE</span> · **RT26: Words still move inside a kept room in two cases.**
  RT19 keeps a box's room when a `when` turns its words bold
  (`crates/gogo-ui/src/layout.rs`, `style_room`): the box is as wide
  and as tall as its text in each font. Two things it does not hold.
  1. A `Run`: `Run docs { when hovered bold=true }` changes the format
     of some words of a sentence. The Label is then measured with that
     run bold (`fill_run_formats` in `runtime.rs` reads the `Run`'s
     words as they are now), and in a variable font file the bold words
     are wider.
  2. A wrapped text: `Label wrap=true { when selected bold=true }` is
     measured in both fonts and takes the taller, but each font breaks
     its own lines.
  USER SEES: a link in a sentence that turns bold under the mouse
  pushes the words after it right, and a line may fold; a wrapped Label
  that turns bold keeps its box, and a word at a line's end may jump to
  the next line.
  Ways: a sentence measured with each such `Run` in both fonts, the
  widest kept (one more build of the sentence's rich text); for wrapped
  text, the bold text's line ends handed to the regular text's lay-out.
  Check: a Label with a `Run` whose `when hovered` writes `bold=`, in a
  text engine whose bold is wider: the Label is as wide hovered as not.
  DESIGN, confidence medium.
  - DECIDED 2026-12-14 (the user): "fix SV159, then RT26". After SV159.
  - FOUND by Claude 2026-12-14, before building: the first Way above
    does not give what USER SEES asks. "The widest kept" keeps the
    Label's box, and the words after the bold link still move inside
    it. Three ways for a `Run`, each possible with the text engine
    (parley 0.14 was read, nothing built: room added after letters by
    `StyleProperty::LetterSpacing` over a range; a line ended at a
    count of letters by `break_next_with_length`):
    - A. The Label takes the room of its widest look. Its box never
      changes, so nothing outside it moves; the words after the link
      still jump when the mouse comes over it.
    - B. The `Run` takes the room of its widest look: its regular
      words are followed by the room its bold words would fill, a gap
      of about 6 % of the link's width in a variable font. No word
      moves. It is RT19's rule for a box, said of a `Run`.
    - C. The `Run`'s regular letters stand where its bold letters
      would: a little more room between its letters, no gap after
      it. No word moves; the link reads looser than the words
      around it.
    PROPOSED by Claude, not agreed: B.
    For a wrapped text (case 2), one way: the text is laid out in its
    widest look first, and every other look ends its lines at the
    same letters. No word changes line; the narrower look's lines end
    a little before the box's edge. It needs a measure and a draw of
    a text "with its lines ended as font F ends them", through
    `TextMeasure` and `Draw::Text`.
    Asked of the user 2026-12-14; not built.
  - DECIDED 2026-12-14 (the user): "RT26 - case 1 go with B, case 2 go
    with proposed rule". A `Run` takes the room of its widest look,
    its regular words followed by the room its bold words would fill;
    a wrapped text ends its lines at the same letters in every look,
    those of its widest look.
  - SHIPPED (2026-12-14, Claude), a wrapped text: a box with
    `wrap=true` that a `when` can turn bold is drawn and measured in a
    font key with a lines ending (`font_style::lines_key`,
    `"Title#lines-bold"`): its own letters, each line ended where the
    bold text ends it. `Resolved::font` hands the key out, so a
    measure, a draw and a press read one lay-out. gogo-text lays such
    a text out in the bold look, counts each line's letters, lays it
    out as it shows and ends each line at the same count
    (`build_with_lines_of`). Its measure is the bold text's in every
    look.
  - SHIPPED (2026-12-14, Claude), a `Run`: a `Run` whose `when` writes
    `bold=` or `italic=` says so in its format
    (`TextFormat::can_turn_bold`, `can_turn_italic`). gogo-text
    measures each of its words in the two looks and puts what the word
    lacks after the space that follows it (`fill_room_gaps`), and
    takes the sentence's lines from the look with every such `Run`
    bold (`build_rich_with_rooms`). The sentence's measure is that
    look's.
  - DECIDED by Claude 2026-12-14 while building, for the user's
    review:
    1. Way B per word. The user's pick was shown on a link of one
       word. A link of several words keeps each word's own room, a
       little after each, not all of it after the last: with one room
       at the link's end, a link that wraps would push the words after
       it on its last line by what its first line's words grew.
    2. The room is after the space that follows the word, so a comma
       or a full stop against a link stays against it, and moves with
       its last letter when the link turns bold (about 2 px at 20 px
       in Sora). The other way leaves a gap between a regular link and
       its comma.
    3. Which look is "the widest" is a rule, not a measure: bold when
       a `when` can turn the text bold, and upright when a `when` can
       turn it italic (`Page::lines_look`). An italic is the narrower
       in most font files. In a file whose italic is the wider, an
       italic line may reach a little past the box's edge.
    4. The look whose lines a text takes rides its font key, as bold
       and italic do, before the style ending
       (`"Title#lines-bold#italic"`): no call between the layout, a
       renderer and a text engine changed, and a text with no such
       ending pays nothing.
  - DECIDED 2026-12-14 (the user, "ok with all 4"): the four points
    above stand as built.
  - Known limits, all for a font file with a bold of its own alone (a
    drawn bold moves no letter):
    1. A word is measured alone: what a pair of letters across its
       ends adds or takes (kerning with the letter before or after) is
       not counted. The checks hold to the pixel a letter is rounded
       to.
    2. A link's last word with no space after it on its line (the
       sentence ends there) keeps no room; the sentence's measure
       still does, so its box does not change.
    3. A text written without spaces (Chinese, Japanese) is one word
       to this: its room is after the first space that follows.
    4. A text that takes a look's lines is laid out twice, when it
       changes or its width does: its kept lay-out's lines are not
       broken again at a new width, it is laid out again.
  - Checks: gogo-text `a_text_takes_its_line_ends_from_its_bold_look`
    (short and long texts, a second width, one line, a drawn bold, an
    italic look), `a_link_that_can_turn_bold_moves_no_word_when_it_does`
    (one line, a hundred wrap widths, the measure, a link at the
    sentence's end, a drawn bold); gogo-ui
    `a_wrapped_label_a_when_turns_bold_takes_its_bold_looks_lines`,
    `a_run_a_when_can_turn_bold_keeps_that_looks_room`,
    `a_lines_ending_sits_before_the_style_and_comes_off_the_face`.
  - Breaks: `TextFormat` has two fields more (`can_turn_bold`,
    `can_turn_italic`), so a format written out field by field names
    them; `page::FontStyles` has `lines`.
  - Round (2026-12-14, Claude), Windows: Storvald's workspace 2312
    tests passed, its packages 1962, FanRust 2945, none failed; clippy
    has nothing on a changed line. `perf/expected_counts.txt` did not
    change: a page where no `when` turns a text bold or italic builds
    with the allocations it had (the first build of this work added 13
    to the controls page's 3290, five keys a font made again; such a
    page now takes the keys it holds). A page with such a `when` holds
    five keys more a font, made once at its build.
  - Not checked by anyone: a real page with such a link, in a font
    file with a bold of its own, under the user's eyes. No page of
    Storvald or of the tour has one. GitHub's counts on Linux are read
    after the push.

- P2 · <span style='color:lightgreen'>DONE</span> · **RT27: A task's Check sits off its line of words.**
  RT25 makes a Markdown task a `Check` put where the task's mark is in
  its line of text. The user, 2026-12-13, with a picture of the tour's
  Text page ("a task done", "a task to do"): "The rectangles for the
  control don't seem baseline aligned and alignment may be off based on
  line (similar issue to Radio?)". "fix all. if issues lmk".
  USER SEES: a task's box sits a little lower or higher beside its
  words, and not by the same amount on each line.
  Check: a task's Check on each of two lines is drawn the same number
  of whole pixels above its line's baseline, at a scale of 1, 1.25 and
  1.5.
  BUG, confidence medium (cause not read yet).
  - FOUND 2026-12-13 (Claude), two causes. (1) The box's middle was at
    the middle of the small letters (`parley`'s `VerticalAlign::MIDDLE`,
    CSS's `vertical-align: middle`): a box as tall as a capital hangs
    under its line, 3 pixels at 1.25 pixels an epx. (2) A Document's
    Check was placed from its block's corner as laid out, and the
    renderer rounded the Check apart from the block's letters: with
    blocks that start between pixels (10 epx apart at 1.25 is 12.5
    pixels) one task's Check sat a pixel lower than the next one's. The
    tour's own sample does not show (2): its theme's 12 epx is 15
    whole pixels.
  - DECIDED by Claude 2026-12-13, for the user's review: a task's box
    has its middle at the middle of the CAPITAL letters (the face's cap
    height, 0.7 em when its file has none), so it stands on its line as
    a capital does: its bottom 0 to 2 pixels under the line. A
    sentence's `{name}` box with `valign=center` keeps the small
    letters' middle: not listed, not changed.
  - SHIPPED 2026-12-13 (Claude): gogo-text lays a task's box out on the
    baseline with its own baseline at half its height plus half the cap
    height (`build_rich`, `cap_height_at`, `FaceMetrics::cap_height`),
    and hands a node's box and a task's out on whole pixels from the
    line's baseline (`make_rich_line`). A Document keeps each task's
    place from its block's corner (`task_places`, `task_blocks`) and
    places the Check from where a renderer rounds that corner to
    (`TextMeasure::on_pixel`, new, answers its argument by default).
    Checks, each red without its part:
    `a_tasks_box_stands_at_the_middle_of_the_capital_letters_on_whole_pixels`
    (gogo-text `rich_text.rs`),
    `a_documents_task_check_is_whole_pixels_from_its_blocks_letters`
    (gogo-text `text_engine.rs`; the old road gave 3, 3, 4 pixels), and
    on a GPU `a_tasks_box_stands_on_its_line_the_same_on_each_line`
    (the tour; the old road hung 3 pixels under the line at 1.25).
  - Differences a user sees: a task's box sits 1 to 2 pixels higher
    than before; a node in a sentence (`{name}`) moves by up to half a
    pixel, onto whole pixels.

- P2 · <span style='color:lightgreen'>DONE</span> · **RT28: A tap on a task's words does not tick it.**
  RT25: a tap on a task's `Check` flips it and sends `on:task_toggle=`.
  The Check is the size of the line (a 14 px text: about 17 px). The
  user, 2026-12-13: "Clicking 'a task done' should check/uncheck its
  task. Right now only clicking the small checkbox does it". "fix all".
  USER SEES: only a tap on the small box ticks a task; a tap on the
  task's words does nothing.
  Check: a tap on a word of a task's line flips the task's Check and
  sends `TaskToggle`; a tap on a link in that line opens the link and
  flips nothing; a drag over the words selects them and flips nothing.
  DESIGN, confidence high.
  - DECIDED by Claude 2026-12-13, for the user's review: the words are
    the letters of the task's own item (its first paragraph, each line
    it folds to), not the empty room beside them and not a list inside
    the item; a finger counts a little off them, as on a link; a link
    among them keeps its own press; a pointer that moved past the pan
    dead zone ticks nothing; a text with no `on:task_toggle=` takes no
    tap on them. The mouse keeps its arrow over them.
  - SHIPPED 2026-12-13 (Claude): `Tap::Task(u32)` (gogo-ui `rich.rs`),
    the task's place among the text's tasks; `Blocks::push_words` gives
    it to each run of a task's item that is no link, so a Label's and a
    Document's words are found as a link's are
    (`Resolved::tap_places`); the press keeps it (`Press::tap`,
    `draw::words_tap_at`) and a lift on the same task's words flips its
    Check and sends `TaskToggle`. Checks (gogo-ui `task_boxes.rs`):
    `a_tap_on_a_tasks_words_ticks_it`,
    `a_tap_on_a_documents_tasks_words_ticks_it`,
    `a_drag_along_a_tasks_words_ticks_nothing` (red without the dead
    zone), `a_tasks_words_take_no_tap_with_no_task_toggle` (red without
    the handler's check).
  - API: `Tap` has a third variant; a `match` on it with no `_` arm
    stops building.

- P2 · <span style='color:lightgreen'>DONE</span> · **RT29: The mouse shows no hand over a link, and the tour's Markdown links have no underline.**
  A link (a `Run` with `url=`, a Markdown `[words](address)`) takes a
  tap, and the mouse over it stays the system's arrow: TurboDot sets no
  mouse cursor but hidden or shown (`crates/turbodot/src/start.rs`,
  `hold_or_free_the_cursor`). gogo's own Markdown link is underlined
  (`crates/gogo-ui/src/markdown.rs`, `link: TextFormat { is_underlined:
  true, .. }`); the tour's Text page turns that off (`examples/tour/ui/
  text_page.gogo`, `link font_color=$accent, underline=false`). The
  user, 2026-12-13: "undeline hyperlinks, change mouse cursor to 'hand'
  (appropriate for the OS)". "fix all".
  USER SEES: over a link the mouse stays an arrow; in the tour's Text
  page the Document's links are colored and not underlined.
  Check: with the mouse over a link's words the page asks for the hand;
  off them, for the arrow; the tour's Document draws a line under a
  link's words.
  DESIGN, confidence high.
  - DECIDED by Claude 2026-12-13, for the user's review: the hand shows
    over a link only (a `Run` with `url=` or `on:activate=`, a Markdown
    link, a link code wrote), on its letters; a Button, a Check and a
    task's words keep the arrow, as on a desktop. No word was added to
    the language (RT30 holds a `cursor=` word as a proposal).
  - SHIPPED 2026-12-13 (Claude): `gogo_ui::MouseCursor` (`Arrow`,
    `Hand`) and `Input::mouse_cursor()`, set by `hover_sample`,
    `unhover` and a press's lift; `Program::mouse_cursor()` and
    `PageStack::mouse_cursor()` in TurboDot, whose window shows winit's
    `CursorIcon::Pointer` or `Default` after each move of the mouse and
    each frame (`start.rs`, `show_the_mouse_cursor`). The tour's text
    theme no longer writes `underline=false` on `link`; the cookbook's
    copy of that theme follows. Checks:
    `the_mouse_shows_a_hand_over_a_runs_words` (gogo-ui `run_taps.rs`),
    `the_mouse_shows_a_hand_over_a_code_links_words` (`code_links.rs`),
    `the_text_pages_links_are_underlined_and_show_the_hand` (the tour;
    red with `underline=false` back).
  - NOT CHECKED by a test: the cursor a real window shows. That is
    winit's call, for the user's eyes in the tour's window.
  - Known limit, as the `hovered` look has: what is under the mouse is
    read when the mouse moves. A text that scrolls under a still mouse
    keeps the cursor it had until the mouse moves.

- P3 · <span style='color:red'>TODO</span> · **RT30: A page cannot say which cursor the mouse shows over a box, and the mouse shows no text cursor over words it can select.**
  RT29 gives the mouse the system's hand over a link, by itself
  (`gogo_ui::MouseCursor`: `Arrow`, `Hand`). Nothing else changes the
  cursor: over an Input and over a Document's words, which a drag
  selects, a desktop program shows the text cursor (the I-beam).
  USER SEES: over a field or a text the reader can select the mouse
  stays an arrow; a page cannot give a custom button the hand.
  PROPOSED by Claude 2026-12-13, not agreed: (1) the text cursor by
  itself over an Input and over a Document's words; (2) a word
  `cursor=` on a box (`cursor=hand`, `cursor=text`, `cursor=arrow`),
  inherited by what is in the box, so a page says it once on a custom
  control. `MouseCursor` grows one variant for each.
  Check: the mouse over an Input asks for the text cursor; over a box
  with `cursor=hand`, for the hand.
  DESIGN, confidence medium.

- P2 · <span style='color:lightgreen'>DONE</span> · **RT31: Alt and a drag makes a box of carets from the press.**
  Asked 2026-12-22 by another project, which has a patch on `333a02fc`
  (not read here): "could it make a box of carets from where you press, like
  Notepad++? […] For everybody, or as a setting on the Document?"
  USER SEES: in a text that is typed in, Alt and a drag over four lines
  selects running text. A box is Shift+Alt and a drag, and starts at the
  caret there is, not at the press (`Input::press_document`,
  `DocumentView::press_carets`).
  PROPOSED by Claude 2026-12-22, not agreed: for everybody, no word in the
  file. Alt and a drag in one row adds a selection, as today. In another row
  it is a box from the press, and the other carets go; back in the first row
  they are there again. Ctrl+Alt and a drag adds a selection over any rows,
  as it does today (Ctrl is not looked at). Alt+click and Shift+Alt stay.
  Against a setting on the Document: the habit is the person's, not the
  page's. Against the middle button (VS Code's other way): it pans what
  scrolls both ways (`PageUi::middle_button_at`), as RT32's Document would.
  Check: `the_mouse_selects_as_in_a_code_editor` (`tests/document_edit.rs`)
  with a drag in one row, over three, and back.
  DESIGN.
  - DECIDED 2026-12-22 (the user): as proposed. "don't write any code until I
    say go since other session is working".
  - SHIPPED 2026-12-22 (Claude), after the user's "write from scratch":
    `TextEdit::press_added` and `drag_added` (`crates/gogo-edit`), which keep the
    carets of before the press and give them back in its row. A shake of the hand
    over one letter is a click still. A Document that is only read has one
    selection, so no box. Checks: `alt_and_a_drag_add_a_word_or_make_a_box`
    (`tests/document_edit.rs`), and random presses and drags (`tests/random.rs`).

- P2 · <span style='color:lightgreen'>DONE</span> · **RT32: A Document whose lines do not fold (`wrap=false`).**
  Asked 2026-12-22 by another project, which has a patch on `333a02fc`
  (not read here): "so long lines run on and scroll sideways […] Is `wrap=`
  the right word?"
  USER SEES: a long line of code goes on in the next row; nothing turns that
  off. `wrap=` on a Document does not build.
  PROPOSED by Claude 2026-12-22, not agreed: `wrap=`, the word a Label has.
  - With no word a Document folds, as today, `editable=true` or not.
  - Plain text and code only; Markdown folds whatever the word says.
  - It can change while the page shows (Alt+Z), the line at the top stays.
  - The line numbers and the boxes written in the Document stay in place
    sideways. A key brings its caret into view sideways, and a drag past the
    left or right edge scrolls.
  - A bar at the bottom, by `bars=`; `scrollbar_side=top` is then no G1023.
  - A line of more than 6,000 letters still goes on in a new row about every
    4,000 (`document/pieces.rs`).
  Check: a caret typed past the right edge shows; the numbers stay; the
  view's top line stays when `wrap` turns; a file of 1 MB in the perf suite.
  DESIGN.
  - DECIDED 2026-12-22 (the user): "wrap=false, by default. existing pages will
    change. Alt+Z to wrap, also add "wrap on/off" toggle next to copy for text
    pages. remember the setting for all pages; the other points (1-5) sound
    good. except maybe 5 - explain with examples". So a Document with no word
    does not fold plain text or code, as a Label; not as proposed above. No code
    until the user's go.
  - What the new default changes in this repository (Claude, read 2026-12-22):
    two Documents of Storvald show plain text, `code` in `file_page.gogo` and
    `problem` in `preview_page.gogo`; the rest show Markdown. PROPOSED, not
    agreed: `problem` gets `wrap=true`, as a mistake is a sentence.
  - The toggle, PROPOSED, not agreed: a button "Wrap" beside the path's "Copy"
    (`project_page.gogo`), lit while on, as "Pin" is. Not over a picture, nor
    over a Markdown file as it reads. One setting for every file, kept between
    runs (`Settings`).
  - OPEN for the user: very long lines (cut into rows, as proposed); whether
    Storvald's editor starts with wrap off.
  - DECIDED 2026-12-22 (the user, "yes" to each): very long lines stay cut into
    rows; Storvald's editor starts with wrap off; `problem` gets `wrap=true`;
    the toggle as proposed: "just "Wrap" that lights up is good". Nothing is
    open; the code waits for the user's go.
  - SHIPPED 2026-12-22 (Claude), after the user's "write from scratch". Lines go
    on past the edge, the numbers stay, and the bar at the bottom is as long as
    the widest line, in view or not: a line not laid out yet counts by its
    letters. Beyond what was agreed: a touchpad's swipe sideways, a pan with the
    middle button, and Left and Right in a text that is only read. Checks:
    `tests/document_edit/wrap.rs` (gogo-ui), `a_touchpad_goes_sideways`
    (turbodot), `wrap_folds_the_lines_of_every_file` and, on a GPU,
    `long_lines_are_drawn` (Storvald).
  - Found by the full test run and fixed: a caret that code puts at a line's end
    was read as the start of the next line, so the view did not go to it, and
    Storvald's list of words closed after a word picked near the pane's edge
    (`DocumentView::block_and_letter`, `FilePage::offer_words`; check:
    `what_comes_next_is_offered_at_the_edge_of_the_pane`).
  - Timed 2026-12-22 (Claude; release, one PC, a view of 1,200 by 900), before and
    after, with no `wrap` word:

    | A file of 1 MB | Opens | A letter typed | The renderer, a frame |
    |---|---|---|---|
    | lines of 75 letters | 16 to 18 ms | 0.17 to 0.20 ms | 0.17 to 0.18 ms |
    | lines of 3,000 letters | 1.8 to 3.4 ms | 2.0 to 2.0 ms | 0.23 to 1.0 ms |
    | one line | 22 to 98 ms | 20 to 22 ms | 0.46 to 3.8 ms |

    With `wrap=true` each is as before. The rest of the last two rows is RT33.
  - The perf job on GitHub, red at `f10282e6`: a letter typed in a megabyte of
    code took 2.5 times the instructions (0.8 to 2.1 million), and opening it 12 %
    more. A line not laid out was guessed as wide as that many digits, too wide
    in most fonts, so each letter looked for the widest line up to eight times
    among 21,000. FIXED the same day: a guess adds up the font's own letters
    (`document/letter_widths.rs`), and the widest line may be a digit narrower
    before another is looked for. Down with 28,000 carets took 63 % more, as it
    looked at each letter of a long row: it halves its way there now
    (`DocumentRows::nearest`).
    Counted on GitHub at `eaddff66`, against before RT32: a letter typed 0.2 %
    more, Enter 22 % less, opening 0.6 % less, a letter in a megabyte of one line
    the same. Down with 28,000 carets stays 18 % more: more of that line's rows
    are in view.
  - NOT CHECKED: a phone.

- P3 · <span style='color:red'>TODO</span> · **RT33: A row of thousands of letters is laid out and walked whole.**
  Found 2026-12-22 with RT32. A line that does not fold is one row, and a very
  long one is rows of 4,000 letters (`document/pieces.rs`). A view of 45 such rows
  lays out 180,000 letters to show 6,000 of them, and the renderer looks at each
  to leave out those beside the view (`quad_is_outside`, `crates/gogo-wgpu`).
  USER SEES: a file of 1 MB in one line (JSON, a minified script) opens in 0.1 s
  instead of 0.02 s; each frame of its scroll costs 4 ms of the CPU; one typed
  letter in about 60 takes 0.09 s. Code with lines of a usual length costs what
  it did.
  PROPOSED by Claude 2026-12-22, not agreed: the renderer starts at the first
  letter in view and stops at the last, which a row's letters, sorted from left
  to right, allow. Later, if a person notices the open: shorter pieces, laid out
  only where they show.
  Check: the three rows of RT32's table again.
  DESIGN, confidence medium.

- P1 · <span style='color:lightgreen'>DONE</span> · **RT34: A box of carets puts some of them at the ends of their lines.**
  Found 2026-12-22 by another project, a note-taking app on this engine.
  USER SEES: Alt and a drag straight down three lines puts carets under each
  other, or, two points further right, at the ends of the lines. What is typed
  goes there.
  Why: `TextEdit::select_box` had VS Code's rule, which leaves out a line that
  ends before the box. VS Code counts in whole columns. Here the box's edges are
  where the mouse is, which is never right on a letter's edge.
  - SHIPPED 2026-12-23 (Claude): a row ends before the box when more than half a
    digit is between them (`TextRows::column_width`). A box that selects no letter
    has a caret in each row, in a short one at its end; else short rows have none.
  - The other project's cure moved the box's edges to the nearest letter. With
    tabs, short rows or letters of many widths it leaves rows without a caret.
    Counted over 200 straight drags, as rows without a caret / carets far from the
    mouse:

    | Text | Before | Their cure | Now |
    |---|---|---|---|
    | code, letters of one width | 0 / 121 | 0 / 0 | 0 / 0 |
    | with tabs | 29 / 121 | 132 / 0 | 0 / 0 |
    | letters of many widths | 123 / 37 | 167 / 0 | 0 / 0 |
    | with tabs too | 115 / 27 | 98 / 10 | 20 / 10 |

    The 20 and the 10 are drags right of where a line ends.

  Checks: `a_box_straight_down_is_a_column`,
  `a_box_leaves_out_the_rows_that_end_before_it` (`tests/document_edit/drags.rs`),
  `a_box_straight_down_over_letters_of_many_widths` (gogo-text).

- P1 · <span style='color:lightgreen'>DONE</span> · **RT35: A text that changes while the mouse drags stops the program.**
  Found 2026-12-22: the first by the project of RT34, the second by Claude.
  USER SEES: the program is gone.
  1. A box or an Alt drag, a key (Backspace) or code that changes the text while
     the button is down, and the mouse moves on. The drag kept places of the text
     as it was.
  2. Code selects a place (`select_places`), and the text becomes another one
     before the next frame, in a Document whose lines do not fold (since RT32).
  DECIDED 2026-12-22 (the user, "do drag while text edited per your suggestion"):
  an edit ends the drag. The carets stay where the edit left them until the next
  press.
  - SHIPPED 2026-12-23 (Claude): `TextEdit` keeps the drag itself and drops it at
    every edit, so no caller can hold an old place. Its presses are `press`,
    `press_added`, `press_box`, `press_extending` and `press_handle`, and one `drag`
    goes on from each. A place inside a letter shows at that letter's start.
  - Breaks for who calls `gogo-edit`: `AddedPress`, `drag_added` and `drag_to` are
    gone, `press_added` returns nothing, and `TextRows` needs `column_width`.
  Checks: `an_edit_ends_the_drag`, `a_place_code_selects_may_be_gone_at_the_next_frame`,
  `the_mouse_the_keys_and_code_in_any_order` (`tests/document_edit/drags.rs`).

- P2 · <span style='color:lightgreen'>DONE</span> · **RT36: Far down a long text the rows lie too close or too far apart, and each costs a count of all lines.**
  Found 2026-12-22 (Claude), while looking into a slow Page Down in 100 MB.
  USER SEES: rows of 19 points are 20 apart after about 880,000 lines, rows of 17
  are 16. With one line of more than 6,000 letters anywhere in the file, a page down
  costs 9 ms instead of 0.7.
  Why: an `Epx` is an `f32`, exact to 16.7 million. A line's number was counted from
  the text's first line for each row shown, as soon as one line was cut into
  pieces.
  - SHIPPED 2026-12-23 (Claude): places from the text's top are `FarEpx`, an `f64`
    (`document/tops.rs`). What is shown counts from the last whole million, so the
    renderer and the mouse have small numbers. The map of the text lists which lines
    are cut (`SourceMap::cut_parts`), and a number is a look into that list.
  Checks: `tests/document_edit/long_texts.rs`,
  `rows_are_as_far_apart_at_the_end_of_a_long_text` (`document/tops.rs`).

- P2 · <span style='color:lightgreen'>DONE</span> · **RT37: A letter in a text of 100 MB costs 11 ms.**
  Found 2026-12-22 (Claude).
  USER SEES: typing in a very large file lags, most on a slow PC.
  Why: each letter moved the second half of the text twice (in `TextEdit`, and in
  the letters the view keeps) and counted up where 700,000 lines start.
  - SHIPPED 2026-12-23 (Claude): the view's letters and lists have a gap where the
    last change was (`gap.rs`). A letter beside it moves nothing. What is after the
    gap moves by one number.
  - Timed (release, one PC, 1.4 million lines, letters of one width; ms):

    | | Before | After |
    |---|---|---|
    | open | 175 | 177 |
    | a letter | 11.1 | 4.2 |
    | Enter | 10.6 | 5 |
    | Page Down, `wrap=true` | 3.3 | 0.7 |
    | the wheel, `wrap=true` | 2.7 | 0.1 |
    | Page Down, one line of 10,000 letters in the file | 8.8 | 0.7 |
    | a letter by turns at the text's start and end | 21.5 | 20 |

    Taken at `56bf2a0f`; the open was not timed again after the fix below.
  - Counted on GitHub, instructions against before (`26202ad5`), for a megabyte: a
    letter typed 21 % less, Enter 54 % less. Opening code was 13 % more, as the
    path that moves a gap was compiled into what runs for each colored word. FIXED
    in `5593e0df` (`#[cold]`): 6 % more, and a letter in a megabyte of one line
    2.7 % more. The rest is the look for a gap at each word (`Blocks::push_run`),
    0 to 0.4 ms of 10 on one PC. Left for the next pass over speed.
  - The perf job is red at `5593e0df` for `color_code`, 0.7 % more: all of it in the
    system's `memcmp`, in code this did not change.
  The rest of a letter's time is RT38.
  Checks: the tests of `gap.rs` against plain lists, at random; the counts of
  `perf/expected_counts.txt`.

- P3 · <span style='color:red'>TODO</span> · **RT38: The text itself is one string, and the scroll offset counts to 16 million exactly.**
  Found 2026-12-23 (Claude), what RT36 and RT37 leave.
  USER SEES: a letter typed in 100 MB costs 4 ms, the first one after a jump
  30 ms. Past 880,000 lines the view scrolls in steps of 2 points; the rows are in
  place.
  Why: `TextEdit::text` hands out the whole text as one `&str`, so the text cannot
  have a gap. `Runtime::scroll_of` is an `Epx`.
  PROPOSED by Claude 2026-12-23, not agreed: leave both until a program shows such
  files. Storvald opens text of 8 MB at most, where a letter costs a tenth of that.
  Then: `text()` by range, as RT7 has it, and with it every caller of `source_of`.
  Check: RT37's table again.
  DESIGN, confidence medium.

## What is out there

Read on the web 2026-12-09 (crates.io, each project's own source and
change list). A row says what was read; nothing here was tried.

How others keep one styled paragraph. All but one keep a string and a
list of runs, which is RT2's form:

| Who | The form | A link | A widget in a line |
|---|---|---|---|
| Zed (gpui 0.3) | a string and `TextRun`s; a run holds its length, a whole font, a color, a background, an underline | a list of byte ranges and one handler that gets the range's number | no (its editor has inlays and blocks of its own) |
| egui 0.38 | `LayoutJob`: a string and sections of (byte range, format) | no | no |
| iced 0.14 | a list of `Span`s, each with its own string | a span's `link`, one handler | no |
| Floem | a string and a list of attributes, pushed to parley's builder | — | — |
| Masonry 0.5 (Xilem) | a string and ONE style; "we currently do not support inline rich text" | no | no |
| Slint 1.19 | `StyledText` with `@markdown("…")`, read by the compiler or at run time | yes | no |
| Makepad | `TextFlow`: runs and widgets drawn in one flow | yes | yes |
| Blitz 0.3 beta (Dioxus) | HTML's own tree, laid out with parley's boxes in a line | yes | yes; the fullest example of parley's `InlineBox` in use |
| parley itself | `attributed_text` in its repository (a text and ranges with attributes), not published | — | — |

Text libraries:

| Crate | State | For this file |
|---|---|---|
| parley 0.14.0 | the newest; runs, boxes in a line (a U+FFFC the caller writes), boxes that text flows around (the caller places them), an editor for one plain text | the engine's library already; nothing newer to move to |
| cosmic-text 0.19.0 | lays out only the lines in view of a long text; no box in a line found in its source | not proposed: a second text library for one feature the engine has since 2026-12-09 |
| harfrust 0.16.2 | the shaper under parley and cosmic-text; `rustybuzz` is archived and points to it | nothing to do |

A long text:

| Crate | State | For this file |
|---|---|---|
| ropey 1.6.1 (2.0 in beta since 2025) | a rope of text; 1.x counts in letters, 2.0 in bytes; keeps line counts | text only |
| crop 0.4.3 | a rope of text, counts in bytes, keeps line counts | text only |
| jumprope 1.1.2 | a rope of text, no lines | no |
| lapce-xi-rope 0.4.0 | xi's rope kept alive by Lapce; has spans that follow edits | the one rope with runs; one project uses it |
| gpui_sum_tree 0.3.0 | Zed's tree, Apache-2.0, alone on crates.io; needs `heapless` and `rayon` | RT7's open point 9 |
| piece tables (`piece-tree`, `qem`, others) | each with tens of downloads | not to build on |
| loro 1.20, yrs 0.28 | text with marks for two people editing at once | not needed |

Markdown: `pulldown-cmark` 0.13.6 (88 million downloads in 90 days),
`comrak` 1.4.0 (builds a tree), `mdstream` 0.4.0 (pieces of a reply).

Translation: `fluent-bundle` 0.16.0 (reads its files at run time; no
part-of-a-sentence form in Rust), `icu_plurals` 2.4.0 (count rules),
`mf2` 3.0.0 (Unicode's message format of 2025, with parts of a
sentence; young), `rust-i18n` 4.2.4 (`%{name}`, no counts).

What stands out:
- Everybody keeps a paragraph as a string and runs. Nobody keeps a
  tree but the HTML one.
- Only two put a widget into a line (Makepad, Blitz). parley has the
  box for it since 0.13.
- No library lays out by paragraph or edits a rich text. That part is
  ours to build whatever is picked.
- Nothing adopted opens a gigabyte file without reading it whole.

## Verified clean

Read 2026-12-09 and found to fit, so nobody reads them again for this:

- parley 0.14 takes runs with their own font, size and weight
  (`RangedBuilder::push`, `StyleRunBuilder::push_style_run`), boxes in
  a line (`push_inline_box`), and breaks the lines of a built lay-out
  again at another width. No second text library is needed for RT2,
  RT4 and RT6.
- parley's color type is the caller's (`Brush`); the engine uses none
  (`Layout<()>`), so a color already stays out of a kept lay-out.
- The docs tests read five named files (`README.md`, `gogo-spec.md`,
  `REFERENCE.md`, `COOKBOOK.md`, `gogo-errors.md`); the sketches in
  this file are not compiled.
