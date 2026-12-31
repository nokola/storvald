//! What a chat says, as Markdown for its one growing `Document`
//! (docs/todo-claude.md/CL27): the person's words as a quote, the agent's as
//! they are, and a line for each tool it used, with a link to its file and
//! the lines an edit changed.

use std::path::Path;

use serde_json::Value;

use crate::agent::{Answerer, Asked, DENIED, Task, ToolCall, ToolEnd};
use crate::claude_code::is_in_project;

/// How many lines of a change a chat shows, and of what a command wrote.
const CHANGE_LINES: usize = 60;
const OUTPUT_LINES: usize = 12;

/// How many letters of a line it shows: one line of a packed file can be
/// longer than the whole chat.
const LINE_LETTERS: usize = 400;

/// `text` with the letters Markdown takes for marks made plain.
pub fn plain(text: &str) -> String {
    let mut out: String = String::with_capacity(text.len());
    for letter in text.chars() {
        if matches!(letter, '\\' | '`' | '*' | '_' | '[' | ']' | '<' | '>' | '#' | '~' | '|' | '$' | '&') {
            out.push('\\');
        }
        out.push(letter);
    }
    out
}

/// The longest run of backticks in `text`.
fn ticks_in(text: &str) -> usize {
    let mut longest: usize = 0;
    let mut run: usize = 0;
    for letter in text.chars() {
        run = if letter == '`' { run + 1 } else { 0 };
        longest = longest.max(run);
    }
    longest
}

/// `lines` as a block of code tagged `tag`. Backticks inside close nothing:
/// the block's own marks are longer.
fn block(tag: &str, lines: &str) -> String {
    let marks: String = "`".repeat(ticks_in(lines).max(2) + 1);
    format!("{marks}{tag}\n{lines}\n{marks}")
}

/// `text`, what a tool did in Markdown (`used`), as an item of a list: what
/// comes after its first empty line belongs to the item, so what a command said
/// stands under the command.
///
/// Gotcha: lines before that are items of their own: each question Claude
/// asked with its answer (`asked_and_answered`).
pub fn in_item(text: &str) -> String {
    let (does, said): (&str, &str) = text.split_once("\n\n").unwrap_or((text, ""));
    let mut item: String = format!("- {does}");
    if said.is_empty() {
        return item;
    }
    item.push('\n');
    for line in said.lines() {
        item.push('\n');
        if !line.is_empty() {
            item.push_str("  ");
        }
        item.push_str(line);
    }
    item
}

/// `text` on one line as code.
fn code(text: &str) -> String {
    let mut lines = text.trim().lines();
    let first: &str = lines.next().unwrap_or_default();
    let mut shown: String = first.chars().take(LINE_LETTERS).collect();
    if lines.next().is_some() || shown.len() < first.len() {
        shown.push_str(" …");
    }
    let marks: String = "`".repeat(ticks_in(&shown) + 1);
    let room: &str = if shown.starts_with('`') || shown.ends_with('`') { " " } else { "" };
    format!("{marks}{room}{shown}{room}{marks}")
}

/// The first `most` of `lines`, each cut to `LINE_LETTERS`, and how many more
/// there are.
fn first_lines<'a>(lines: impl Iterator<Item = &'a str>, most: usize) -> (String, usize) {
    let mut shown: Vec<String> = Vec::new();
    let mut more: usize = 0;
    for line in lines {
        if shown.len() < most {
            let cut: String = line.chars().take(LINE_LETTERS).collect();
            shown.push(if cut.len() < line.len() { format!("{cut} …") } else { cut });
        } else {
            more += 1;
        }
    }
    (shown.join("\n"), more)
}

/// Which model answers and how hard it thinks, as a person says it:
/// `claude-opus-5-6` and `xhigh` are "Opus 5.6 · Extra High". A model that is
/// no Claude keeps the name it has.
pub fn answers_as(answerer: &Answerer) -> String {
    let words: String = model_name(&answerer.model);
    match answerer.effort.as_deref() {
        None | Some("") => words,
        Some(effort) => format!("{words} · {}", effort_name(effort)),
    }
}

