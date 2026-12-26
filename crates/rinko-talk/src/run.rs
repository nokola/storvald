//! `rinko run --talk`: a project's program that runs live.
//!
//! With `--no-reload` it runs as cargo built it: no change is told of,
//! `Ask::StartAgain` builds it again, and `Ask::Stop` ends it.

use std::path::PathBuf;

use serde::{Deserialize, Serialize};

use crate::{Mistake, Panic};

/// What a session says.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum News {
    /// What opening the project is at: "reading your app's source".
    Step(String),
    /// A line cargo wrote on the way: `Compiling serde v1.0.228`.
    CargoSays(String),
    /// So many of the steps of the cargo that builds are done.
    Builds { done: u32, of: u32 },
    /// The program runs.
    Started { seconds: f32 },
    /// The program runs, and does not show every change yet, because the
    /// project is read or its crates are built: what that is at. `None`: it is
    /// done.
    ChangesWait(Option<String>),
    /// These crates of the project were compiled, and their source changed. They
    /// go live, and the program starts again for that once: the next change in
    /// them shows as fast as any other.
    GoesLive(Vec<String>),
    /// Whether the program has not put in what was sent to it a while ago: it
    /// stands still. `false`: it has, after that.
    IsBehind(bool),
    /// The running program has new code.
    Changed { functions: usize, milliseconds: f32 },
    /// What the running program can't show of the changes since its start, by
    /// names in the source: `main`, `Game::new`. It ran that code already, or a
    /// thread is still in the old one. Told when it changes: none when the program
    /// starts again, and fewer when the thread leaves that code.
    ShowsAtNextStart(Vec<String>),
    /// The program starts again, because an edit changed these types and it
    /// can't keep its values of them. `why`: names in backticks, no full stop.
    StartsAgain { changed: Vec<String>, why: String },
    /// All mistakes there are now. None: the last ones are gone. `is_held`:
    /// the program runs on as it was until they are. What `Failed` said before
    /// is over; what is still wrong is said again after it.
    Mistakes {
        #[serde(rename = "all")]
        mistakes: Vec<Mistake>,
        is_held: bool,
    },
    /// A line the program printed.
    Printed { line: String, is_error: bool },
    Panicked(Panic),
    /// The program is over, and all that it printed is told. `None`: it panicked,
    /// crashed or was ended.
    Ended { code: Option<i32> },
    /// Something went wrong that is no mistake in the source.
    Failed(String),
    /// What panicked inside Rinko, and where: for a log. A person reads what it
    /// means for them in `Mistakes`, `StartsAgain` or `Failed`.
    Fault(String),
    /// To `Ask::Question`, one for each.
    Answered(Answer),
    /// The program runs, and hears and says nothing any more.
    LostConnection,
}

/// What the program answered.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Answer {
    /// As the question had it.
    pub number: u32,
    pub text: String,
    /// `false`: it has no answer, or ended before it had one.
    pub is_done: bool,
}

/// What a session can be told.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Ask {
    /// An editor's text of a file, saved or not.
    SetText { file: PathBuf, text: String },
    /// A file says what is on the disk again: the text of `SetText` was saved, or
    /// given up.
    ForgetText { file: PathBuf },
    /// Asks the program that runs.
    #[serde(rename = "ask")]
    Question(Question),
    /// Starts the program anew, with everything it holds forgotten.
    StartAgain,
    /// Ends a function that runs too long.
    Stop,
    /// Ends the program and the session.
    Quit,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Question {
    /// For whoever asks: the answer has it again.
    pub number: u32,
    /// As after `rinko ask`: `at 120,300`.
    pub words: Vec<String>,
    /// What a file in `words` and in the answer goes by.
    pub folder: String,
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{line_of, of_line};

    /// Red when a line is another than the one that programs in other languages
    /// read and write.
    #[test]
    fn a_line_is_one_object_with_one_key() {
        assert_eq!(line_of(&News::Printed { line: "a\nb".into(), is_error: false }), r#"{"printed":{"line":"a\nb","is_error":false}}"#);
        assert_eq!(line_of(&News::Changed { functions: 1, milliseconds: 3.2 }), r#"{"changed":{"functions":1,"milliseconds":3.2}}"#);
        assert_eq!(line_of(&News::ShowsAtNextStart(vec!["main".into()])), r#"{"shows_at_next_start":["main"]}"#);
        assert_eq!(of_line(r#"{"set_text":{"file":"src/main.rs","text":"fn main() {}\n"}}"#), Some(Ask::SetText { file: "src/main.rs".into(), text: "fn main() {}\n".into() }));
        let question = Question { number: 7, words: vec!["at".to_string(), "120,300".to_string()], folder: "/moon".to_string() };
        assert_eq!(of_line(r#"{"ask":{"number":7,"words":["at","120,300"],"folder":"/moon"}}"#), Some(Ask::Question(question)));
        assert_eq!((of_line("\"stop\""), of_line::<Ask>("\"dance\""), of_line::<Ask>("{")), (Some(Ask::Stop), None, None));
    }
}
