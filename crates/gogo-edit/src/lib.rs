#![doc = include_str!("../README.md")]

mod brackets;
mod caret;
mod changes;
mod colors;
mod commands;
mod edit;
mod indent;
mod language;
pub mod languages;
mod letters;
mod lines;
mod matches;
mod moves;
mod rows;
mod typing;

pub use caret::Caret;
pub use changes::{ChangedPlace, Changes, SourceByte};
pub use colors::{CodeWord, EachWord, LineState, OtherLanguage};
pub use commands::EditCommand;
pub use edit::{EditError, TextEdit};
pub use indent::Indent;
pub use matches::find_any_case;
pub use letters::{letter_start, letters, word_around};
pub use language::{Annotation, Language, Pair, Quote, Scan};
pub use moves::{AddedPress, Move, SelectBy};
pub use rows::{MonospaceRows, RowPlace, TextRows};
pub use typing::Copied;