/// `word` with a capital.
fn capital(word: &str) -> String {
    word.chars().next().map(|first| first.to_uppercase().chain(word.chars().skip(1)).collect::<String>()).unwrap_or_default()
}

/// How hard a model thinks (`xhigh`), as a person says it.
pub fn effort_name(effort: &str) -> String {
    if effort == "xhigh" { "Extra High".to_string() } else { capital(effort) }
}

/// The model Claude Code calls `model` (`claude-opus-5-6`), as a person says
/// it.
pub fn model_name(model: &str) -> String {
    model.split_once("claude-").map_or_else(
        || model.to_string(),
        |(_, model)| {
            let (model, is_long): (&str, bool) = model.strip_suffix("[1m]").map_or((model, false), |model| (model, true));
            let is_number = |part: &&str| part.bytes().all(|byte| byte.is_ascii_digit());
            // The date a model came out (`20251101`), and a seller's number
            // for it (`v1:0`), say nothing.
            let parts = || model.split('-').filter(|part| !(part.contains(':') || is_number(part) && part.len() == 8));
            let name: Vec<String> = parts().filter(|part| !is_number(part)).map(capital).collect();
            let version: Vec<&str> = parts().filter(is_number).collect();
            format!("{} {}{}", name.join(" "), version.join("."), if is_long { " (1M)" } else { "" }).trim().to_string()
        },
    )
}

/// How long something has taken, in few letters: `23s`, `1m 23s`.
pub fn time_spent(seconds: u64) -> String {
    match seconds / 60 {
        0 => format!("{seconds}s"),
        minutes => format!("{minutes}m {}s", seconds % 60),
    }
}

/// `number` in few letters: `950`, `37K`, `1.2M`.
pub fn short_number(number: u64) -> String {
    match number {
        0..1_000 => number.to_string(),
        1_000..999_500 => format!("{}K", (number + 500) / 1_000),
        _ => format!("{:.1}M", number as f64 / 1e6).replace(".0M", "M"),
    }
}

/// What of a task Claude has at work stands under its name: what kind of
/// helper it is, since when, and what it did so far.
pub fn about_task(task: &Task) -> String {
    let kind: &str = if task.is_command { "Command" } else if task.kind.is_empty() { "Agent" } else { &task.kind };
    let since: String = if task.since.is_empty() { String::new() } else { format!("since {}", task.since) };
    let uses: String = match task.uses {
        0 => String::new(),
        1 => format!("1 step, {}", task.last_tool),
        uses => format!("{uses} steps, last {}", task.last_tool),
    };
    [kind.to_string(), since, uses.trim_end_matches([',', ' ']).trim_end_matches(", last").to_string()].into_iter().filter(|part| !part.is_empty()).collect::<Vec<_>>().join(" · ")
}

/// `words` the person said: a quote, each line on a line of its own. Under
/// them their `pictures`, each as Markdown, side by side.
pub fn said_by_the_person(words: &str, pictures: &[String]) -> String {
    let words: String = words.trim().lines().map(|line| format!("> {}", line.trim_end())).collect::<Vec<_>>().join("  \n");
    if pictures.is_empty() {
        return words;
    }
    let pictures: String = format!("> {}", pictures.join(" "));
    if words.is_empty() { pictures } else { format!("{words}\n>\n{pictures}") }
}

/// `words` of the agent, with a block of code it left open closed: what
/// comes after it would read as code.
pub fn said_by_the_agent(words: &str) -> String {
    let mut open: Option<&str> = None;
    for line in words.lines() {
        let line: &str = line.trim_start();
        let marks: usize = line.bytes().take_while(|byte| *byte == b'`').count();
        match open {
            None if marks >= 3 => open = Some(&line[..marks]),
            Some(opened) if marks >= opened.len() && line[marks..].trim().is_empty() => open = None,
            _ => {}
        }
    }
    match open {
        Some(marks) => format!("{}\n{marks}", words.trim_end()),
        None => words.trim_end().to_string(),
    }
}

