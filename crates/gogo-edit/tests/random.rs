//! Random keys on random texts, checked against a plain `String`.
//!
//! Needed beside the written cases: those check what someone thought of.
//! Here whatever is pressed, the changes handed out rebuild the text, each
//! caret stands between two letters, and undo goes back to the start.

use gogo_edit::{Caret, Copied, EditCommand, Indent, Language, MonospaceRows, Move, Pair, Quote, RowPlace, SelectBy, SourceByte, TextEdit};
use std::ops::Range;

/// Random numbers that are the same each run (xorshift), so a failure
/// comes again.
struct Random(u64);

impl Random {
    fn below(&mut self, end: usize) -> usize {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        (self.0 % end as u64) as usize
    }

    fn one<T: Copy>(&mut self, of: &[T]) -> T {
        of[self.below(of.len())]
    }
}

/// Letters that go wrong: pairs, line ends of both kinds, letters of many
/// bytes, letters made of many.
const LETTERS: &[&str] = &["a", "b", "word", " ", "  ", "    ", "\t", "\n", "\n", "\r\n", "(", ")", "{", "}", "[", "]", "\"", "'", "\\", "//", "/*", "*/", ".", ",", ":", "é", "e\u{301}", "中", "👨‍👩🏽‍👧‍👦", "🇧🇬", "👍🏽", "ü", "Ü"];

const MOVES: &[Move] = &[Move::Left, Move::Right, Move::WordLeft, Move::WordRight, Move::Up, Move::Down, Move::PageUp, Move::PageDown, Move::RowStart, Move::RowEnd, Move::TextStart, Move::TextEnd];

const COMMANDS: &[EditCommand] = &[
    EditCommand::NewLine,
    EditCommand::NewLineUnder,
    EditCommand::NewLineOver,
    EditCommand::Tab,
    EditCommand::IndentLines,
    EditCommand::OutdentLines,
    EditCommand::UndoCaret,
    EditCommand::MoveLinesUp,
    EditCommand::MoveLinesDown,
    EditCommand::CopyLinesUp,
    EditCommand::CopyLinesDown,
    EditCommand::DeleteLines,
    EditCommand::SelectLines,
    EditCommand::SelectAll,
    EditCommand::AddCaretUp,
    EditCommand::AddCaretDown,
    EditCommand::AddNextMatch,
    EditCommand::SelectAllMatches,
    EditCommand::OneCaret,
    EditCommand::ToggleComment,
    EditCommand::JumpToBracket,
];

static CODE: Language = Language {
    name: "code",
    line_comments: &["//"],
    block_comment: Some(("/*", "*/")),
    quotes: &[Quote::new("\""), Quote::new("'")],
    closing_pairs: &[Pair::new("(", ")"), Pair::new("{", "}"), Pair::new("[", "]"), Pair::in_code("\"", "\""), Pair::in_code("'", "'")],
    surrounding_pairs: &[Pair::new("(", ")"), Pair::new("\"", "\"")],
    deeper_after: ":",
    ..Language::PLAIN
};

static BLOCK: Language = Language { name: "block", block_comment: Some(("<!--", "-->")), ..Language::PLAIN };

fn text(random: &mut Random, most: usize) -> String {
    (0..random.below(most + 1)).map(|_| random.one(LETTERS)).collect()
}

fn place(random: &mut Random, text: &str) -> SourceByte {
    SourceByte(random.below(text.len() + 3))
}

/// What was pressed so far; told when a check, or the crate, panics.
struct Done(Vec<String>);

impl Drop for Done {
    fn drop(&mut self) {
        if std::thread::panicking() {
            println!("after {:#?}", self.0);
        }
    }
}

/// Each caret stands between two letters, and no two overlap.
fn assert_carets(edit: &TextEdit) {
    let carets: &[Caret] = edit.carets();
    assert!(!carets.is_empty());
    for caret in carets {
        for at in [caret.anchor(), caret.head()] {
            let mut other = TextEdit::new(edit.text().to_string());
            other.set_carets([Caret::at(at)]);
            assert_eq!(other.main_caret().head(), at, "a caret inside a letter of {:?}", edit.text());
        }
    }
    for pair in carets.windows(2) {
        assert!(pair[0].range().end <= pair[1].range().start, "{carets:?} overlap");
    }
}

