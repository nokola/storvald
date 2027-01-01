//! The conversations Claude Code keeps of a project, whoever held them: in
//! Storvald, in a terminal, in another editor. Each is a file of its own,
//! `projects/<the project's path>/<id>.jsonl` in Claude Code's folder.
//!
//! Needed so work done elsewhere is found in Storvald too
//! (docs/todo-claude.md/CL36).
//!
//! Gotcha: Claude Code's docs say where the files are, and that what is in
//! them "is internal to Claude Code and changes between versions". So what
//! cannot be read is passed over, and each reader here says what a person
//! sees then.

use std::collections::{HashMap, HashSet};
use std::io::{Read, Seek, SeekFrom};
use std::path::{Path, PathBuf};
use std::time::SystemTime;

use serde_json::Value;

use crate::agent::{Answerer, ToolCall, ToolEnd, text_in, tokens_in};
use crate::chat::{Author, Piece};
use crate::chat_text::used;
use crate::claude_code::as_on_disk;
use crate::cut_text::WholeText;

/// How much of a file's end is read for its name. Claude Code writes the name
/// again as the talk goes on, so it is there in a file of any length.
const END_FOR_A_NAME: u64 = 64 * 1024;

/// How much of it is read for what was said: some hundred messages. A
/// conversation of weeks can be 2 GB.
const END_FOR_THE_TALK: u64 = 4 * 1024 * 1024;

/// A conversation Claude Code keeps.
#[derive(Clone, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct Kept {
    /// Its id, by which `claude` goes on with it.
    pub id: String,
    /// What it is called. `None`: nobody named it, or a later version of
    /// Claude Code writes the name in another way.
    pub name: Option<String>,
    /// When something was said in it last, in seconds since 1970.
    pub last_used: i64,
    /// A program held it (`claude -p`), not a person: one of Storvald's
    /// chats, or a script's. Claude Code's own list leaves it out.
    pub is_a_programs: bool,
}

impl Kept {
    /// What its row says: its name, or when it was used last
    /// (`2026-12-18 22:14`).
    pub fn title(&self) -> String {
        self.name.clone().unwrap_or_else(|| on_this_clock(self.last_used).strftime("%Y-%m-%d %H:%M").to_string())
    }

    /// The date and the time it was used last, as a session's folder begins
    /// (`sessions::stamp_now`).
    pub fn stamp(&self) -> String {
        on_this_clock(self.last_used).strftime("%Y-%m-%d-%H%M").to_string()
    }
}

/// `seconds` since 1970 as the PC's own clock showed it.
fn on_this_clock(seconds: i64) -> jiff::ZonedDateTime {
    jiff::Timestamp::from_second(seconds).unwrap_or(jiff::Timestamp::UNIX_EPOCH).to_zoned_datetime(jiff::tz::TimeZone::system())
}

/// When a file was written last, in seconds since 1970.
fn seconds_of(written: SystemTime) -> i64 {
    written.duration_since(SystemTime::UNIX_EPOCH).map_or(0, |since| i64::try_from(since.as_secs()).unwrap_or(i64::MAX))
}

/// The folder in `claude_folder` the conversations of the project in
/// `project` lie in: the project's path, a dash for each sign that is no
/// letter from A to Z and no number.
pub fn folder_of_project(claude_folder: &Path, project: &Path) -> PathBuf {
    let mut name: String = String::new();
    for letter in as_on_disk(project).display().to_string().chars() {
        if letter.is_ascii_alphanumeric() {
            name.push(letter);
        } else {
            // Claude Code counts as JavaScript does: some signs are two.
            (0..letter.len_utf16()).for_each(|_| name.push('-'));
        }
    }
    claude_folder.join("projects").join(name)
}

