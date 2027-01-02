//! What a chat says, as Markdown for its one growing `Document`
//! (docs/todo-claude.md/CL27): the person's words as a quote, the agent's as
//! they are. And the line the chat's file keeps of each tool it used, which
//! `steps` reads.

use std::path::Path;

use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::agent::{Answerer, Asked, DENIED, Task, ToolCall, ToolEnd};
use crate::claude_code::is_in_project;
use crate::code_fences::CodeFences;
use crate::cut_text::{Lines, WholeText, block, first_lines, link_to_all, ticks_in};

/// How many lines of a change, or of a command, a person sees who is asked
/// whether Claude may.
const ASKED_LINES: usize = 60;

/// How many letters of a command its line shows: with the link after them, one
/// line of a chat in a window of middle size.
const COMMAND_LETTERS: usize = 80;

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

/// `text` without the marks `plain` put before letters.
pub fn from_plain(text: &str) -> String {
    let mut out: String = String::with_capacity(text.len());
    let mut letters = text.chars();
    while let Some(letter) = letters.next() {
        // A backslash of the text's own has one before it.
        out.push(if letter == '\\' { letters.next().unwrap_or(letter) } else { letter });
    }
    out
}

/// How a tool's use ended, for the dot of its step.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ToolOutcome {
    Worked,
    /// It failed, was stopped, or the person said no: its line says which.
    Failed,
}

