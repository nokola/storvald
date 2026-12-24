//! A session's news and asks as JSON, one a line: for a program that runs
//! Rinko, in whatever language.

use serde_json::{Value, json};

use rinko_player::Asked;

use super::{Ask, News};
use crate::talk::{of_mistakes, of_panic, set_text_of};

/// `{"changed":{"functions":1,"milliseconds":3.2}}`: one object with one key.
pub fn line_of(news: &News) -> String {
    let value: Value = match news {
        News::Step(step) => json!({ "step": step }),
        News::CargoSays(line) => json!({ "cargo_says": line }),
        News::Builds { done, of } => json!({ "builds": { "done": done, "of": of } }),
        News::Started { seconds } => json!({ "started": { "seconds": seconds } }),
        News::ChangesWait(step) => json!({ "changes_wait": step }),
        News::IsBehind(is_behind) => json!({ "is_behind": is_behind }),
        News::Changed { functions, milliseconds } => json!({ "changed": { "functions": functions, "milliseconds": milliseconds } }),
        News::StartsAgain { changed, why } => json!({ "starts_again": { "changed": changed, "why": why } }),
        News::Mistakes { mistakes, is_held } => json!({ "mistakes": of_mistakes(mistakes, *is_held) }),
        News::Printed { line, is_error } => json!({ "printed": { "line": line, "is_error": is_error } }),
        News::Panicked(panic) => json!({ "panicked": of_panic(panic) }),
        News::Ended { code } => json!({ "ended": { "code": code } }),
        News::Failed(why) => json!({ "failed": why }),
        News::Answered { number, text, is_done } => json!({ "answered": { "number": number, "text": text, "is_done": is_done } }),
        // For whoever has a button that says `start_again`.
        News::LostConnection => json!({ "failed": "Rinko lost the connection to your app. Press Start again." }),
    };
    value.to_string()
}

/// `{"set_text":{"file":"src/main.rs","text":"…"}}`,
/// `{"forget_text":{"file":"src/main.rs"}}`,
/// `{"ask":{"number":1,"words":["at","120,300"],"folder":"d:/moon"}}` (words of
/// `rinko ask` that go to the program), `"start_again"`, `"stop"` or `"quit"`.
/// `None`: the line says nothing Rinko knows.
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
    if let Some(ask) = value.get("ask") {
        let words: Option<Vec<String>> = ask["words"].as_array()?.iter().map(|word| Some(word.as_str()?.to_string())).collect();
        return Some(Ask::Question(Asked { number: ask["number"].as_u64()? as u32, words: words?, folder: ask["folder"].as_str()?.to_string() }));
    }
    let (file, text) = set_text_of(&value)?;
    Some(Ask::SetText { file, text })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_ask_comes_back_from_its_line() {
        assert_eq!(ask_of(r#"{"set_text":{"file":"src/main.rs","text":"fn main() {}\n"}}"#), Some(Ask::SetText { file: "src/main.rs".into(), text: "fn main() {}\n".into() }));
        assert_eq!(ask_of(r#"{"forget_text":{"file":"ui/home.gogo"}}"#), Some(Ask::ForgetText { file: "ui/home.gogo".into() }));
        let question = Asked { number: 7, words: vec!["at".to_string(), "120,300".to_string()], folder: "/moon".to_string() };
        assert_eq!(ask_of(r#"{"ask":{"number":7,"words":["at","120,300"],"folder":"/moon"}}"#), Some(Ask::Question(question)));
        assert_eq!((ask_of("\"stop\""), ask_of("\"dance\""), ask_of("{")), (Some(Ask::Stop), None, None));
    }

    #[test]
    fn news_is_one_line() {
        let line: String = line_of(&News::Printed { line: "a\nb".into(), is_error: false });
        assert_eq!(line, r#"{"printed":{"is_error":false,"line":"a\nb"}}"#);
    }
}
