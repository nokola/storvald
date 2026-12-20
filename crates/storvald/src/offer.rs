//! What the person offers to Storvald: a rule, a fact or a skill of their
//! own that a later version carries for everyone who uses it
//! (docs/todo-claude.md/CL32).
//!
//! The set a version carries lies in the Storvald repository, in `system/`
//! of this crate. "Offer to Storvald" copies a file there, into the person's
//! own clone, where they look at the change and commit it. Nothing leaves
//! the PC by itself.
//!
//! While a version carries a file of the same name, the person's own rule or
//! skill takes its place (`OwnFile::in_place_of`), until it is moved out of
//! Claude Code's folder.

use std::path::{Path, PathBuf};

use crate::ai_files::{path_text, persons_level};
use crate::project_setup::copy_missing;
use crate::skills::Skill;
use crate::system_set::{SETS, carried_path};

/// The folder of the set, from the Storvald repository's.
const SET_FOLDER: &str = "crates/storvald/system";

/// The list of a memory folder's facts, no fact itself.
const MEMORY_INDEX: &str = "MEMORY.md";

/// What a file of the person's own is to Claude Code.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum OwnKind {
    /// Read at the start of every session.
    Rule,
    /// Something Claude learned: read when it looks it up.
    Fact,
    /// The `SKILL.md` of a skill.
    Skill,
}

impl OwnKind {
    /// What a sentence calls it.
    pub const fn name(self) -> &'static str {
        match self {
            OwnKind::Rule => "rule",
            OwnKind::Fact => "fact",
            OwnKind::Skill => "skill",
        }
    }
}

/// A rule, a fact or a skill in the person's own `.claude` folder.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct OwnFile {
    pub kind: OwnKind,
    /// The file's name (`code.md`); a skill's own (`doc`).
    pub name: String,
    file: PathBuf,
    /// The person's `.claude` folder.
    claude_folder: PathBuf,
}

/// Words in a file that may be the person's alone.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PrivatePart {
    /// The file's line, from 1.
    pub line: usize,
    pub words: String,
    /// What they look like (`an email address`).
    pub what: &'static str,
}

/// A file as it would go into the set. Nothing is written yet.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Offer {
    /// The folder of the Storvald repository.
    pub repository: PathBuf,
    /// Where it goes there (`crates/storvald/system/rules/code.md`).
    pub path: String,
    /// The text that is written.
    pub text: String,
    /// What the set has at `path` now.
    there: Option<String>,
    pub private: Vec<PrivatePart>,
    /// A fact's head stays here: the lines between its two `---`.
    pub loses_head: bool,
    /// How many more files the skill has: a version carries its `SKILL.md`
    /// alone.
    pub left_out: usize,
}

impl Offer {
    /// Whether the set has the same text already.
    pub fn is_there(&self) -> bool {
        self.there.as_ref() == Some(&self.text)
    }

    /// Whether it takes the place of another text.
    pub fn replaces(&self) -> bool {
        self.there.is_some() && !self.is_there()
    }

    /// Writes it into the repository's folder.
    ///
    /// Returns why not.
    pub fn copy(&self) -> Result<(), String> {
        let file: PathBuf = self.repository.join(&self.path);
        if let Some(folder) = file.parent() {
            std::fs::create_dir_all(folder).map_err(|e| format!("{}: {e}", folder.display()))?;
        }
        std::fs::write(&file, &self.text).map_err(|e| format!("{}: {e}", file.display()))
    }
}