/// The file of the conversation `id` of the project in `project`; `None` when
/// Claude Code keeps none: nothing was said in it, or it was deleted.
///
/// Gotcha: looks in every project's folder when it is not in this one's: a
/// very long path is cut there. An id is one conversation's on the whole PC.
pub fn file_of(claude_folder: &Path, project: &Path, id: &str) -> Option<PathBuf> {
    // It comes from a file in the project: it must not lead out of the
    // folder.
    if id.is_empty() || !id.chars().all(|letter| letter.is_ascii_alphanumeric() || letter == '-') {
        return None;
    }
    let name: String = format!("{id}.jsonl");
    let expected: PathBuf = folder_of_project(claude_folder, project).join(&name);
    if expected.is_file() {
        return Some(expected);
    }
    std::fs::read_dir(claude_folder.join("projects")).ok()?.filter_map(Result::ok).map(|entry| entry.path().join(&name)).find(|file| file.is_file())
}

/// The last `most` bytes of `file`, from the start of a line on, and whether
/// there is more before them.
fn end_of(file: &Path, most: u64) -> std::io::Result<(String, bool)> {
    let mut file: std::fs::File = std::fs::File::open(file)?;
    let length: u64 = file.seek(SeekFrom::End(0))?;
    let is_cut: bool = length > most;
    file.seek(SeekFrom::Start(length.saturating_sub(most)))?;
    let mut bytes: Vec<u8> = Vec::new();
    // Claude Code may write it meanwhile.
    file.take(most).read_to_end(&mut bytes)?;
    let text: String = String::from_utf8_lossy(&bytes).into_owned();
    Ok(match text.split_once('\n') {
        Some((_, whole)) if is_cut => (whole.to_string(), true),
        _ => (text, is_cut),
    })
}

/// What the end of a conversation's file says of it.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
struct About {
    name: Option<String>,
    is_a_programs: bool,
    /// Nothing was said in it.
    is_empty: bool,
}

/// Reads `About` from `end`, the end of a file; `is_cut`: it has more.
fn about(end: &str, is_cut: bool) -> About {
    let last_with = |word: &str| end.lines().rev().find(|line| line.contains(word)).and_then(|line| serde_json::from_str::<Value>(line).ok());
    let title = |kind: &str, field: &str| last_with(&format!("\"{kind}\"")).filter(|line| line["type"] == kind).and_then(|line| Some(line[field].as_str()?.trim().to_string())).filter(|name| !name.is_empty());
    About {
        // The person's own name for it, then the one Claude gave it.
        name: title("custom-title", "customTitle").or_else(|| title("ai-title", "aiTitle")),
        is_a_programs: last_with("\"entrypoint\"").is_some_and(|line| line["entrypoint"].as_str().is_some_and(|name| name.starts_with("sdk"))),
        is_empty: !is_cut && !end.contains("\"type\":\"user\""),
    }
}

/// Lists the conversations of one project again and again.
///
/// Needed because a look comes every two seconds: a file that was not written
/// since is not read again.
#[derive(Debug, Default)]
pub struct Conversations {
    read: HashMap<PathBuf, (u64, SystemTime, About)>,
}

impl Conversations {
    /// The conversations held in the project in `project`, the last used
    /// first, but those in `but`: they run, and are listed for that.
    pub fn of_project(&mut self, claude_folder: &Path, project: &Path, but: &HashSet<&str>) -> Vec<Kept> {
        let Ok(entries) = std::fs::read_dir(folder_of_project(claude_folder, project)) else { return Vec::new() };
        let mut kept: Vec<Kept> = Vec::new();
        for entry in entries.filter_map(Result::ok) {
            let path: PathBuf = entry.path();
            let Some(id) = path.file_stem().map(|id| id.to_string_lossy().into_owned()).filter(|id| path.extension().is_some_and(|ending| ending == "jsonl") && !but.contains(id.as_str())) else { continue };
            let Some((length, written)) = entry.metadata().ok().filter(std::fs::Metadata::is_file).and_then(|is| Some((is.len(), is.modified().ok()?))) else { continue };
            let known: Option<&About> = self.read.get(&path).filter(|(known_length, known_written, _)| (*known_length, *known_written) == (length, written)).map(|(_, _, about)| about);
            let about: About = match known {
                Some(about) => about.clone(),
                None => {
                    let about: About = end_of(&path, END_FOR_A_NAME).map(|(end, is_cut)| about(&end, is_cut)).unwrap_or_default();
                    self.read.insert(path, (length, written, about.clone()));
                    about
                }
            };
            if !about.is_empty {
                kept.push(Kept { id, name: about.name, last_used: seconds_of(written), is_a_programs: about.is_a_programs });
            }
        }
        kept.sort_by(|a, b| b.last_used.cmp(&a.last_used).then_with(|| a.id.cmp(&b.id)));
        kept
    }
}

