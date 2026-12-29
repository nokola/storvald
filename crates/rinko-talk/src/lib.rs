#![doc = include_str!("../README.md")]
//!
//! A crate of its own, so that both sides have one definition, and the one that
//! runs Rinko needs nothing else of it to be built.

use std::path::{Path, PathBuf};

use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};

pub mod run;
pub mod test;

/// The step that can take minutes.
pub const BUILDS_THE_CRATES: &str = "building the crates your app uses";
/// Meanwhile the program shows each change, but for what a build script makes of
/// it.
pub const BUILDS_SCRIPTS: &str = "running your app's build scripts again";
/// `News::ChangesWait` says this when an edit may have to do with a crate that
/// was not read, because the program did not go by it.
pub const READS_LEFT_OUT: &str = "reading more of the crates your app uses";

/// `{"changed":{"functions":1,"milliseconds":3.2}}`: one object with one key.
pub fn line_of(said: &impl Serialize) -> String {
    serde_json::to_string(said).expect("texts, numbers and lists")
}

/// `None`: the line says nothing that is known here.
pub fn of_line<T: DeserializeOwned>(line: &str) -> Option<T> {
    serde_json::from_str(line).ok()
}

/// Something in the source that keeps a change, or a part of it, from
/// running, or that can end the program.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Mistake {
    pub file: PathBuf,
    /// Both count from 1. 0: it is of no line.
    pub line: u32,
    pub column: u32,
    pub text: String,
    /// The function it is in, by its full name.
    pub function: Option<String>,
    pub kind: MistakeKind,
}

/// What becomes of the code that a mistake is in.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum MistakeKind {
    /// It does not compile, and waits.
    Waits,
    /// It compiles, and Rinko can't run it.
    Limit,
    /// It runs, up to a value that it has no code for.
    Runs,
}

impl Mistake {
    /// Of a file as a whole.
    pub fn of_file(file: &Path, text: String) -> Mistake {
        Mistake { file: file.to_path_buf(), line: 1, column: 1, text, function: None, kind: MistakeKind::Waits }
    }

    /// Where it is and what it says: two with the same are one.
    pub fn place(&self) -> (&Path, u32, u32, &str) {
        (&self.file, self.line, self.column, &self.text)
    }
}

/// What a panic in live code said.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Panic {
    pub message: String,
    pub file: PathBuf,
    pub line: u32,
    /// Live functions that were running, innermost first.
    pub calls: Vec<Call>,
}

/// A function that was running, and the line it was at.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Call {
    pub name: String,
    pub file: PathBuf,
    pub line: u32,
}