/// The path in `input`, as a link that opens the file when the project in
/// `project` has it, with `line` after it when one is known.
fn file_link(input: &Value, project: &Path, line: Option<u64>) -> String {
    let path: &str = input["file_path"].as_str().or(input["notebook_path"].as_str()).unwrap_or_default();
    let line_text: String = line.map(|line| format!(":{line}")).unwrap_or_default();
    let place: String = line.map(|line| format!("#L{line}")).unwrap_or_default();
    match path_in(project, path) {
        Some(inside) => format!("[{}{line_text}](</{}{place}>)", plain(&inside), inside.replace('%', "%25").replace('<', "%3C").replace('>', "%3E").replace('#', "%23").replace('?', "%3F")),
        None => format!("{}{line_text}", plain(path)),
    }
}

/// `path` from the project's folder `project`, with `/` between its parts;
/// `None` for one that is not in it.
pub fn path_in(project: &Path, path: &str) -> Option<String> {
    let path: &Path = Path::new(path);
    if path.is_relative() {
        return (!path.as_os_str().is_empty()).then(|| path.to_string_lossy().replace('\\', "/"));
    }
    is_in_project(path, project).then(|| path.components().skip(project.components().count()).map(|part| part.as_os_str().to_string_lossy()).collect::<Vec<_>>().join("/")).filter(|path| !path.is_empty())
}

/// The lines an edit changed, as `git diff` writes them, and the number of
/// the first line it changed; from `patch`, the places Claude Code says it
/// changed.
fn change_of(patch: &Value) -> Option<(String, u64)> {
    let mut lines: Vec<String> = Vec::new();
    let mut first: Option<u64> = None;
    for place in patch.as_array()? {
        let [old_start, old_lines, new_start, new_lines]: [u64; 4] = ["oldStart", "oldLines", "newStart", "newLines"].map(|field| place[field].as_u64().unwrap_or_default());
        lines.push(format!("@@ -{old_start},{old_lines} +{new_start},{new_lines} @@"));
        let mut number: u64 = new_start;
        for line in place["lines"].as_array().into_iter().flatten().filter_map(Value::as_str) {
            if line.starts_with(['+', '-']) {
                first.get_or_insert(number);
            }
            number += u64::from(!line.starts_with('-'));
            lines.push(line.to_string());
        }
    }
    (!lines.is_empty()).then(|| (lines.join("\n"), first.unwrap_or(1)))
}

/// `lines` of a change as a block of code in a change's colors, cut to
/// `CHANGE_LINES`.
fn change_block(lines: &str) -> String {
    let (shown, more): (String, usize) = first_lines(lines.lines(), CHANGE_LINES);
    let more: String = if more > 0 { format!("\n\n{more} more lines of this change.") } else { String::new() };
    format!("{}{more}", block("diff", &shown))
}

/// `text` with `mark` before each line.
fn marked(mark: char, text: &str) -> Vec<String> {
    text.lines().map(|line| format!("{mark}{line}")).collect()
}

/// What `call` would do, for a person who is asked whether it may: the
/// command, the lines it would change, else its words.
pub fn what_it_would_do(call: &ToolCall, project: &Path) -> String {
    let input: &Value = &call.input;
    let word = |field: &str| input[field].as_str();
    if let Some(command) = word("command") {
        return block("", &first_lines(command.lines(), CHANGE_LINES).0);
    }
    if input["file_path"].is_string() {
        let edits: Vec<&Value> = input["edits"].as_array().map(|edits| edits.iter().collect()).unwrap_or_else(|| vec![input]);
        let mut lines: Vec<String> = Vec::new();
        for edit in edits {
            lines.extend(marked('-', edit["old_string"].as_str().unwrap_or_default()));
            lines.extend(marked('+', edit["new_string"].as_str().unwrap_or_default()));
        }
        lines.extend(marked('+', word("content").unwrap_or_default()));
        let file: String = file_link(input, project, None);
        return if lines.is_empty() { file } else { format!("{file}\n\n{}", change_block(&lines.join("\n"))) };
    }
    let fields: Vec<String> = input.as_object().into_iter().flatten().map(|(name, value)| format!("{name}: {}", value.as_str().map_or_else(|| value.to_string(), str::to_string))).collect();
    block("", &first_lines(fields.join("\n").lines(), CHANGE_LINES).0)
}