impl OwnFile {
    /// The file at `path`, when it is one a version of Storvald can carry.
    ///
    /// `None` for a file in no `claude_folder`, for Storvald's own rules, for
    /// the list of a memory's facts, and for a fact in `memory/ai/private`:
    /// what is private there moves to `public` first, or stays.
    pub fn of(claude_folder: &Path, path: &str) -> Option<OwnFile> {
        let key: &str = path.strip_prefix(&path_text(claude_folder))?.strip_prefix('/')?;
        let (part, rest): (&str, &str) = key.split_once('/')?;
        let last: &str = rest.rsplit('/').next()?;
        let (kind, name): (OwnKind, &str) = match part {
            "rules" if !rest.starts_with("storvald/") => (OwnKind::Rule, last),
            "memory" if last != MEMORY_INDEX && !rest.starts_with("ai/private/") => (OwnKind::Fact, last),
            "skills" => (OwnKind::Skill, rest.strip_suffix("/SKILL.md").filter(|name| !name.contains('/'))?),
            _ => return None,
        };
        let is_markdown: bool = last.to_lowercase().ends_with(".md");
        is_markdown.then(|| OwnFile { kind, name: name.to_string(), file: PathBuf::from(path), claude_folder: claude_folder.to_path_buf() })
    }

    /// The text this version carries under the same name.
    pub fn carried(&self) -> Option<&'static str> {
        let set: &[(&str, &'static str)] = if self.kind == OwnKind::Skill { SETS.skills() } else { SETS.rules() };
        set.iter().find(|(name, _)| *name == self.name).map(|(_, text)| *text)
    }

    /// The path of the file Storvald carries that this one takes the place of:
    /// the rule or the skill of the same name.
    ///
    /// `None` for a fact too: Claude reads a fact when it looks it up and a rule
    /// in every session, so a fact cannot stand in for one.
    pub fn in_place_of(&self) -> Option<String> {
        self.carried().and_then(|_| carried_path(self.kind, &self.name))
    }

    /// Where the file is, as its row and its pane have it.
    pub fn path(&self) -> String {
        path_text(&self.file)
    }

    /// Whether `carried` says what this file says.
    pub fn is_carried_whole(&self) -> bool {
        self.carried().is_some_and(|carried| self.read().is_ok_and(|text| self.in_the_set(&text) == carried.replace("\r\n", "\n")))
    }

    fn read(&self) -> Result<String, String> {
        std::fs::read_to_string(&self.file).map(|text| text.replace("\r\n", "\n")).map_err(|e| format!("{}: {e}", self.file.display()))
    }

    /// What the set gets of `text`. A fact becomes a rule: its head goes,
    /// and it gets a title when it has none.
    ///
    /// Needed because the set has rules and skills alone: what Claude looks up
    /// by itself is its own memory's, which Storvald does not write into.
    fn in_the_set(&self, text: &str) -> String {
        if self.kind != OwnKind::Fact {
            return text.to_string();
        }
        let body: &str = text[head_of(text)..].trim();
        if body.starts_with("# ") { format!("{body}\n") } else { format!("# {}\n\n{body}\n", self.title()) }
    }

    /// The fact's title: what its folder's list calls it, else its file's
    /// name in words.
    fn title(&self) -> String {
        let listed = self.lists().into_iter().find_map(|(list, link)| {
            let text: String = std::fs::read_to_string(list).ok()?;
            let line: &str = text.lines().find(|line| line.contains(&link))?;
            Some(line[..line.find(&link)?].rsplit_once('[')?.1.to_string())
        });
        listed.unwrap_or_else(|| {
            let words: String = self.name.trim_end_matches(".md").replace(['-', '_'], " ");
            let first: usize = words.chars().next().map_or(0, char::len_utf8);
            words[..first].to_uppercase() + &words[first..]
        })
    }

    /// The lists that may name the fact, in the folders over it, each with
    /// the link it has there (`](fuel.md)`).
    fn lists(&self) -> Vec<(PathBuf, String)> {
        let memory: PathBuf = self.claude_folder.join("memory");
        let over = self.file.ancestors().skip(1).take_while(|folder| folder.starts_with(&memory));
        over.filter_map(|folder| Some((folder.join(MEMORY_INDEX), format!("]({})", path_text(self.file.strip_prefix(folder).ok()?))))).collect()
    }

    /// The file as it would go into the set of the Storvald repository in
    /// `repository`. `names`: words that name the person (`names_of_person`).
    ///
    /// Returns why it cannot, in words for the person.
    pub fn offer(&self, repository: &Path, names: &[String]) -> Result<Offer, String> {
        let text: String = self.read()?;
        let (path, mut left_out): (String, usize) = if self.kind == OwnKind::Skill {
            // The build reads its head: one it cannot read would break it.
            let skill: Skill = Skill::parse(&text).map_err(|why| format!("Storvald cannot carry this skill: {why}."))?;
            if skill.name != self.name {
                return Err(format!("Storvald cannot carry this skill: its head calls it `{}`, its folder `{}`.", skill.name, self.name));
            }
            (format!("{SET_FOLDER}/skills/{}/SKILL.md", self.name), self.file.parent().map_or(0, files_under))
        } else {
            (format!("{SET_FOLDER}/rules/{}", self.name), 0)
        };
        left_out = left_out.saturating_sub(1);
        let there: Option<String> = std::fs::read_to_string(repository.join(&path)).ok().map(|text| text.replace("\r\n", "\n"));
        // The head of a fact stays behind, with what is in it.
        let head: usize = if self.kind == OwnKind::Fact { text[..head_of(&text)].lines().count() } else { 0 };
        let private: Vec<PrivatePart> = private_parts(&text, names).into_iter().filter(|part| part.line > head).collect();
        Ok(Offer { repository: repository.to_path_buf(), path, text: self.in_the_set(&text), there, private, loses_head: head > 0, left_out })
    }

    /// Moves the file, or the skill's whole folder, out of Claude Code's
    /// folder into `removed/<stamp>` of `data_folder`, Storvald's own, with
    /// the line its memory's list has of it.
    ///
    /// Needed as a move: the person's words are the person's, and it may be
    /// wanted back.
    ///
    /// Returns where it is now, or why it could not be moved.
    pub fn remove(&self, data_folder: &Path, stamp: &str) -> Result<PathBuf, String> {
        let moved: &Path = if self.kind == OwnKind::Skill { self.file.parent().ok_or("a skill lies in a folder")? } else { &self.file };
        let key: &Path = moved.strip_prefix(&self.claude_folder).map_err(|e| e.to_string())?;
        let to: PathBuf = data_folder.join("removed").join(stamp).join(key);
        let folder: &Path = to.parent().unwrap_or(data_folder);
        std::fs::create_dir_all(folder).map_err(|e| format!("{}: {e}", folder.display()))?;
        let said = |e: std::io::Error| format!("{}: {e}", moved.display());
        if self.kind == OwnKind::Skill {
            copy_missing(moved, &to)?;
            std::fs::remove_dir_all(moved).map_err(said)?;
        } else {
            std::fs::copy(moved, &to).map_err(said)?;
            std::fs::remove_file(moved).map_err(said)?;
        }
        if self.kind == OwnKind::Fact {
            self.take_off_the_lists(&data_folder.join("removed").join(stamp))?;
        }
        Ok(to)
    }

    /// Takes the fact's line out of its memory's lists, into lists at the
    /// same places in `kept`.
    fn take_off_the_lists(&self, kept: &Path) -> Result<(), String> {
        for (list, link) in self.lists() {
            let Ok(text) = std::fs::read_to_string(&list) else { continue };
            let (of_it, others): (Vec<&str>, Vec<&str>) = text.split_inclusive('\n').partition(|line| line.contains(&link));
            if of_it.is_empty() {
                continue;
            }
            let kept: PathBuf = kept.join(list.strip_prefix(&self.claude_folder).map_err(|e| e.to_string())?);
            let kept_until_now: String = std::fs::read_to_string(&kept).unwrap_or_default();
            for (file, lines) in [(&kept, kept_until_now + &of_it.concat()), (&list, others.concat())] {
                std::fs::write(file, lines).map_err(|e| format!("{}: {e}", file.display()))?;
            }
        }
        Ok(())
    }
}

/// The person's own rules and skills in their `claude_folder` that take the
/// place of one Storvald carries (`OwnFile::in_place_of`).
pub fn own_versions(claude_folder: &Path) -> Vec<OwnFile> {
    persons_level(claude_folder).files().filter_map(|file| OwnFile::of(claude_folder, &file.path)).filter(|own| own.in_place_of().is_some()).collect()
}

/// How many bytes of `text` its head takes: what is between two `---` lines
/// at its start, and both. 0 for a text with none.
fn head_of(text: &str) -> usize {
    let Some(rest) = text.strip_prefix("---\n") else { return 0 };
    rest.find("\n---\n").map_or(0, |end| "---\n".len() + end + "\n---\n".len())
}

/// How many files lie in `folder`, at any depth.
fn files_under(folder: &Path) -> usize {
    let Ok(entries) = std::fs::read_dir(folder) else { return 0 };
    entries.filter_map(Result::ok).map(|entry| if entry.file_type().is_ok_and(|is| is.is_dir()) { files_under(&entry.path()) } else { 1 }).sum()
}

/// The Storvald repository's folder on this PC: the first of `projects` that
/// is it, or lies in it.
pub fn storvald_among<'a>(projects: impl Iterator<Item = &'a Path>) -> Option<PathBuf> {
    projects.flat_map(Path::ancestors).find(|folder| folder.join(SET_FOLDER).is_dir()).map(Path::to_path_buf)
}

