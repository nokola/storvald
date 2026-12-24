//! A session's news and asks as JSON, one a line: for a program that runs
//! Rinko, in whatever language.

use std::path::PathBuf;

use rinko_player::message::Panic;
use serde_json::{Value, json};

use crate::project::Mistake;
use crate::session::{Ask, News};

/// `{"changed":{"functions":1,"milliseconds":3.2}}`: one object with one key.
pub fn line_of(news: &News) -> String {
    let value: Value = match news {
        News::Step(step) => json!({ "step": step }),
        News::Started { seconds } => json!({ "started": { "seconds": seconds } }),
        News::ChangesWait(step) => json!({ "changes_wait": step }),
        News::Changed { functions, milliseconds } => json!({ "changed": { "functions": functions, "milliseconds": milliseconds } }),
        News::StartsAgain { changed, why } => json!({ "starts_again": { "changed": changed, "why": why } }),
        News::Mistakes { mistakes, is_held } => json!({ "mistakes": { "is_held": is_held, "all": mistakes.iter().map(of_mistake).collect::<Vec<Value>>() } }),
        News::Printed { line, is_error } => json!({ "printed": { "line": line, "is_error": is_error } }),
        News::Panicked(panic) => json!({ "panicked": of_panic(panic) }),
        News::Ended { code } => json!({ "ended": { "code": code } }),
        News::Failed(why) => json!({ "failed": why }),
    };
    value.to_string()
}

pub fn of_mistake(mistake: &Mistake) -> Value {
    let Mistake { file, line, column, text, function, is_limit } = mistake;
    json!({ "file": file.display().to_string(), "line": line, "column": column, "text": text, "function": function, "is_limit": is_limit })
}

pub fn of_panic(panic: &Panic) -> Value {
    let calls: Vec<Value> = panic.calls.iter().map(|(name, file, line)| json!({ "name": name, "file": file, "line": line })).collect();
    json!({ "message": panic.message, "file": panic.file, "line": panic.line, "calls": calls })
}

/// `{"set_text":{"file":"src/main.rs","text":"…"}}`,
/// `{"forget_text":{"file":"src/main.rs"}}`, `"start_again"`, `"stop"` or
/// `"quit"`. `None`: the line says nothing Rinko knows.
pub fn ask_of(line: &str) -> Option<Ask> {
    let value: Value = serde_json::from_str(line).ok()?;
    match value.as_str() {
        Some("start_again") => return Some(Ask::StartAgain),
        Some("stop") => return Some(Ask::Stop),
        Some("quit") => return Some(Ask::Quit),
        _ => {}
    }
    if let Some(forget) = value.get("forget_text") {
        return Some(Ask::ForgetText { file: forget["file"].as_str()?.into() });
    }
    let (file, text) = set_text_of(&value)?;
    Some(Ask::SetText { file, text })
}

/// The file and the text of `{"set_text":{"file":"src/main.rs","text":"…"}}`.
pub fn set_text_of(value: &Value) -> Option<(PathBuf, String)> {
    let set: &Value = value.get("set_text")?;
    Some((set["file"].as_str()?.into(), set["text"].as_str()?.to_string()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_ask_comes_back_from_its_line() {
        assert_eq!(ask_of(r#"{"set_text":{"file":"src/main.rs","text":"fn main() {}\n"}}"#), Some(Ask::SetText { file: "src/main.rs".into(), text: "fn main() {}\n".into() }));
        assert_eq!(ask_of(r#"{"forget_text":{"file":"ui/home.gogo"}}"#), Some(Ask::ForgetText { file: "ui/home.gogo".into() }));
        assert_eq!((ask_of("\"stop\""), ask_of("\"dance\""), ask_of("{")), (Some(Ask::Stop), None, None));
    }

    #[test]
    fn news_is_one_line() {
        let line: String = line_of(&News::Printed { line: "a\nb".into(), is_error: false });
        assert_eq!(line, r#"{"printed":{"is_error":false,"line":"a\nb"}}"#);
    }
}