/// What was said at the end of a conversation.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Talk {
    pub pieces: Vec<Piece>,
    /// More was said before.
    pub is_cut: bool,
}

/// How much of a file's end is read for its last answer. A picture Claude
/// looked at after it can be longer: more is read then (`END_FOR_THE_TALK`).
const END_FOR_AN_ANSWER: u64 = 256 * 1024;

/// Who answered last in a conversation.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LastAnswer {
    pub answerer: Answerer,
    /// How many tokens Claude has in its memory since. `None`: it summed the
    /// conversation up after that answer, and its file does not say how many
    /// are left.
    pub tokens: Option<u64>,
}

/// Reads who answered last in the conversation in `file`.
///
/// Returns `None` when nobody did, or a later version of Claude Code writes it
/// in another way.
pub fn last_answer_in(file: &Path) -> Option<LastAnswer> {
    [END_FOR_AN_ANSWER, END_FOR_THE_TALK].into_iter().find_map(|most| last_answer(&end_of(file, most).ok()?.0))
}

/// The same, in `lines` of the file.
fn last_answer(lines: &str) -> Option<LastAnswer> {
    let mut is_compacted: bool = false;
    for line in lines.lines().rev().filter(|line| line.contains("\"usage\"") || line.contains("compact_boundary")) {
        let Ok(line) = serde_json::from_str::<Value>(line) else { continue };
        if line["isSidechain"] == true {
            continue;
        }
        is_compacted |= line["subtype"] == "compact_boundary";
        // Claude Code's own words ("API Error") are `<synthetic>`.
        if let Some(model) = line["message"]["model"].as_str().filter(|model| line["type"] == "assistant" && !model.starts_with('<'))
            && let Some(tokens) = tokens_in(&line["message"]["usage"])
        {
            return Some(LastAnswer { answerer: Answerer { model: model.to_string(), effort: line["effort"].as_str().map(str::to_string) }, tokens: (!is_compacted).then_some(tokens) });
        }
    }
    None
}

/// Reads what was said at the end of the conversation in `file`, of the
/// project in `project`, as the chat of `session` keeps it.
///
/// Returns `None` when no word of it can be read.
pub fn talk_in(file: &Path, project: &Path, session: &str) -> Option<Talk> {
    let (end, is_cut): (String, bool) = end_of(file, END_FOR_THE_TALK).ok()?;
    let pieces: Vec<Piece> = pieces_of(&end, project, session);
    (!pieces.is_empty()).then_some(Talk { pieces, is_cut })
}