/// One random thing a person does; returns what it was, for the message.
fn press(random: &mut Random, edit: &mut TextEdit, rows: &mut MonospaceRows, copied: &mut Copied) -> String {
    let at = |random: &mut Random, edit: &TextEdit| RowPlace { at: place(random, edit.text()), is_row_end: random.below(8) == 0 };
    match random.below(21) {
        0..6 => {
            let typed: String = text(random, 3);
            edit.type_text(&typed);
            format!("type {typed:?}")
        }
        6..9 => {
            let to: Move = random.one(MOVES);
            let command = if random.below(2) == 0 { EditCommand::Move(to) } else { EditCommand::Select(to) };
            edit.run(command, rows);
            format!("{command:?}")
        }
        9..11 => {
            let command = EditCommand::Delete(random.one(MOVES));
            edit.run(command, rows);
            format!("{command:?}")
        }
        11..15 => {
            let command = random.one(COMMANDS);
            edit.run(command, rows);
            format!("{command:?}")
        }
        15 => {
            let (from, by, is_adding) = (at(random, edit), random.one(&[SelectBy::Letter, SelectBy::Letter, SelectBy::Word, SelectBy::Line]), random.below(2) == 0);
            edit.press(from, by, is_adding);
            if random.below(2) == 0 {
                let to = at(random, edit);
                edit.drag(to, 0.0, rows);
                return format!("press {from:?} {by:?} {is_adding}, drag to {to:?}");
            }
            format!("press {from:?} {by:?} {is_adding}")
        }
        16 => {
            let (from, to) = (at(random, edit), at(random, edit));
            let snapped = |edit: &mut TextEdit, place: RowPlace| {
                edit.press(place, SelectBy::Letter, false);
                RowPlace::new(edit.main_caret().head())
            };
            let (from, to) = (snapped(edit, from), snapped(edit, to));
            edit.select_box(from, random.below(9) as f32, to, random.below(9) as f32, rows);
            format!("box {from:?} {to:?}")
        }
        20 => {
            let (from, to, back) = (at(random, edit), at(random, edit), at(random, edit));
            if random.below(2) == 0 {
                edit.press_added(from, random.below(9) as f32);
            } else {
                edit.press_box(from, random.below(9) as f32, rows);
            }
            edit.drag(to, random.below(9) as f32, rows);
            if random.below(3) == 0 {
                let carets_before: Vec<Caret> = {
                    edit.type_text("é");
                    edit.carets().to_vec()
                };
                edit.drag(at(random, edit), random.below(9) as f32, rows);
                assert_eq!(edit.carets(), carets_before, "an edit ends the drag");
            } else {
                edit.drag(back, random.below(9) as f32, rows);
            }
            format!("Alt from {from:?} to {to:?}, {back:?}")
        }
        17 => {
            *copied = if random.below(2) == 0 { edit.cut() } else { edit.copied() };
            format!("copied {copied:?}")
        }
        18 => {
            let pasted: String = if random.below(2) == 0 { copied.text.clone() } else { text(random, 5) };
            edit.paste(&pasted, Some(copied));
            format!("paste {pasted:?}")
        }
        _ => {
            let composing: String = ["か", "かん", "漢字", ""][random.below(4)].to_string();
            edit.compose(&composing);
            if random.below(2) == 0 {
                edit.end_compose(&composing);
            }
            format!("compose {composing:?}")
        }
    }
}

#[test]
fn random_keys_keep_the_text_the_carets_and_undo_right() {
    for seed in 1..=3000u64 {
        let mut random = Random(seed.wrapping_mul(0x9E37_79B9_7F4A_7C15));
        let first: String = text(&mut random, 30);
        let mut edit = TextEdit::new(first.clone());
        edit.set_language(random.one(&[&CODE, &CODE, &BLOCK, &Language::PLAIN]));
        edit.set_indent(Indent { width: 1 + random.below(8), is_tabs: random.below(3) == 0 });
        let mut rows = MonospaceRows { tab_width: edit.indent().width, columns: (random.below(2) == 0).then(|| 1 + random.below(12)), rows_in_view: 3 };
        let mut copied = Copied::default();
        let mut shadow: String = first.clone();
        let mut done = Done(vec![format!("seed {seed}, {first:?}")]);
        for _ in 0..30 {
            match random.below(12) {
                0 => {
                    edit.undo();
                    done.0.push("undo".into());
                }
                1 => {
                    edit.redo();
                    done.0.push("redo".into());
                }
                _ => {
                    let what: String = press(&mut random, &mut edit, &mut rows, &mut copied);
                    done.0.push(what);
                }
            }
            assert_carets(&edit);
            // Read now and then, so a list is of many edits too.
            if random.below(3) == 0 {
                edit.take_changes().apply(&mut shadow);
                assert_eq!(shadow, edit.text(), "the changes");
            }
        }
        edit.take_changes().apply(&mut shadow);
        assert_eq!(shadow, edit.text(), "the changes");
        // What an undo among the keys left to do again comes first.
        while edit.redo() {}
        let last: String = edit.text().to_string();
        while edit.undo() {}
        assert_eq!(edit.text(), first, "undone");
        assert!(!edit.is_changed(), "undone to the start");
        while edit.redo() {}
        assert_eq!(edit.text(), last, "redone");
    }
}

#[test]
fn random_edits_from_code_are_as_a_plain_strings() {
    for seed in 1..=3000u64 {
        let mut random = Random(seed.wrapping_mul(0xD1B5_4A32_D192_ED03));
        let mut edit = TextEdit::new(text(&mut random, 30));
        let mut plain: String = edit.text().to_string();
        let before: String = plain.clone();
        for _ in 0..8 {
            // Places between letters, in order, two ends each.
            let mut places: Vec<usize> = (0..2 * random.below(4)).map(|_| random.below(plain.len() + 1)).collect();
            places.iter_mut().for_each(|at| *at = plain.floor_char_boundary(*at));
            places.sort();
            let edits: Vec<(Range<usize>, String)> = places.chunks(2).map(|pair| (pair[0]..pair[1], text(&mut random, 2))).collect();
            edit.edit(edits.iter().map(|(at, new)| (SourceByte(at.start)..SourceByte(at.end), new.as_str()))).unwrap();
            for (at, new) in edits.iter().rev() {
                plain.replace_range(at.clone(), new);
            }
            assert_eq!(edit.text(), plain, "seed {seed}: {edits:?}");
        }
        let mut shadow: String = before;
        edit.take_changes().apply(&mut shadow);
        assert_eq!(shadow, plain, "seed {seed}");
    }
}