/// `text`, a piece of a tool that is no step (`steps::Step::of`), as an item of a
/// list: what comes after its first empty line belongs to the item.
///
/// Gotcha: a line before that which starts with `- ` is an item of its own:
/// each question Claude asked with its answer (`asked_and_answered`).
pub fn in_item(text: &str) -> String {
    let (does, said): (&str, &str) = text.split_once("\n\n").unwrap_or((text, ""));
    let mut item: String = String::from("- ");
    for (at, line) in does.lines().enumerate() {
        if at > 0 {
            item.push_str(if line.starts_with("- ") { "\n" } else { "\n  " });
        }
        item.push_str(line);
    }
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

/// `text` on one line: a space for what parts its words.
fn in_a_line(text: &str) -> String {
    text.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// How `command` starts, on one line as code.
pub fn start_of_command(command: &str) -> String {
    let whole: String = in_a_line(command);
    let mut shown: String = whole.chars().take(COMMAND_LETTERS).collect();
    if shown.len() < whole.len() {
        shown.truncate(shown.trim_end().len());
        shown.push_str(" …");
    }
    let marks: String = "`".repeat(ticks_in(&shown) + 1);
    let room: &str = if shown.starts_with('`') || shown.ends_with('`') { " " } else { "" };
    format!("{marks}{room}{shown}{room}{marks}")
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

/// `text_muted` of a dark page, for a part of a line in Markdown: no theme's
/// color has a name there.
pub const DIM: &str = "#9AA3AD";

/// What a tool's line says last of how long it has run, dim: ` 34s`.
///
/// Returns "" for its first second: most tools are over by then, and a time at
/// each of their lines would hide those that took long.
fn time_in_line(seconds: u64) -> String {
    if seconds == 0 { String::new() } else { format!(" <span style='color:{DIM}'>{}</span>", time_spent(seconds)) }
}

/// `line` without the time at its end (`time_in_line`), and that time: `34s`.
pub fn take_time(line: &str) -> (&str, &str) {
    let start: String = format!(" <span style='color:{DIM}'>");
    line.strip_suffix("</span>").and_then(|line| line.rsplit_once(&start)).unwrap_or((line, ""))
}

/// How long something has taken, in few letters: `23s`, `1m 23s`, `1h 2m 3s`.
pub fn time_spent(seconds: u64) -> String {
    match (seconds / 3600, seconds / 60 % 60) {
        (0, 0) => format!("{seconds}s"),
        (0, minutes) => format!("{minutes}m {}s", seconds % 60),
        (hours, minutes) => format!("{hours}h {minutes}m {}s", seconds % 60),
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
/// helper it is, since when and how long that is by `now_ms`, and what it did so
/// far. Of a command since when: the list's title says what it is.
pub fn about_task(task: &Task, now_ms: u64) -> String {
    let since = |word: &str| [if task.since.is_empty() { String::new() } else { format!("{word} {}", task.since) }, worked_for(task, now_ms)].into_iter().filter(|part| !part.is_empty()).collect::<Vec<_>>().join(" · ");
    if task.is_command {
        return since("Since");
    }
    let kind: &str = if task.kind.is_empty() { "Agent" } else { &task.kind };
    let since: String = since("since");
    let uses: String = match task.uses {
        0 => String::new(),
        1 => format!("1 step, {}", task.last_tool),
        uses => format!("{uses} steps, last {}", task.last_tool),
    };
    [kind.to_string(), since, uses.trim_end_matches([',', ' ']).trim_end_matches(", last").to_string()].into_iter().filter(|part| !part.is_empty()).collect::<Vec<_>>().join(" · ")
}

/// How long `task` has worked by `now_ms`, in milliseconds since 1970: `1m 23s`.
/// Empty where nobody kept when it began.
pub fn worked_for(task: &Task, now_ms: u64) -> String {
    if task.began_ms == 0 { String::new() } else { time_spent(now_ms.saturating_sub(task.began_ms) / 1000) }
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
    let mut fences: CodeFences<'_> = CodeFences::default();
    for line in words.lines() {
        fences.read(line);
    }
    match fences.missing_end() {
        Some(end) => format!("{}\n{end}", words.trim_end()),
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
/// `ASKED_LINES`.
fn change_block(lines: &str) -> String {
    let (shown, more, _): (String, usize, bool) = first_lines(lines, ASKED_LINES);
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
        return block("", &first_lines(command, ASKED_LINES).0);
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
    block("", &first_lines(&fields.join("\n"), ASKED_LINES).0)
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
        let answer: String = in_a_line(answer);
        format!("{} {}", plain(asked.question.trim()), if answer.is_empty() { "*no answer*".to_string() } else { format!("**{}**", plain(&answer)) })
    };
    Some(asked.iter().map(line).collect::<Vec<_>>().join("\n- "))
}

/// The command `call` runs; "" for a tool that runs none.
pub fn command_of(call: &ToolCall) -> &str {
    call.input["command"].as_str().unwrap_or_default().trim()
}

/// What `call` is: the tool, and the file, the command or the words it works
/// with. `line`: the line of the file that matters. `ended`: how it ended, such
/// as `: failed`, or how much it changed. `seconds`: how long it has run
/// (`time_in_line`).
///
/// A command has two lines: what Claude says it is for, then how it starts. One
/// that Claude says nothing about has the second alone.
fn line_of(call: &ToolCall, project: &Path, line: Option<u64>, ended: &str, seconds: u64) -> String {
    let name: String = plain(&call.name);
    let ended: String = format!("{ended}{}", time_in_line(seconds));
    let command: &str = command_of(call);
    if !command.is_empty() {
        let (title, start): (String, String) = (title_of(call), start_of_command(command));
        return if title.is_empty() { format!("{name} {start}{ended}") } else { format!("{name} **{}**{ended}  \n{start}", plain(&title)) };
    }
    let is_a_file: bool = call.input["file_path"].is_string() || call.input["notebook_path"].is_string();
    let with: Option<String> = if is_a_file { Some(file_link(&call.input, project, line)) } else { what_with(call, project).map(|with| plain(&with)) };
    with.map_or_else(|| format!("{name}{ended}"), |with| format!("{name} {with}{ended}"))
}

/// What Claude says the command of `call` is for, on one line. May be empty.
fn title_of(call: &ToolCall) -> String {
    in_a_line(call.input["description"].as_str().unwrap_or_default())
}

/// The line of a tool that has run for `seconds`, as `used` starts it.
///
/// Returns `None` for a tool that asks the person something: the questions
/// show, and then the answers.
pub fn in_use(call: &ToolCall, project: &Path, seconds: u64) -> Option<String> {
    call.asked().is_empty().then(|| line_of(call, project, call.input["offset"].as_u64(), "", seconds))
}

/// The line of a tool whose turn was cut short after it ran for `seconds`.
/// `None` as `in_use` has it.
pub fn stopped(call: &ToolCall, project: &Path, seconds: u64) -> Option<ToolLine> {
    let text = || line_of(call, project, call.input["offset"].as_u64(), ": stopped", seconds);
    call.asked().is_empty().then(|| ToolLine { text: text(), outcome: Some(ToolOutcome::Failed), whole: None, command: whole_command(call) })
}

/// The command `call` runs, as it is. `None` for a tool that runs none.
fn whole_command(call: &ToolCall) -> Option<String> {
    Some(command_of(call).to_string()).filter(|command| !command.is_empty())
}

/// What a chat's file keeps of a tool's use that ended (`used`).
pub struct ToolLine {
    /// Markdown: the tool, what it worked with, and a link to what it wrote.
    pub text: String,
    /// `None` for questions the person answered: nothing there can fail.
    pub outcome: Option<ToolOutcome>,
    /// All it wrote (`cut_text::link_to_all`).
    pub whole: Option<WholeText>,
    /// All of a command: `text` has its start, on one line.
    pub command: Option<String>,
}

/// The line of a tool's use that ended: `Edit [src/boss.rs:88](…) +12 −3 [show 24
/// lines](…)`. `session`, `id`: whose tool it was, and which use of one.
/// `seconds`: how long it ran, 0 when nobody knows.
///
/// What was read from a file is not kept: the file has it.
pub fn used(call: &ToolCall, end: &ToolEnd, project: &Path, session: &str, id: &str, seconds: u64) -> ToolLine {
    if let Some(text) = asked_and_answered(call, end) {
        return ToolLine { text, outcome: None, whole: None, command: None };
    }
    let is_refused: bool = end.is_error && end.text.contains(DENIED);
    let outcome: Option<ToolOutcome> = Some(if end.is_error { ToolOutcome::Failed } else { ToolOutcome::Worked });
    // A file that was made: all of it is new.
    let made = || (end.result["type"] == "create").then(|| marked('+', end.result["content"].as_str().unwrap_or_default()).join("\n")).filter(|lines| !lines.is_empty()).map(|lines| (lines, None));
    let change: Option<(String, Option<u64>)> = change_of(&end.result["structuredPatch"]).map(|(lines, first)| (lines, Some(first))).or_else(made);
    let ended: String = match &change {
        _ if is_refused => ": you said no".to_string(),
        _ if end.is_error => ": failed".to_string(),
        Some((lines, _)) => format!(" {}", how_much_changed(lines)),
        None => String::new(),
    };
    let mut text: String = line_of(call, project, change.as_ref().and_then(|(_, line)| *line).or(call.input["offset"].as_u64()), &ended, seconds);
    let (command, title): (&str, String) = (command_of(call), title_of(call));
    let path: &str = call.input["file_path"].as_str().or(call.input["notebook_path"].as_str()).unwrap_or_default();
    let about: &str = if let Some(name) = path.rsplit(['/', '\\']).next().filter(|name| !name.is_empty()) {
        name
    } else if title.is_empty() {
        if command.is_empty() { &call.name } else { command }
    } else {
        &title
    };
    let (lines, wrote): (Lines, &str) = match &change {
        _ if is_refused => (Lines::Output, ""),
        Some((change, _)) if !end.is_error => (Lines::Change, change),
        _ if end.is_error || path.is_empty() => (if matches!(call.name.as_str(), "Agent" | "Task" | "WebFetch") && !end.is_error { Lines::Words } else { Lines::Output }, &end.text),
        _ => (Lines::Output, ""),
    };
    let whole: Option<WholeText> = link_to_all(lines, wrote, about, session, id).map(|(link, whole)| {
        text.push(' ');
        text.push_str(&link);
        whole
    });
    ToolLine { text, outcome, whole, command: whole_command(call) }
}

/// How many lines `change`, as `git diff` writes it, adds and deletes: `+12 −3`.
fn how_much_changed(change: &str) -> String {
    let count = |mark: char| change.lines().filter(|line| line.starts_with(mark)).count();
    [(count('+'), '+'), (count('-'), '−')].into_iter().filter(|(count, _)| *count > 0).map(|(count, mark)| format!("{mark}{count}")).collect::<Vec<_>>().join(" ")
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Red when a task does not say for how long it has run.
    #[test]
    fn a_task_says_since_when_and_for_how_long() {
        let task = Task { is_command: true, since: "06:45".to_string(), began_ms: 1_000, ..Task::default() };
        assert_eq!(about_task(&task, 3_724_500), "Since 06:45 · 1h 2m 3s");
        assert_eq!(about_task(&Task { began_ms: 0, ..task }, 3_724_500), "Since 06:45", "an older Storvald kept no moment");
    }

    /// Red when what stands under a line starts at the chat's left edge, or loses
    /// the spaces its lines start with.
    #[test]
    fn what_a_tool_said_belongs_to_its_item() {
        assert_eq!(in_item("Look `ls`\n\n```\na\n\n  b\n```"), "- Look `ls`\n\n  ```\n  a\n\n    b\n  ```");
        assert_eq!(in_item("Which? **Red**\n- And? **Blue**"), "- Which? **Red**\n- And? **Blue**", "two questions are two items");
    }

    /// Red when a word of a command shows with a backslash before each mark.
    #[test]
    fn plain_words_come_back() {
        for words in ["a_b [x] 1*2 `c` <d> $e & #f ~g |h", r"D:\games\boss_1.rs", ""] {
            assert_eq!(from_plain(&plain(words)), words);
        }
        assert_eq!(take_time(&format!("Bash `ls`{}", time_in_line(83))), ("Bash `ls`", "1m 23s"));
        assert_eq!(take_time("Bash `ls`"), ("Bash `ls`", ""));
    }

    /// Red when a minute shows as 60 seconds or more, or a time under a
    /// minute with a "0m".
    #[test]
    fn a_time_spent_is_seconds_then_minutes_then_hours() {
        assert_eq!([0, 23, 59, 60, 83, 3725].map(time_spent), ["0s", "23s", "59s", "1m 0s", "1m 23s", "1h 2m 5s"]);
    }
    use serde_json::json;

    fn project() -> &'static Path {
        Path::new(if cfg!(windows) { r"C:\games\Moon Lander" } else { "/games/Moon Lander" })
    }

    fn path(inside: &str) -> String {
        project().join(inside).display().to_string()
    }

    /// The line of a tool's use, with no file for a long text.
    fn used(call: &ToolCall, end: &ToolEnd, project: &Path) -> String {
        super::used(call, end, project, "s", "toolu_01abcdef", 0).text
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
        let with_code_in_code: &str = "So:\n\n```gogo\nDocument a text=rich\"\"\"\n        ```sh\n        ls\n        ```\n    \"\"\"\n```\n\nDone.";
        assert_eq!(said_by_the_agent(with_code_in_code), with_code_in_code, "no block is open");
        assert_eq!(plain("a_b [x] 1*2"), "a\\_b \\[x\\] 1\\*2");
    }

    /// An edit's line leads to the first line it changed, says how much it
    /// changed, and leads to the change; a file that was made is all new.
    #[test]
    fn an_edit_shows_its_change() {
        let patch = json!({ "structuredPatch": [{ "oldStart": 7, "oldLines": 3, "newStart": 7, "newLines": 3, "lines": [" fn fire() {", "-    one();", "+    ring(8);", " }"] }] });
        let edit: ToolCall = call("Edit", json!({ "file_path": path("src/boss fight.rs"), "old_string": "one", "new_string": "ring(8)" }));
        assert_eq!(used(&edit, &ToolEnd { text: "updated".to_string(), is_error: false, result: patch }, project()), "Edit [src/boss fight.rs:8](</src/boss fight.rs#L8>) +1 −1 [show 5 lines](</.storvald/sessions/s/said/boss-fight.rs-abcdef.diff>)");
        let made: ToolEnd = ToolEnd { text: "created".to_string(), is_error: false, result: json!({ "type": "create", "content": "one\n```\n", "structuredPatch": [] }) };
        assert_eq!(used(&call("Write", json!({ "file_path": path("a.md") })), &made, project()), "Write [a.md](</a.md>) +2 [show 2 lines](</.storvald/sessions/s/said/a.md-abcdef.diff>)");
        let read: ToolCall = call("Read", json!({ "file_path": path("src/main.rs"), "offset": 40 }));
        assert_eq!(used(&read, &ToolEnd { text: "40\tfn main() {}".to_string(), ..ToolEnd::default() }, project()), "Read [src/main.rs:40](</src/main.rs#L40>)", "what was read is not shown");
        assert_eq!(used(&call("Read", json!({ "file_path": if cfg!(windows) { r"D:\other_place\a.rs" } else { "/other_place/a.rs" } })), &ToolEnd::default(), project()), if cfg!(windows) { r"Read D:\\other\_place\\a.rs" } else { r"Read /other\_place/a.rs" }, "outside the project: no link");
    }

    /// A command says what it is for, then how it starts, and leads to what it
    /// wrote. One with no such words has the second line alone.
    ///
    /// Red when a chat shows a screen of output for each command, or a long
    /// command in full.
    #[test]
    fn a_command_shows_what_it_is_for_and_how_it_starts() {
        let bash: ToolCall = call("Bash", json!({ "command": "cargo test\n  echo `done`", "description": "Run the *new* tests" }));
        let said = |count: usize| ToolEnd { text: (1..=count).map(|line| format!("line {line}\n")).collect(), ..ToolEnd::default() };
        let (title, start): (&str, &str) = ("Bash **Run the \\*new\\* tests**", "  \n`` cargo test echo `done` ``");
        let link: &str = "[show 20 lines](</.storvald/sessions/s/said/Run-the-new-tests-abcdef.txt>)";
        assert_eq!(used(&bash, &said(20), project()), format!("{title}{start} {link}"));
        assert_eq!(used(&bash, &ToolEnd { is_error: true, ..said(20) }, project()), format!("{title}: failed{start} {link}"));
        assert_eq!(used(&bash, &ToolEnd { text: DENIED.to_string(), is_error: true, ..ToolEnd::default() }, project()), format!("{title}: you said no{start}"));
        assert_eq!(used(&bash, &ToolEnd::default(), project()), format!("{title}{start}"), "it wrote nothing");
        let untitled = |command: &str, count: usize| used(&call("PowerShell", json!({ "command": command })), &said(count), project());
        assert_eq!(untitled("ls", 1), "PowerShell `ls` [show 1 line](</.storvald/sessions/s/said/ls-abcdef.txt>)");
        assert_eq!(untitled(&"four ".repeat(30), 0), format!("PowerShell `{} …`", "four ".repeat(16).trim_end()), "its first 80 letters");
        assert_eq!(used(&call("Grep", json!({ "pattern": "fn *x" })), &ToolEnd { text: "src/a.rs".to_string(), ..ToolEnd::default() }, project()), "Grep fn \\*x [show 1 line](</.storvald/sessions/s/said/Grep-abcdef.txt>)");
        assert_eq!(in_use(&bash, project(), 0), Some(format!("{title}{start}")), "the line it has once it ended");
        let stopped = |call: &ToolCall, seconds: u64| super::stopped(call, project(), seconds).expect("it asks nothing");
        assert_eq!((stopped(&bash, 0).text, stopped(&bash, 0).command), (format!("{title}: stopped{start}"), Some("cargo test\n  echo `done`".to_string())), "all of the command is kept");
        assert_eq!(in_use(&call("Edit", json!({ "file_path": path("src/a.rs") })), project(), 0).as_deref(), Some("Edit [src/a.rs](</src/a.rs>)"));
        assert_eq!(in_use(&call("TodoWrite", json!({ "todos": [] })), project(), 0).as_deref(), Some("TodoWrite"));
        let outcome = |end: &ToolEnd| super::used(&bash, end, project(), "s", "toolu_01abcdef", 0).outcome;
        assert_eq!(outcome(&said(20)), Some(ToolOutcome::Worked));
        assert_eq!(outcome(&ToolEnd { is_error: true, ..said(20) }), Some(ToolOutcome::Failed));
        assert_eq!(outcome(&ToolEnd { text: DENIED.to_string(), is_error: true, ..ToolEnd::default() }), Some(ToolOutcome::Failed));
    }

    /// A tool that runs for a second or longer says so after its title, or after
    /// its command when it has none. The time stays there once it ended, before
    /// the link to what it wrote.
    ///
    /// Red when a time is under the command, or a line changes its place as the
    /// command ends.
    #[test]
    fn a_line_says_how_long_its_tool_ran() {
        let time = |words: &str| format!(" <span style='color:#9AA3AD'>{words}</span>");
        let titled: ToolCall = call("Bash", json!({ "command": "cargo test", "description": "Run the tests" }));
        assert_eq!(in_use(&titled, project(), 34), Some(format!("Bash **Run the tests**{}  \n`cargo test`", time("34s"))));
        assert_eq!(stopped(&titled, project(), 83).map(|line| line.text), Some(format!("Bash **Run the tests**: stopped{}  \n`cargo test`", time("1m 23s"))));
        let bash: ToolCall = call("Bash", json!({ "command": "ls" }));
        assert_eq!(in_use(&bash, project(), 2), Some(format!("Bash `ls`{}", time("2s"))));
        let wrote: ToolEnd = ToolEnd { text: "a\n".to_string(), ..ToolEnd::default() };
        assert_eq!(super::used(&bash, &wrote, project(), "s", "toolu_01abcdef", 2).text, format!("Bash `ls`{} [show 1 line](</.storvald/sessions/s/said/ls-abcdef.txt>)", time("2s")));
        let edit: ToolCall = call("Edit", json!({ "file_path": path("a.rs") }));
        assert_eq!(super::used(&edit, &ToolEnd { is_error: true, text: "no".to_string(), ..ToolEnd::default() }, project(), "s", "toolu_01abcdef", 3).text, format!("Edit [a.rs](</a.rs>): failed{} [show 1 line](</.storvald/sessions/s/said/a.rs-abcdef.txt>)", time("3s")));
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
        assert_eq!(in_use(&ask, project(), 0), None, "the questions show");
    }

    /// What a question shows: the command, or the lines that would change.
    #[test]
    fn a_question_shows_what_would_be_done() {
        assert_eq!(what_it_would_do(&call("Bash", json!({ "command": "git push\n" })), project()), "```\ngit push\n```");
        assert_eq!(what_it_would_do(&call("Edit", json!({ "file_path": path("a.rs"), "old_string": "a\nb", "new_string": "c" })), project()), "[a.rs](</a.rs>)\n\n```diff\n-a\n-b\n+c\n```");
        assert_eq!(what_it_would_do(&call("WebFetch", json!({ "url": "https://a.example" })), project()), "```\nurl: https://a.example\n```");
    }
}