/// The pieces in `lines` of a conversation's file. Left out: what a helper
/// of Claude said, and what Claude Code itself told Claude.
fn pieces_of(lines: &str, project: &Path, session: &str) -> Vec<Piece> {
    let mut pieces: Vec<Piece> = Vec::new();
    let mut uses: HashMap<String, ToolCall> = HashMap::new();
    for line in lines.lines() {
        let Ok(line) = serde_json::from_str::<Value>(line) else { continue };
        let is_by_a_person_or_claude: bool = line["type"] == "user" || line["type"] == "assistant";
        if !is_by_a_person_or_claude || ["isSidechain", "isMeta", "isCompactSummary"].iter().any(|mark| line[mark] == true) {
            continue;
        }
        let at: String = line["timestamp"].as_str().and_then(|at| at.parse::<jiff::Timestamp>().ok()).map(|at| at.to_zoned_datetime(jiff::tz::TimeZone::system()).strftime("%Y-%m-%dT%H:%M:%S").to_string()).unwrap_or_default();
        let mut keep = |by: Author, text: String, whole: Option<WholeText>| {
            if !text.trim().is_empty() {
                pieces.push(Piece { at: at.clone(), by, text, pictures: Vec::new(), whole });
            }
        };
        let content: &Value = &line["message"]["content"];
        if line["type"] == "assistant" {
            for part in content.as_array().into_iter().flatten() {
                match part["type"].as_str() {
                    Some("text") => keep(Author::Claude, part["text"].as_str().unwrap_or_default().to_string(), None),
                    Some("tool_use") => {
                        uses.insert(part["id"].as_str().unwrap_or_default().to_string(), ToolCall { name: part["name"].as_str().unwrap_or_default().to_string(), input: part["input"].clone() });
                    }
                    _ => {}
                }
            }
            continue;
        }
        for part in content.as_array().into_iter().flatten().filter(|part| part["type"] == "tool_result") {
            let id: &str = part["tool_use_id"].as_str().unwrap_or_default();
            if let Some(call) = uses.remove(id) {
                let end = ToolEnd { text: text_in(&part["content"]), is_error: part["is_error"] == true, result: line["toolUseResult"].clone() };
                let (text, whole): (String, Option<WholeText>) = used(&call, &end, project, session, id);
                keep(Author::Tool, text, whole);
            }
        }
        let said: String = persons_words(&text_in(content));
        if said.starts_with(STOPPED) {
            keep(Author::Storvald, "Stopped.".to_string(), None);
        } else {
            keep(Author::You, said, None);
        }
    }
    pieces
}

/// What Claude Code writes as the person's words when they stopped Claude.
const STOPPED: &str = "[Request interrupted by user";

/// What Claude Code puts among the person's words, between tags: what an
/// editor shows, what a helper brought.
const NOT_THEIRS: [&str; 8] = ["system-reminder", "ide_opened_file", "ide_selection", "task-notification", "local-command-caveat", "local-command-stdout", "local-command-stderr", "command-message"];

/// What lies in `text` between `<tag>` and `</tag>`, from the start of the
/// first to the end of the second.
fn tagged<'a>(text: &'a str, tag: &str) -> Option<(std::ops::Range<usize>, &'a str)> {
    let (open, close): (String, String) = (format!("<{tag}>"), format!("</{tag}>"));
    let start: usize = text.find(&open)?;
    let inner: &str = &text[start + open.len()..];
    let length: usize = inner.find(&close)?;
    Some((start..start + open.len() + length + close.len(), &inner[..length]))
}

