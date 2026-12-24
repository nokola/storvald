//! What a session of `rinko run` and one of `rinko test` both say and hear as
//! JSON.

use std::path::PathBuf;

use rinko_player::message::Panic;
use serde_json::{Value, json};

use crate::project::{Mistake, MistakeKind};

/// All mistakes there are now.
pub fn of_mistakes(mistakes: &[Mistake], is_held: bool) -> Value {
    json!({ "is_held": is_held, "all": mistakes.iter().map(of_mistake).collect::<Vec<Value>>() })
}

fn of_mistake(mistake: &Mistake) -> Value {
    let Mistake { file, line, column, text, function, kind } = mistake;
    json!({ "file": file.display().to_string(), "line": line, "column": column, "text": text, "function": function, "is_limit": *kind == MistakeKind::Limit })
}

pub fn of_panic(panic: &Panic) -> Value {
    let calls: Vec<Value> = panic.calls.iter().map(|(name, file, line)| json!({ "name": name, "file": file, "line": line })).collect();
    json!({ "message": panic.message, "file": panic.file, "line": panic.line, "calls": calls })
}

/// The file and the text of `{"set_text":{"file":"src/main.rs","text":"…"}}`.
pub fn set_text_of(value: &Value) -> Option<(PathBuf, String)> {
    let set: &Value = value.get("set_text")?;
    Some((set["file"].as_str()?.into(), set["text"].as_str()?.to_string()))
}