/// What `call` is doing, for the line under the chat: `Bash: cargo test`.
pub fn doing(call: &ToolCall, project: &Path) -> String {
    if !call.asked().is_empty() {
        return "Claude asks…".to_string();
    }
    match what_with(call, project) {
        Some(with) => format!("{}: {with}", call.name),
        None => call.name.clone(),
    }
}

/// What `call` works on, in plain words: a file, a command, what it looks
/// for. `None` for a tool that says nothing a person would know.
fn what_with(call: &ToolCall, project: &Path) -> Option<String> {
    let word = |field: &str| call.input[field].as_str().filter(|text| !text.trim().is_empty());
    if let Some(path) = word("file_path").or_else(|| word("notebook_path")) {
        return Some(path_in(project, path).unwrap_or_else(|| path.to_string()));
    }
    let text: &str = ["command", "pattern", "query", "url", "skill", "description", "subject"].into_iter().find_map(word)?;
    Some(text.lines().next().unwrap_or_default().chars().take(120).collect())
}

/// What was asked and what the person answered, a line for each question:
/// `Which color? **Red**`. `None` for a call that asks nothing, and for one
/// that was refused or stopped.
fn asked_and_answered(call: &ToolCall, end: &ToolEnd) -> Option<String> {
    let asked: Vec<Asked> = call.asked();
    let answers: &Value = &end.result["answers"];
    if asked.is_empty() || !answers.is_object() {
        return None;
    }
    let line = |asked: &Asked| {
        let is_passed_over: bool = end.result["annotations"][&asked.question]["unanswered"].is_string();
        let answer: &str = answers[&asked.question].as_str().filter(|answer| !is_passed_over && !answer.trim().is_empty()).unwrap_or_default();
        // Words the person wrote can have more than one line.
        let answer: String = answer.split_whitespace().collect::<Vec<_>>().join(" ");
        format!("{} {}", plain(asked.question.trim()), if answer.is_empty() { "*no answer*".to_string() } else { format!("**{}**", plain(&answer)) })
    };
    Some(asked.iter().map(line).collect::<Vec<_>>().join("\n- "))
}