/// The words that name the person on this PC: the name they sign in with,
/// and the name and the email Git writes into their commits.
pub fn names_of_person() -> Vec<String> {
    let home: Option<PathBuf> = std::env::home_dir();
    let git: String = home.and_then(|home| std::fs::read_to_string(home.join(".gitconfig")).ok()).unwrap_or_default();
    let of_git = git.lines().filter_map(|line| line.split_once('=')).filter(|(key, _)| matches!(key.trim(), "name" | "email")).map(|(_, value)| value.trim().trim_matches('"').to_string());
    let mut names: Vec<String> = ["USERNAME", "USER"].iter().filter_map(|name| std::env::var(name).ok()).chain(of_git).filter(|name| name.chars().count() > 2).collect();
    names.sort();
    names.dedup();
    names
}

/// What in `text` may be the person's alone: their names (`names`), an email
/// address, a folder of one PC, a key.
///
/// Gotcha: it knows how those four look, and nothing of what is private for
/// another reason, so the person reads the file as well.
pub fn private_parts(text: &str, names: &[String]) -> Vec<PrivatePart> {
    let mut parts: Vec<PrivatePart> = Vec::new();
    for (at, line) in text.lines().enumerate() {
        let mut add = |words: &str, what: &'static str| {
            let part: PrivatePart = PrivatePart { line: at + 1, words: words.to_string(), what };
            if !parts.contains(&part) {
                parts.push(part);
            }
        };
        if line.contains("PRIVATE KEY-----") {
            add(line.trim(), "a key");
        }
        for word in line.split(|c: char| c.is_whitespace() || "`\"'<>()[]{},;|*".contains(c)) {
            let word: &str = word.trim_end_matches(['.', ':', '!', '?']);
            if is_email(word) {
                add(word, "an email address");
            } else if is_path_of_a_pc(word) {
                add(word, "a folder of one PC");
            } else if is_key(word) {
                add(word, "a key");
            }
        }
        for name in names {
            // The repository's own address may have it.
            let words: String = line.split_whitespace().filter(|word| !word.contains("://")).collect::<Vec<_>>().join(" ");
            if has_name(&words, name) {
                add(name, "your name");
            }
        }
    }
    parts
}

