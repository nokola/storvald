//! News and asks of a session with tests as JSON, one a line: for a program
//! that runs Rinko, in whatever language.

use serde_json::{Value, json};

use super::{Ask, Failure, News, Outcome, ShownTest, Summary};
use crate::talk::{of_mistake, of_panic, set_text_of};

/// `{"runs":{"tests":[4,17]}}`: one object with one key.
pub fn line_of(news: &News) -> String {
    let value: Value = match news {
        News::Step(step) => json!({ "step": step }),
        News::Tests(tests) => json!({ "tests": tests.iter().map(of_test).collect::<Vec<Value>>() }),
        News::Mistakes { mistakes, is_held } => json!({ "mistakes": { "is_held": is_held, "all": mistakes.iter().map(of_mistake).collect::<Vec<Value>>() } }),
        News::Runs { tests } => json!({ "runs": { "tests": tests } }),
        News::Tested { test, outcome: Outcome::Passed, seconds } => json!({ "tested": { "test": test, "has_passed": true, "seconds": seconds } }),
        News::Tested { test, outcome: Outcome::Failed(Failure { why, panic, printed }), seconds } => {
            json!({ "tested": { "test": test, "has_passed": false, "seconds": seconds, "why": why, "panic": panic.as_ref().map(of_panic), "printed": printed } })
        }
        News::Ran(summary) => json!({ "ran": of_summary(summary) }),
        News::Failed(why) => json!({ "failed": why }),
    };
    value.to_string()
}

fn of_test(test: &ShownTest) -> Value {
    let ShownTest { program, name, place, ignored } = test;
    let (file, line) = place.as_ref().map_or((None, None), |(file, line)| (Some(file.display().to_string()), Some(line)));
    json!({ "program": program, "name": name, "file": file, "line": line, "ignored": ignored })
}

fn of_summary(summary: &Summary) -> Value {
    let Summary { passed, failed, still_failing, broken, ignored, left_alone, made_seconds, ran_seconds } = summary;
    json!({ "passed": passed, "failed": failed, "still_failing": still_failing, "broken": broken, "ignored": ignored, "left_alone": left_alone, "made_seconds": made_seconds, "ran_seconds": ran_seconds })
}

/// `{"set_text":{"file":"src/main.rs","text":"…"}}`, `{"run":{"tests":[4]}}`,
/// `"run_all"`, `"stop"` or `"quit"`. `None`: the line says nothing Rinko
/// knows.
pub fn ask_of(line: &str) -> Option<Ask> {
    let value: Value = serde_json::from_str(line).ok()?;
    match value.as_str() {
        Some("run_all") => return Some(Ask::RunAll),
        Some("stop") => return Some(Ask::Stop),
        Some("quit") => return Some(Ask::Quit),
        _ => {}
    }
    if let Some((file, text)) = set_text_of(&value) {
        return Some(Ask::SetText { file, text });
    }
    let tests = value.get("run")?["tests"].as_array()?.iter().map(|test| Some(test.as_u64()? as usize)).collect::<Option<Vec<usize>>>()?;
    Some(Ask::Run { tests })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_ask_comes_back_from_its_line() {
        assert_eq!(ask_of(r#"{"run":{"tests":[4,17]}}"#), Some(Ask::Run { tests: vec![4, 17] }));
        assert_eq!(ask_of(r#"{"set_text":{"file":"src/main.rs","text":""}}"#), Some(Ask::SetText { file: "src/main.rs".into(), text: String::new() }));
        assert_eq!((ask_of("\"run_all\""), ask_of("\"dance\""), ask_of("{\"run\":7}")), (Some(Ask::RunAll), None, None));
    }

    #[test]
    fn a_failure_is_one_line() {
        let failure = Failure { why: None, panic: None, printed: "a\nb".into() };
        let line: String = line_of(&News::Tested { test: 4, outcome: Outcome::Failed(failure), seconds: 0.5 });
        assert_eq!(line, r#"{"tested":{"has_passed":false,"panic":null,"printed":"a\nb","seconds":0.5,"test":4,"why":null}}"#);
    }
}