/// The line of a tool's use that ended, with what it changed or wrote under
/// it: `Edit [src/boss.rs:88](…)` and the change.
pub fn used(call: &ToolCall, end: &ToolEnd, project: &Path) -> String {
    if let Some(answered) = asked_and_answered(call, end) {
        return answered;
    }
    let change: Option<(String, u64)> = change_of(&end.result["structuredPatch"]);
    let is_a_file: bool = call.input["file_path"].is_string() || call.input["notebook_path"].is_string();
    let with: Option<String> = if is_a_file {
        Some(file_link(&call.input, project, change.as_ref().map(|(_, line)| *line).or(call.input["offset"].as_u64())))
    } else {
        match call.input["command"].as_str() {
            Some(command) => Some(code(command)),
            None => what_with(call, project).map(|with| plain(&with)),
        }
    };
    let mut out: String = plain(&call.name);
    if let Some(with) = with {
        out.push(' ');
        out.push_str(&with);
    }
    if end.is_error {
        if end.text.contains(DENIED) {
            out.push_str(": you said no");
            return out;
        }
        out.push_str(": failed");
    }
    // A file that was made: all of it is new.
    let made: Option<String> = (end.result["type"] == "create").then(|| marked('+', end.result["content"].as_str().unwrap_or_default()).join("\n")).filter(|lines| !lines.is_empty());
    if let Some(lines) = change.map(|(lines, _)| lines).or(made) {
        out.push_str(&format!("\n\n{}", change_block(&lines)));
    } else if (call.input["command"].is_string() || end.is_error) && !end.text.trim().is_empty() {
        let (shown, more): (String, usize) = first_lines(end.text.trim_end().lines(), OUTPUT_LINES);
        let more: String = if more > 0 { format!("\n\n{more} more lines.") } else { String::new() };
        out.push_str(&format!("\n\n{}{more}", block("", &shown)));
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Red when a command's output stands at the chat's left edge, or loses the
    /// spaces its lines start with.
    #[test]
    fn what_a_tool_said_belongs_to_its_item() {
        assert_eq!(in_item("Bash `ls`\n\n```\na\n\n  b\n```"), "- Bash `ls`\n\n  ```\n  a\n\n    b\n  ```");
        assert_eq!(in_item("Read"), "- Read");
        assert_eq!(in_item("Which? **Red**\n- And? **Blue**"), "- Which? **Red**\n- And? **Blue**", "two questions are two items");
    }

    /// Red when a minute shows as 60 seconds or more, or a time under a
    /// minute with a "0m".
    #[test]
    fn a_time_spent_is_seconds_then_minutes_and_seconds() {
        assert_eq!([0, 23, 59, 60, 83, 3725].map(time_spent), ["0s", "23s", "59s", "1m 0s", "1m 23s", "62m 5s"]);
    }
    use serde_json::json;

    fn project() -> &'static Path {
        Path::new(if cfg!(windows) { r"C:\games\Moon Lander" } else { "/games/Moon Lander" })
    }

    fn path(inside: &str) -> String {
        project().join(inside).display().to_string()
    }

    fn call(name: &str, input: Value) -> ToolCall {
        ToolCall { name: name.to_string(), input }
    }

    /// The models of today and of other sellers, and one nobody knows.
    #[test]
    fn a_model_is_named_as_a_person_says_it() {
        let named = |model: &str, effort: Option<&str>| answers_as(&Answerer { model: model.to_string(), effort: effort.map(str::to_string) });
        assert_eq!(named("claude-opus-5-6", Some("xhigh")), "Opus 5.6 · Extra High");
        assert_eq!(named("claude-haiku-5-5", None), "Haiku 5.5");
        assert_eq!(named("claude-sonnet-5[1m]", Some("low")), "Sonnet 5 (1M) · Low");
        assert_eq!(named("claude-3-5-haiku-20241022", None), "Haiku 3.5");
        assert_eq!(named("us.anthropic.claude-opus-4-5-20251101-v1:0", Some("medium")), "Opus 4.5 · Medium");
        assert_eq!(named("claude-of-tomorrow", None), "Of Tomorrow");
        assert_eq!(named("gpt-oss:20b", None), "gpt-oss:20b");
    }

    /// What anybody says stays theirs: no mark in it reaches what comes
    /// after it.
    #[test]
    fn words_stay_their_own() {
        assert_eq!(said_by_the_person("Make it fire\n\n```rust\nfn x() {", &[]), "> Make it fire  \n>   \n> ```rust  \n> fn x() {");
        assert_eq!(said_by_the_agent("Here:\n```rust\nfn x() {}\n"), "Here:\n```rust\nfn x() {}\n```");
        assert_eq!(said_by_the_agent("Here:\n````md\n```\na\n```\n````\nDone.\n"), "Here:\n````md\n```\na\n```\n````\nDone.");
        assert_eq!(plain("a_b [x] 1*2"), "a\\_b \\[x\\] 1\\*2");
    }

    /// An edit's line leads to the first line it changed, with the change
    /// under it; a file that was made is all new.
    #[test]
    fn an_edit_shows_its_change() {
        let patch = json!({ "structuredPatch": [{ "oldStart": 7, "oldLines": 3, "newStart": 7, "newLines": 3, "lines": [" fn fire() {", "-    one();", "+    ring(8);", " }"] }] });
        let edit: ToolCall = call("Edit", json!({ "file_path": path("src/boss fight.rs"), "old_string": "one", "new_string": "ring(8)" }));
        assert_eq!(used(&edit, &ToolEnd { text: "updated".to_string(), is_error: false, result: patch }, project()), "Edit [src/boss fight.rs:8](</src/boss fight.rs#L8>)\n\n```diff\n@@ -7,3 +7,3 @@\n fn fire() {\n-    one();\n+    ring(8);\n }\n```");
        let made: ToolEnd = ToolEnd { text: "created".to_string(), is_error: false, result: json!({ "type": "create", "content": "one\n```\n", "structuredPatch": [] }) };
        assert_eq!(used(&call("Write", json!({ "file_path": path("a.md") })), &made, project()), "Write [a.md](</a.md>)\n\n````diff\n+one\n+```\n````");
        let read: ToolCall = call("Read", json!({ "file_path": path("src/main.rs"), "offset": 40 }));
        assert_eq!(used(&read, &ToolEnd { text: "40\tfn main() {}".to_string(), ..ToolEnd::default() }, project()), "Read [src/main.rs:40](</src/main.rs#L40>)", "what was read is not shown");
        assert_eq!(used(&call("Read", json!({ "file_path": if cfg!(windows) { r"D:\other_place\a.rs" } else { "/other_place/a.rs" } })), &ToolEnd::default(), project()), if cfg!(windows) { r"Read D:\\other\_place\\a.rs" } else { r"Read /other\_place/a.rs" }, "outside the project: no link");
    }

    /// A command shows what it wrote, its first lines; one the person
    /// refused says so.
    #[test]
    fn a_command_shows_its_first_lines() {
        let bash: ToolCall = call("Bash", json!({ "command": "cargo test\necho `done`", "description": "Run the tests" }));
        let said: String = (1..=20).map(|line| format!("line {line}\n")).collect();
        let shown: String = used(&bash, &ToolEnd { text: said, ..ToolEnd::default() }, project());
        assert!(shown.starts_with("Bash `cargo test …`\n\n```\nline 1\n") && shown.ends_with("line 12\n```\n\n8 more lines."), "{shown}");
        assert_eq!(used(&bash, &ToolEnd { text: DENIED.to_string(), is_error: true, ..ToolEnd::default() }, project()), "Bash `cargo test …`: you said no");
        assert_eq!(used(&bash, &ToolEnd::default(), project()), "Bash `cargo test …`", "it wrote nothing");
        assert_eq!(used(&call("Grep", json!({ "pattern": "fn *x" })), &ToolEnd { text: "src/a.rs".to_string(), ..ToolEnd::default() }, project()), "Grep fn \\*x");
        assert_eq!(doing(&bash, project()), "Bash: cargo test");
        assert_eq!(doing(&call("Edit", json!({ "file_path": path("src/a.rs") })), project()), "Edit: src/a.rs");
        assert_eq!(doing(&call("TodoWrite", json!({ "todos": [] })), project()), "TodoWrite");
    }

    /// What was asked stays in the talk with the answer, whether it was
    /// picked, written or passed over.
    #[test]
    fn a_question_is_kept_with_its_answer() {
        let questions = json!([{ "question": "Which *fruits*?", "options": [{ "label": "Fig", "description": "" }], "multiSelect": true }, { "question": "Which hero?", "options": [], "multiSelect": false }, { "question": "Music?", "options": [] }]);
        let ask: ToolCall = call("AskUserQuestion", json!({ "questions": questions }));
        let answers = json!({ "answers": { "Which *fruits*?": "Apple, Pear", "Which hero?": "None:\nplum", "Music?": "The user skipped this question" }, "annotations": { "Music?": { "unanswered": "skipped" } } });
        assert_eq!(used(&ask, &ToolEnd { result: answers, ..ToolEnd::default() }, project()), "Which \\*fruits\\*? **Apple, Pear**\n- Which hero? **None: plum**\n- Music? *no answer*");
        assert_eq!(used(&ask, &ToolEnd { text: DENIED.to_string(), is_error: true, ..ToolEnd::default() }, project()), "AskUserQuestion: you said no");
        assert_eq!(doing(&ask, project()), "Claude asks…");
    }

    /// What a question shows: the command, or the lines that would change.
    #[test]
    fn a_question_shows_what_would_be_done() {
        assert_eq!(what_it_would_do(&call("Bash", json!({ "command": "git push\n" })), project()), "```\ngit push\n```");
        assert_eq!(what_it_would_do(&call("Edit", json!({ "file_path": path("a.rs"), "old_string": "a\nb", "new_string": "c" })), project()), "[a.rs](</a.rs>)\n\n```diff\n-a\n-b\n+c\n```");
        assert_eq!(what_it_would_do(&call("WebFetch", json!({ "url": "https://a.example" })), project()), "```\nurl: https://a.example\n```");
    }
}