fn is_email(word: &str) -> bool {
    let Some((name, host)) = word.trim_start_matches("mailto:").rsplit_once('@') else { return false };
    let Some((before, ending)) = host.rsplit_once('.') else { return false };
    // Git's own sign-in, and an address nobody reads.
    !["", "git", "noreply"].contains(&name) && before.starts_with(|c: char| c.is_ascii_alphanumeric()) && ending.len() > 1 && ending.chars().all(|c| c.is_ascii_alphabetic())
}

/// `C:\games`, `d:/repos`, `/home/anna`, `\Users\anna`.
fn is_path_of_a_pc(word: &str) -> bool {
    let bytes: &[u8] = word.as_bytes();
    // `src/home/main.rs` and `https://` have a letter before it.
    let begins = |at: usize| at == 0 || !bytes[at - 1].is_ascii_alphanumeric();
    let has_drive: bool = bytes.windows(4).enumerate().any(|(at, four)| begins(at) && four[0].is_ascii_alphabetic() && four[1] == b':' && matches!(four[2], b'\\' | b'/') && (four[3].is_ascii_alphanumeric() || b"_@$%\\".contains(&four[3])));
    let has_home: bool = ["/home/", "/Users/", "\\Users\\"].iter().any(|start| word.find(start).is_some_and(|at| begins(at) && word.len() > at + start.len()));
    has_drive || has_home
}