/// The person's own words in `text`: a command they gave as they typed it
/// (`/compact`), and nothing of what Claude Code added.
fn persons_words(text: &str) -> String {
    if let Some((_, command)) = tagged(text, "command-name") {
        let with: &str = tagged(text, "command-args").map_or("", |(_, with)| with);
        return format!("{} {}", command.trim(), with.trim()).trim().to_string();
    }
    let mut words: String = text.to_string();
    for tag in NOT_THEIRS {
        while let Some((place, _)) = tagged(&words, tag) {
            words.replace_range(place, "");
        }
    }
    words.trim().to_string()
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    /// A folder of the test's own, with a folder for a project in it.
    fn place(name: &str) -> (PathBuf, PathBuf) {
        let all: PathBuf = std::env::temp_dir().join(format!("storvald_conversations_{name}_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&all);
        let project: PathBuf = all.join("Moon_Lander 2");
        std::fs::create_dir_all(&project).expect("a folder for the test");
        (all, project)
    }

    fn write(folder: &Path, id: &str, lines: &[Value]) {
        std::fs::create_dir_all(folder).expect("the folder can be made");
        std::fs::write(folder.join(format!("{id}.jsonl")), lines.iter().map(|line| format!("{line}\n")).collect::<String>()).expect("the file can be written");
    }

    fn said(words: &str) -> Value {
        json!({ "type": "user", "timestamp": "2026-12-15T09:12:08.254Z", "entrypoint": "claude-vscode", "message": { "role": "user", "content": [{ "type": "text", "text": words }] } })
    }

    /// Red when a project's conversations are looked for in another folder
    /// than Claude Code writes them in, or a later version's lines empty the
    /// list.
    #[test]
    fn the_conversations_of_a_project_are_listed() {
        let (all, project): (PathBuf, PathBuf) = place("listed");
        let folder: PathBuf = folder_of_project(&all, &project);
        assert!(folder.file_name().expect("a name").to_string_lossy().ends_with("-Moon-Lander-2"), "{folder:?}");
        write(&folder, "named", &[said("hi"), json!({ "type": "ai-title", "aiTitle": "First" }), json!({ "type": "ai-title", "aiTitle": "Boss fight" }), json!({ "type": "of-a-later-version" })]);
        write(&folder, "renamed", &[said("hi"), json!({ "type": "custom-title", "customTitle": "Mine" }), json!({ "type": "ai-title", "aiTitle": "Claude's" })]);
        write(&folder, "nameless", &[said("hi")]);
        write(&folder, "by-a-program", &[json!({ "type": "user", "entrypoint": "sdk-cli", "message": { "content": "hi" } })]);
        write(&folder, "nothing-said", &[json!({ "type": "queue-operation" })]);
        write(&folder, "runs", &[said("hi")]);
        std::fs::write(folder.join("notes.txt"), "no conversation").expect("written");
        let mut conversations: Conversations = Conversations::default();
        let mut names = |but: &[&str]| -> Vec<(String, Option<String>)> {
            let mut kept: Vec<(String, Option<String>)> = conversations.of_project(&all, &project, &but.iter().copied().collect()).into_iter().filter(|kept| !kept.is_a_programs).map(|kept| (kept.id, kept.name)).collect();
            kept.sort();
            kept
        };
        let named = |id: &str, name: Option<&str>| (id.to_string(), name.map(str::to_string));
        let listed = [named("named", Some("Boss fight")), named("nameless", None), named("renamed", Some("Mine"))];
        assert_eq!(names(&["runs"]), listed);
        // One that was written since is read again.
        write(&folder, "nameless", &[said("hi"), json!({ "type": "ai-title", "aiTitle": "Menu" })]);
        assert_eq!(names(&["runs", "named", "renamed"]), [named("nameless", Some("Menu"))]);
        assert_eq!(Conversations::default().of_project(&all, &all.join("another"), &HashSet::new()), []);
        let _ = std::fs::remove_dir_all(&all);
    }

    #[test]
    fn a_conversation_is_found_by_its_id() {
        let (all, project): (PathBuf, PathBuf) = place("found");
        write(&folder_of_project(&all, &project), "a-1", &[said("hi")]);
        write(&all.join("projects").join("cut-short"), "b-2", &[said("hi")]);
        std::fs::write(all.join("secret.jsonl"), "").expect("written");
        assert!(file_of(&all, &project, "a-1").is_some() && file_of(&all, &project, "b-2").is_some());
        for id in ["c-3", "", "../../secret", "..\\..\\secret"] {
            assert_eq!(file_of(&all, &project, id), None, "{id}");
        }
        let _ = std::fs::remove_dir_all(&all);
    }

    /// A talk reads as one held in Storvald: the person's own words, Claude's,
    /// and a line for each tool; nothing a helper said or Claude Code added.
    #[test]
    fn a_talk_reads_as_a_chat_does() {
        let (all, project): (PathBuf, PathBuf) = place("talk");
        let claude = |part: Value| json!({ "type": "assistant", "timestamp": "2026-12-15T09:12:19.000Z", "message": { "content": [part] } });
        let lines: [Value; 11] = [
            json!({ "type": "user", "isMeta": true, "message": { "content": "Caveat" } }),
            json!({ "type": "user", "message": { "content": [{ "type": "text", "text": "<ide_opened_file>a.rs</ide_opened_file>" }, { "type": "text", "text": "Make it <b>fire</b>\n<system-reminder>x</system-reminder>" }] } }),
            claude(json!({ "type": "thinking", "thinking": "hm" })),
            claude(json!({ "type": "tool_use", "id": "t1", "name": "Bash", "input": { "command": "cargo test" } })),
            json!({ "type": "user", "toolUseResult": { "stdout": "ok" }, "message": { "content": [{ "type": "tool_result", "tool_use_id": "t1", "content": "ok" }] } }),
            json!({ "type": "assistant", "isSidechain": true, "message": { "content": [{ "type": "text", "text": "a helper" }] } }),
            claude(json!({ "type": "text", "text": "It fires." })),
            json!({ "type": "user", "message": { "content": "<command-name>/compact</command-name>\n<command-message>compact</command-message>\n<command-args>keep names</command-args>" } }),
            json!({ "type": "user", "message": { "content": "<local-command-stdout>Compacted</local-command-stdout>" } }),
            json!({ "type": "user", "isCompactSummary": true, "message": { "content": "This session is being continued" } }),
            json!({ "type": "user", "message": { "content": [{ "type": "text", "text": "[Request interrupted by user for tool use]" }] } }),
        ];
        let folder: PathBuf = folder_of_project(&all, &project);
        write(&folder, "a", &lines);
        let talk: Talk = talk_in(&folder.join("a.jsonl"), &project, "s").expect("it can be read");
        assert!(!talk.is_cut);
        let told: Vec<(Author, &str)> = talk.pieces.iter().map(|piece| (piece.by, piece.text.as_str())).collect();
        assert_eq!(told, [(Author::You, "Make it <b>fire</b>"), (Author::Tool, "Bash `cargo test` [show 1 line](</.storvald/sessions/s/said/cargo-test-t1.txt>)"), (Author::Claude, "It fires."), (Author::You, "/compact keep names"), (Author::Storvald, "Stopped.")]);
        assert!(talk.pieces[2].at.starts_with("2026-12-15T") || talk.pieces[2].at.starts_with("2026-12-14T"), "by this clock: {}", talk.pieces[2].at);
        write(&folder, "b", &[json!({ "type": "of-a-later-version", "words": "hi" })]);
        assert_eq!(talk_in(&folder.join("b.jsonl"), &project, "s"), None);
        let _ = std::fs::remove_dir_all(&all);
    }

    /// A chat at rest says who answered last and how full its memory was.
    ///
    /// Red when a helper's answer counts, or the words Claude Code puts in for
    /// an answer that failed, or a chat summed up since still says it is full.
    #[test]
    fn the_last_answer_says_who_gave_it() {
        let answer = |model: &str, tokens: u64, is_helper: bool| json!({ "type": "assistant", "isSidechain": is_helper, "effort": "high", "message": { "model": model, "content": [], "usage": { "input_tokens": 2, "cache_read_input_tokens": tokens, "output_tokens": 3 } } });
        let lines = |lines: &[Value]| lines.iter().map(|line| format!("{line}\n")).collect::<String>();
        let by_opus = |tokens: Option<u64>| Some(LastAnswer { answerer: Answerer { model: "claude-opus-5-6".to_string(), effort: Some("high".to_string()) }, tokens });
        let talk = [answer("claude-haiku-5-5", 10, false), answer("claude-opus-5-6", 90_000, false), answer("claude-haiku-5-5", 20, true), answer("<synthetic>", 0, false), said("and then")];
        assert_eq!(last_answer(&lines(&talk)), by_opus(Some(90_005)));
        let summed_up = json!({ "type": "system", "subtype": "compact_boundary", "compactMetadata": { "trigger": "manual", "preTokens": 90_005, "postTokens": 4_000 } });
        assert_eq!(last_answer(&lines(&[&talk[..], &[summed_up]].concat())), by_opus(None));
        assert_eq!(last_answer(&lines(&[said("hi")])), None);
    }

    /// The end of a long file starts at a whole line.
    #[test]
    fn the_end_of_a_long_file_is_read() {
        let (all, project): (PathBuf, PathBuf) = place("end");
        let file: PathBuf = project.join("long");
        std::fs::write(&file, "first line\nsecond ü\nthird\n").expect("written");
        assert_eq!(end_of(&file, 12).expect("read"), ("third\n".to_string(), true));
        assert!(!end_of(&file, 1_000).expect("read").1);
        let _ = std::fs::remove_dir_all(&all);
    }
}