/// A long run of letters of both sizes and numbers, or one that begins as
/// the keys of a known service do.
fn is_key(word: &str) -> bool {
    let has_start: bool = ["sk-", "ghp_", "github_pat_", "AKIA", "xoxb-", "AIza"].iter().any(|start| word.starts_with(start) && word.len() > start.len() + 12);
    let is_mixed = |run: &str| run.len() >= 20 && run.chars().filter(char::is_ascii_digit).count() > 2 && run.contains(|c: char| c.is_ascii_uppercase()) && run.contains(|c: char| c.is_ascii_lowercase());
    has_start || word.split(|c: char| !c.is_ascii_alphanumeric()).any(is_mixed)
}

/// Whether `words` has `name` as a word of its own, in letters of any size.
fn has_name(words: &str, name: &str) -> bool {
    let (words, name): (String, String) = (words.to_lowercase(), name.to_lowercase());
    words.match_indices(&name).any(|(at, _)| !words[..at].ends_with(char::is_alphanumeric) && !words[at + name.len()..].starts_with(char::is_alphanumeric))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::system_set::{RULES, SKILLS};

    /// A folder of the test's own with `files` in it.
    fn place(name: &str, files: &[(&str, &str)]) -> PathBuf {
        let folder: PathBuf = std::env::temp_dir().join(format!("storvald_offer_{name}_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&folder);
        for (file, text) in files {
            let file: PathBuf = folder.join(file);
            std::fs::create_dir_all(file.parent().expect("in a folder")).expect("the folder can be made");
            std::fs::write(file, text).expect("the file can be written");
        }
        folder
    }

    fn own(claude_folder: &Path, key: &str) -> Option<OwnFile> {
        OwnFile::of(claude_folder, &format!("{}/{key}", path_text(claude_folder)))
    }

    #[test]
    fn what_can_be_offered() {
        let claude: &Path = Path::new("/games/.claude");
        let is = |key: &str| own(claude, key).map(|own| (own.kind, own.name));
        assert_eq!(is("rules/human/code.md"), Some((OwnKind::Rule, "code.md".to_string())));
        assert_eq!(is("rules/code.md"), Some((OwnKind::Rule, "code.md".to_string())));
        assert_eq!(is("memory/ai/public/fuel.md"), Some((OwnKind::Fact, "fuel.md".to_string())));
        assert_eq!(is("skills/land/SKILL.md"), Some((OwnKind::Skill, "land".to_string())));
        for not in ["rules/storvald/treat-repos-as-public.md", "memory/ai/public/MEMORY.md", "memory/ai/private/phone.md", "CLAUDE.md", "skills/land/more/SKILL.md", "skills/land/notes.md", "rules/code.txt"] {
            assert_eq!(is(not), None, "{not}");
        }
        assert_eq!(OwnFile::of(claude, ".claude/rules/human/code.md"), None, "a project's own");
    }

    /// A rule goes as it is, a fact without its head and with the title its
    /// list gives it, a skill as it is. What is there already is told.
    #[test]
    fn an_offer_is_a_file_of_the_set() {
        let folder: PathBuf = place("offer", &[
            ("repo/crates/storvald/system/rules/code.md", "# Old"),
            ("repo/crates/storvald/system/rules/same.md", "# Same\r\n"),
            ("repo/docs/a.md", ""),
            ("claude/rules/human/code.md", "# Code\r\n\r\nShort.\r\n"),
            ("claude/rules/same.md", "# Same\n"),
            ("claude/memory/ai/public/fuel.md", "---\nname: fuel\ndescription: mail anna@example.com\n---\n\nFuel runs out at 3 seconds.\nAsk anna@example.com.\n"),
            ("claude/memory/ai/public/dry-run.md", "# A dry run\n\nFirst."),
            ("claude/memory/ai/public/last_stage.md", "Goes last."),
            ("claude/memory/ai/public/MEMORY.md", "- [Fuel: short](fuel.md) - open for the tank\n- [Dry](dry-run.md) - x\n"),
            ("claude/skills/land/SKILL.md", "---\nname: land\ndescription: Land.\n---\n\nSlowly.\n"),
            ("claude/skills/land/more/notes.md", "x"),
            ("claude/skills/bad/SKILL.md", "Slowly."),
            ("claude/skills/moved/SKILL.md", "---\nname: land\ndescription: Land.\n---\n"),
        ]);
        let (claude, repo): (PathBuf, PathBuf) = (folder.join("claude"), folder.join("repo"));
        assert_eq!(storvald_among([folder.as_path(), &repo.join("docs")].into_iter()), Some(repo.clone()), "a folder of it was opened");
        assert_eq!(storvald_among([folder.as_path()].into_iter()), None);
        let offer = |key: &str| own(&claude, key).expect("one of the person's").offer(&repo, &[]);

        let code: Offer = offer("rules/human/code.md").expect("a rule");
        assert_eq!((code.path.as_str(), code.text.as_str(), code.replaces(), code.is_there()), ("crates/storvald/system/rules/code.md", "# Code\n\nShort.\n", true, false));
        code.copy().expect("written");
        assert_eq!(std::fs::read_to_string(repo.join(&code.path)).expect("there"), "# Code\n\nShort.\n");
        assert!(offer("rules/human/code.md").expect("a rule").is_there() && offer("rules/same.md").expect("a rule").is_there());

        let fuel: Offer = offer("memory/ai/public/fuel.md").expect("a fact");
        assert_eq!((fuel.path.as_str(), fuel.text.as_str()), ("crates/storvald/system/rules/fuel.md", "# Fuel: short\n\nFuel runs out at 3 seconds.\nAsk anna@example.com.\n"));
        assert_eq!(fuel.private, [PrivatePart { line: 7, words: "anna@example.com".to_string(), what: "an email address" }], "its head stays here");
        assert!(!fuel.replaces() && !fuel.is_there() && fuel.loses_head && !code.loses_head);
        assert_eq!(offer("memory/ai/public/dry-run.md").expect("a fact").text, "# A dry run\n\nFirst.\n");
        assert_eq!(offer("memory/ai/public/last_stage.md").expect("a fact").text, "# Last stage\n\nGoes last.\n");

        let land: Offer = offer("skills/land/SKILL.md").expect("a skill");
        assert_eq!((land.path.as_str(), land.left_out), ("crates/storvald/system/skills/land/SKILL.md", 1));
        land.copy().expect("its folder is made");
        assert_eq!(offer("skills/bad/SKILL.md"), Err("Storvald cannot carry this skill: the file does not start with a `---` line.".to_string()));
        assert_eq!(offer("skills/moved/SKILL.md"), Err("Storvald cannot carry this skill: its head calls it `land`, its folder `moved`.".to_string()), "the build would stop on it");
        let _ = std::fs::remove_dir_all(&folder);
    }

    #[test]
    fn what_looks_private_is_found() {
        let names: [String; 2] = ["Anna Berg", "annab"].map(str::to_string);
        let found = |text: &str| private_parts(text, &names).into_iter().map(|part| format!("{} {}: {}", part.line, part.what, part.words)).collect::<Vec<_>>();
        assert_eq!(found("Mail\n<anna@example.com>, or anna@example.com."), ["2 an email address: anna@example.com"]);
        assert_eq!(found("In `D:\\games\\moon`, (c:/repos/x) or file:///C:/a"), ["1 a folder of one PC: D:\\games\\moon", "1 a folder of one PC: c:/repos/x", "1 a folder of one PC: file:///C:/a"]);
        assert_eq!(found("/home/kim/x and C:\\Users\\kim"), ["1 a folder of one PC: /home/kim/x", "1 a folder of one PC: C:\\Users\\kim"]);
        assert_eq!(found("ghp_16C7e42F292c6912E7 and aB3dE6gH9jK2mN5pQ8sT"), ["1 a key: ghp_16C7e42F292c6912E7", "1 a key: aB3dE6gH9jK2mN5pQ8sT"]);
        assert_eq!(found("anna berg said\nANNAB, not annabel"), ["1 your name: Anna Berg", "2 your name: annab"]);
        let fine = "Clone https://github.com/annab/moon or git@github.com:moon, see https://example.com/home/x/ and `src/home/main.rs`.\nCo-Authored-By: <noreply@example.com>, commit 97ce015d8a0b1c2d3e4f5a6b7c8d9e0f1a2b3c4d, `Color_Straight_Srgb_4xU8_RGBA`, 12:30, a drive `C:`, @example.com";
        assert_eq!(found(fine), [""; 0]);
    }

    /// What leaves Claude Code's folder is kept, a fact with its line of the
    /// list, a skill with all its files.
    #[test]
    fn what_is_removed_is_kept() {
        let folder: PathBuf = place("removed", &[
            ("claude/rules/human/code.md", "# Code"),
            ("claude/memory/ai/public/stages/fuel.md", "Fuel."),
            ("claude/memory/ai/public/dry.md", "Dry."),
            ("claude/memory/ai/public/MEMORY.md", "# Facts\n- [Fuel](stages/fuel.md) - x\n- [Dry](dry.md) - y\n"),
            ("claude/skills/land/SKILL.md", "---\n"),
            ("claude/skills/land/more/notes.md", "x"),
        ]);
        let (claude, data): (PathBuf, PathBuf) = (folder.join("claude"), folder.join("data"));
        let remove = |key: &str| own(&claude, key).expect("one of the person's").remove(&data, "2026-12-18-2214").expect("moved");
        let read = |file: PathBuf| std::fs::read_to_string(file).expect("there");
        let removed: PathBuf = data.join("removed/2026-12-18-2214");
        assert_eq!(remove("rules/human/code.md"), removed.join("rules/human/code.md"));
        assert_eq!(read(removed.join("rules/human/code.md")), "# Code");
        assert!(!claude.join("rules/human/code.md").exists());

        remove("memory/ai/public/stages/fuel.md");
        assert_eq!(read(claude.join("memory/ai/public/MEMORY.md")), "# Facts\n- [Dry](dry.md) - y\n");
        assert_eq!(read(removed.join("memory/ai/public/MEMORY.md")), "- [Fuel](stages/fuel.md) - x\n");
        remove("memory/ai/public/dry.md");
        assert_eq!(read(removed.join("memory/ai/public/MEMORY.md")), "- [Fuel](stages/fuel.md) - x\n- [Dry](dry.md) - y\n", "both of one minute");

        remove("skills/land/SKILL.md");
        assert!(!claude.join("skills/land").exists());
        assert_eq!(read(removed.join("skills/land/more/notes.md")), "x");
        let _ = std::fs::remove_dir_all(&folder);
    }

    /// What every version carries holds nothing of one person.
    #[test]
    fn the_set_holds_nothing_private() {
        for (name, text) in RULES.iter().chain(SKILLS) {
            assert_eq!(private_parts(text, &[]), [], "{name}");
        }
    }
}
