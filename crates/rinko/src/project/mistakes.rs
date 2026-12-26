//! What does not compile, and where: as rust-analyzer says it in an editor.

mod macros;
mod names;

use std::path::{Path, PathBuf};

use base_db::Crate;
use hir_def::nameres::crate_def_map;
use hir_def::nameres::diagnostics::DefDiagnosticKind;
use hir_def::src::{HasSource, use_tree_to_ast};
use hir_def::{DefWithBodyId, Lookup};
use hir_expand::{ErasedAstId, FileRange, InFile, MacroCallKind};
use ide_db::RootDatabase;
use ide_db::assists::AssistResolveStrategy;
use ide_db::Severity;
use ide_diagnostics::{Diagnostic, DiagnosticsConfig};
pub use rinko_talk::{Mistake, MistakeKind};
use rustc_hash::FxHashMap;
use span::Edition;
use syntax::{AstNode, SyntaxKind, SyntaxNode, TextRange, TextSize};
use vfs::FileId;

use super::failed::Failed;
use super::files::{Absent, Files};
use super::libraries::Lack;
use super::sources::{db_text, parsed};
use crate::build::text_of_macro;
use crate::refusal::{self, Refusal, caught, cut, lacks_trait, other_argument_count};
use crate::steps::Gap;
use crate::world::{InSection, World, call_written_at, start_of, start_of_item, written_at};
use macros::wrong_macros;
use names::{Lost, Names};

/// Of the first thing that stopped Rinko.
fn kind_of(why: &Refusal) -> MistakeKind {
    if why.is_mistake { MistakeKind::Waits } else { MistakeKind::Limit }
}

/// By their places, none twice, and with types as rustc shows them: `Vec<Moon>`
/// for `Vec<Moon, Global>`.
pub fn in_order(mut mistakes: Vec<Mistake>) -> Vec<Mistake> {
    mistakes.iter_mut().for_each(|one| one.text = one.text.replace(", RandomState", "").replace(", Global>", ">"));
    // Those of a function first: they say more than the same without it.
    mistakes.sort_by(|a, b| (a.place(), a.function.is_none()).cmp(&(b.place(), b.function.is_none())));
    mistakes.dedup_by(|a, b| a.place() == b.place());
    mistakes
}

/// The mistakes of a file that keep its text from being read as Rust.
///
/// Returns each with its place in bytes.
pub fn in_syntax(db: &RootDatabase, files: &Files, file: FileId) -> Vec<(TextRange, Mistake)> {
    let found: Vec<Diagnostic> = ide_diagnostics::syntax_diagnostics(db, &config(), file);
    found.into_iter().map(|one| (one.range.range, mistake_of(db, files, &one, None))).collect()
}

/// What rust-analyzer finds wrong in the code of a file.
fn in_code(db: &RootDatabase, file: FileId) -> Vec<Diagnostic> {
    // It compares types there, and panics when no database is attached. A debug
    // build of it also does at a mistake in what a macro of `std` wrote.
    caught(|| Ok(hir::attach_db(db, || ide_diagnostics::semantic_diagnostics(db, &config(), &AssistResolveStrategy::None, file)))).unwrap_or_default()
}

/// What to tell about code that could not be made.
///
/// Each body gets what rust-analyzer finds wrong in it, and the names in it that
/// stand for nothing. Where that explains nothing also those in what the body goes
/// by. `why` alone, which names the first thing that stopped Rinko, where there is
/// no such name either.
pub fn of_failed(db: &RootDatabase, files: &Files, live: &[Crate], failed: &[&Failed]) -> Vec<Mistake> {
    let mut mistakes: Vec<Mistake> = Vec::new();
    let mut of_files: FxHashMap<FileId, Vec<Diagnostic>> = FxHashMap::default();
    let mut names = Names::new(db, live);
    let mut lacks_function: bool = false;
    for one in failed {
        let Some((place, (file, range))) = one.place.and_then(|place| Some((place, place_of(db, place)?))) else {
            if one.is_needed {
                mistakes.push(Mistake { file: PathBuf::new(), line: 0, column: 0, text: one.why.what.clone(), function: Some(one.name.clone()), kind: kind_of(&one.why) });
            }
            continue;
        };
        let mut found: Vec<&Diagnostic> = Vec::new();
        if one.is_live && one.why.is_mistake {
            let all: &Vec<Diagnostic> = of_files.entry(file).or_insert_with(|| in_code(db, file));
            found.extend(all.iter().filter(|it| it.severity == Severity::Error && it.range.file_id == file && range.contains_range(it.range.range)));
        }
        // A type without a trait or a method.
        lacks_function |= found.iter().any(|it| matches!(it.code.as_str(), "E0277" | "E0599"));
        let has_cause: bool = found.iter().any(|it| !is_unknown_type(it));
        // It panics about an item that is gone.
        let lost: Vec<Lost> = caught(|| Ok(names.lost_in(place, !has_cause))).unwrap_or_default();
        if has_cause || !lost.is_empty() {
            found.retain(|it| !is_unknown_type(it));
        }
        if lost.is_empty() && found.is_empty() && one.is_needed {
            let at: u32 = u32::from(range.start()).wrapping_add(one.why.span.start);
            let (line, column) = line_and_column(db, file, at);
            mistakes.push(Mistake { file: files.get(file).path.clone(), line, column, text: one.why.what.clone(), function: Some(one.name.clone()), kind: kind_of(&one.why) });
        }
        mistakes.extend(found.into_iter().map(|it| mistake_of(db, files, it, Some(&one.name))));
        mistakes.extend(lost.into_iter().filter(|it| !it.is_of_use).map(|it| {
            let function: Option<&str> = it.is_own.then_some(one.name.as_str());
            mistake_of_lost(db, files, it, function)
        }));
    }
    if lacks_function {
        let lost: Vec<Lost> = caught(|| Ok(names.lost_in_impls())).unwrap_or_default();
        mistakes.extend(lost.into_iter().filter(|it| !it.is_of_use).map(|it| mistake_of_lost(db, files, it, None)));
    }
    mistakes
}

fn mistake_of_lost(db: &RootDatabase, files: &Files, lost: Lost, function: Option<&str>) -> Mistake {
    let (line, column) = line_and_column(db, lost.file, lost.range.start().into());
    Mistake { line, column, function: function.map(str::to_string), ..Mistake::of_file(&files.get(lost.file).path, lost.text) }
}

/// "type annotations needed": also what a name that stands for nothing leads to.
fn is_unknown_type(found: &Diagnostic) -> bool {
    found.code.as_str() == "E0282"
}

/// What to tell about code that runs and lacks something (`Made::gaps`).
pub fn of_gaps<'a>(db: &RootDatabase, files: &Files, gaps: impl Iterator<Item = (ErasedAstId, &'a Gap)>) -> Vec<Mistake> {
    // Of an item that is gone from the source old code may still need the body.
    let told = |(item, gap): (ErasedAstId, &Gap)| {
        let (file, start) = caught(|| Ok(start_of_item(db, item))).ok()?;
        let (line, column) = line_and_column(db, file, start.wrapping_add(gap.span.start));
        Some(Mistake { line, column, kind: MistakeKind::Runs, ..Mistake::of_file(&files.get(file).path, gap.text.to_string()) })
    };
    gaps.filter_map(told).collect()
}

/// What to tell about statics of the program that Rinko does not do with what a system
/// or a linker does (`InSection::refused`).
pub fn of_sections(db: &RootDatabase, files: &Files, world: &World<'_>, program: Crate) -> Vec<Mistake> {
    let all: Vec<&InSection> = world.in_sections(program);
    let told = |one: &InSection| {
        let text: String = one.refused(world, &all)?;
        let (file, start) = start_of_item(db, one.id.lookup(db).id.erase());
        let (line, column) = line_and_column(db, file, start);
        Some(Mistake { line, column, kind: MistakeKind::Limit, ..Mistake::of_file(&files.get(file).path, text) })
    };
    all.iter().copied().filter_map(told).collect()
}

/// What to tell about a C library that the program can't have.
pub fn of_lack(db: &RootDatabase, files: &Files, Lack { place: (file, start), text, kind }: &Lack) -> Mistake {
    let (line, column) = line_and_column(db, *file, *start);
    Mistake { line, column, kind: *kind, ..Mistake::of_file(&files.get(*file).path, text.clone()) }
}

/// `mod name;` without a file, and a macro among items that is not there or can't write
/// anything. `has_failed`: also a name in a `use` or a macro's that leads nowhere.
pub fn of_modules(db: &RootDatabase, files: &Files, live: &[Crate], has_failed: bool) -> Vec<Mistake> {
    let mut mistakes: Vec<Mistake> = Vec::new();
    let mut wrong_calls: Vec<(FileRange, String)> = Vec::new();
    let file_of = |file: hir_expand::HirFileId| file.file_id().map(|file| file.file_id(db));
    // Not from `in_code`, which works out every body of the file.
    let unresolved = |file: FileId, node: &SyntaxNode, what: &str| {
        let text: String = with_source(db_text(db, file), node.text_range(), what.to_string());
        mistake_at(db, files, file, node.text_range().start().into(), text)
    };
    for one in live.iter().flat_map(|krate| crate_def_map(db, *krate).diagnostics()) {
        match &one.kind {
            DefDiagnosticKind::UnresolvedModule { ast, candidates } => {
                let Some(file) = file_of(ast.file_id) else { continue };
                let at: TextRange = ast.to_node(db).syntax().text_range();
                let names: Vec<String> = candidates.iter().map(|name| format!("`{name}`")).collect();
                mistakes.push(mistake_at(db, files, file, at.start().into(), format!("this module has no file {}", names.join(" or "))));
            }
            // An attribute that rust-analyzer does not know can be a new one of Rust.
            DefDiagnosticKind::UnresolvedMacroCall { ast: MacroCallKind::Attr { .. }, .. } => {}
            DefDiagnosticKind::UnresolvedMacroCall { ast, path } => {
                wrong_calls.push((call_written_at(db, ast), format!("unresolved macro `{}`", path.display(db, Edition::LATEST))));
            }
            DefDiagnosticKind::MacroError { ast, err, .. } => {
                let (file, start) = start_of_item(db, ast.map(|id| id.erase()));
                mistakes.extend(text_of_macro(db, err).map(|text| mistake_at(db, files, file, start, text)));
            }
            DefDiagnosticKind::UnresolvedExternCrate { ast } if has_failed => {
                mistakes.extend(file_of(ast.file_id).map(|file| unresolved(file, ast.to_node(db).syntax(), "unresolved extern crate")));
            }
            DefDiagnosticKind::UnresolvedImport { id, index } if has_failed => {
                mistakes.extend(file_of(id.file_id).map(|file| unresolved(file, use_tree_to_ast(db, *id, *index).syntax(), "unresolved import")));
            }
            _ => {}
        }
    }
    wrong_calls.extend(live.iter().flat_map(|krate| wrong_macros(db, *krate)).map(|(call, why)| (written_at(db, *call), why.clone())));
    mistakes.extend(wrong_calls.into_iter().map(|(place, text)| mistake_at(db, files, place.file_id.file_id(db), place.range.start().into(), text)));
    mistakes
}

/// A file that source names and that is not there, with the place of the name.
/// `None`: it is there now, or the place is in a comment, or in something that
/// is not always part of the program.
pub fn of_absent(db: &RootDatabase, files: &Files, file: FileId, absent: &Absent) -> Option<(TextRange, Mistake)> {
    // Before the file is read as Rust: one of a test is in no program.
    let is_module: bool = hir::Semantics::new(db).file_to_module_defs(file).next().is_some();
    let is_there: bool = files.find(&absent.path).is_some_and(|id| !files.is_gone(id)) || (absent.is_bytes && files.takes_in(&absent.path));
    if is_there || !is_module {
        return None;
    }
    let is_code = |kind: SyntaxKind| !matches!(kind, SyntaxKind::COMMENT | SyntaxKind::INNER_DOC_COMMENT | SyntaxKind::OUTER_DOC_COMMENT | SyntaxKind::STRING);
    let token = parsed(db, file).syntax().token_at_offset(absent.at.into()).right_biased().filter(|token| is_code(token.kind()))?;
    let is_optional = |node: SyntaxNode| node.children().filter(|child| child.kind() == SyntaxKind::ATTR).any(|attribute| attribute.to_string().contains("cfg"));
    if token.parent_ancestors().any(is_optional) {
        return None;
    }
    let (line, column) = line_and_column(db, file, absent.at);
    Some((token.text_range(), Mistake { line, column, ..Mistake::of_file(&files.get(file).path, refusal::no_file(&absent.path)) }))
}

/// What cargo, rustc or a build script says is wrong: at least one.
///
/// `folder`: where the paths it names begin. `manifest`: the file it is about
/// when it names none.
pub fn of_cargo(said: &str, folder: &Path, manifest: &Path) -> Vec<Mistake> {
    // `ui/menu.gogo:12: error G2041: …`, `src/x.c:3:5: error: …`,
    // `assets/moon.png: error A0010: …`, and `words.txt: …`.
    let in_file = |line: &str| {
        let line: &str = line.trim();
        let Some((place, text)) = line.split_once(": error ").or_else(|| line.split_once(": error: ")) else {
            let (file, text) = line.split_once(": ")?;
            return folder.join(file).is_file().then(|| Mistake::of_file(&folder.join(file), text.to_string()));
        };
        let Some((rest, number)) = place.rsplit_once(':').and_then(|(rest, number)| Some((rest, number.parse::<u32>().ok()?))) else {
            return folder.join(place).is_file().then(|| Mistake::of_file(&folder.join(place), text.to_string()));
        };
        let (file, line, column) = match rest.rsplit_once(':').and_then(|(file, line)| Some((file, line.parse::<u32>().ok()?))) {
            Some((file, line)) => (file, line, number),
            None => (rest, number, 1),
        };
        Some(Mistake { line, column, ..Mistake::of_file(&folder.join(file), text.to_string()) })
    };
    let all: Vec<Mistake> = said.lines().filter_map(in_file).collect();
    if all.is_empty() { vec![one_of_cargo(said, folder, manifest)] } else { all }
}

fn one_of_cargo(said: &str, folder: &Path, manifest: &Path) -> Mistake {
    // ` --> src/lib.rs:3:5`, and `thread 'main' panicked at build.rs:3:5:`.
    let place = said.lines().find_map(|line| {
        let place: &str = line.trim_start().strip_prefix("--> ").or_else(|| Some(line.split_once(" panicked at ")?.1))?;
        let mut parts = place.trim_end_matches(':').rsplitn(3, ':');
        let (column, line): (u32, u32) = (parts.next()?.parse().ok()?, parts.next()?.parse().ok()?);
        Some((folder.join(parts.next()?), line, column))
    });
    let is_panic: bool = said.contains(" panicked at ");
    let lines = said.lines().skip_while(|line| is_panic && !line.contains(" panicked at ")).skip(usize::from(is_panic));
    let is_told = |line: &&str| {
        let is_frame: bool = line.starts_with("--> ") || line.trim_start_matches(|it: char| it.is_ascii_digit() || it == ' ').starts_with('|');
        let is_known: bool = ["=", "`cargo` failed:", "cargo did not prepare", "For more information", "Caused by:", "location searched:", "required by package", "... required by", "note:", "Blocking ", "Updating ", "Locking ", "Compiling ", "Downloading ", "Downloaded ", "Adding ", "warning:", "stack backtrace"].iter().any(|start| line.starts_with(start));
        !line.is_empty() && !is_frame && !is_known
    };
    let mut words: Vec<&str> = lines.map(str::trim).filter(is_told).map(|line| line.strip_prefix("error: ").unwrap_or(line)).collect();
    words.dedup();
    // Of many mistakes in one crate the first, which can be why there are more.
    let is_next = |line: &&str| line.starts_with("error") || line.starts_with("could not compile");
    let end: usize = words.iter().skip(1).position(is_next).map_or(words.len(), |at| at + 1);
    let text: String = words[..end].join(" ");
    // `error[E0308]: `, of rustc.
    let text: String = text.split_once("]: ").filter(|(code, _)| code.starts_with("error[")).map_or(text.clone(), |(_, text)| text.to_string());
    let (file, line, column) = place.unwrap_or_else(|| {
        let known: String = std::fs::read_to_string(manifest).unwrap_or_default();
        // `serde`, `serde = "^99"` and (serde).
        let in_brackets = said.split('(').skip(1).filter_map(|rest| Some(rest.split_once(')')?.0));
        let names = said.split('`').skip(1).step_by(2).filter_map(|named| named.split([' ', '=']).next()).chain(in_brackets).filter(|name| !name.is_empty());
        let line_of = |name: &str| known.lines().position(|line| line.strip_prefix(name).is_some_and(|rest| rest.trim_start().starts_with(['=', '.'])));
        (manifest.to_path_buf(), names.filter_map(line_of).next().map_or(1, |line| line as u32 + 1), 1)
    });
    Mistake { line, column, ..Mistake::of_file(&file, text) }
}

/// The file that a body is written in, and from where to where its item goes. For
/// one that a macro wrote: where that is called. `None`: the item is gone.
fn place_of(db: &RootDatabase, body: DefWithBodyId) -> Option<(FileId, TextRange)> {
    let (file, start) = caught(|| Ok(start_of(db, body.into()))).ok()?;
    let node: InFile<SyntaxNode> = match body {
        DefWithBodyId::FunctionId(id) => id.lookup(db).source(db).map(|it| it.syntax().clone()),
        DefWithBodyId::ConstId(id) => id.lookup(db).source(db).map(|it| it.syntax().clone()),
        DefWithBodyId::StaticId(id) => id.lookup(db).source(db).map(|it| it.syntax().clone()),
        DefWithBodyId::VariantId(id) => id.lookup(db).source(db).map(|it| it.syntax().clone()),
    };
    let length: TextSize = if node.file_id.file_id().is_some() { node.value.text_range().len() } else { TextSize::new(0) };
    Some((file, TextRange::at(start.into(), length)))
}

fn mistake_at(db: &RootDatabase, files: &Files, file: FileId, start: u32, text: String) -> Mistake {
    let (line, column) = line_and_column(db, file, start);
    Mistake { line, column, ..Mistake::of_file(&files.get(file).path, text) }
}

fn mistake_of(db: &RootDatabase, files: &Files, from: &Diagnostic, function: Option<&str>) -> Mistake {
    let (line, column) = line_and_column(db, from.range.file_id, from.range.range.start().into());
    Mistake { file: files.get(from.range.file_id).path.clone(), line, column, text: with_word(db, from), function: function.map(str::to_string), kind: MistakeKind::Waits }
}

/// What rust-analyzer says in other words than rustc. `None`: another mistake.
fn in_our_words(from: &Diagnostic) -> Option<String> {
    // "Syntax Error: expected SEMICOLON".
    if let Some(sign) = without_start(&from.message).strip_prefix("expected ").and_then(sign_of) {
        return Some(format!("expected `{sign}`"));
    }
    if from.message == "Expand exceed limit" {
        return Some("this macro writes more than a program can have".to_string());
    }
    let mut numbers = from.message.split(|one: char| !one.is_ascii_digit()).filter_map(|number| number.parse::<usize>().ok());
    match from.code.as_str() {
        "E0057" | "E0061" => Some(other_argument_count(numbers.next()?, numbers.next()?)),
        "E0277" => Some(lacks_trait(from.message.split('`').nth(1)?)),
        "E0282" => Some(match from.message.split('`').nth(1) {
            Some(ty) => format!("type annotations needed for `{}`", cut(&ty.replace("{unknown}", "_"))),
            None => "type annotations needed".to_string(),
        }),
        _ => None,
    }
}

fn without_start(message: &str) -> &str {
    ["Syntax Error: ", "Syntax Error in Expansion: "].iter().find_map(|start| message.strip_prefix(start)).unwrap_or(message)
}

/// `;` of rust-analyzer's `SEMICOLON`.
fn sign_of(name: &str) -> Option<&'static str> {
    Some(match name {
        "SEMICOLON" => ";",
        "COMMA" => ",",
        "COLON" => ":",
        "EQ" => "=",
        "FAT_ARROW" => "=>",
        "L_PAREN" => "(",
        "R_PAREN" => ")",
        "L_BRACK" => "[",
        "R_BRACK" => "]",
        "L_CURLY" => "{",
        "R_CURLY" => "}",
        "L_ANGLE" => "<",
        "R_ANGLE" => ">",
        _ => return None,
    })
}

/// What is wrong, and about which word: "no such value in this scope" alone
/// does not say.
fn with_word(db: &RootDatabase, from: &Diagnostic) -> String {
    if let Some(text) = in_our_words(from) {
        return text;
    }
    if let Some((what, list)) = from.message.split_once('\n') {
        let list: Vec<&str> = list.lines().map(|line| line.trim_start_matches("- ")).filter(|line| !line.is_empty()).collect();
        return format!("{what} {}", list.join(", "));
    }
    with_source(db_text(db, from.range.file_id), from.range.range, with_cut_types(without_start(&from.message)))
}

/// `message`, with the piece of `text` that it is about where that is short.
fn with_source(text: &str, range: TextRange, message: String) -> String {
    /// A longer piece of source says less than its place does.
    const LONGEST: usize = 40;
    match text.get(range.start().into()..range.end().into()) {
        Some(word) if !message.contains('`') && !word.trim().is_empty() && word.len() <= LONGEST && !word.contains('\n') => format!("{message}: `{word}`"),
        _ => message,
    }
}

/// rust-analyzer writes a type out, however many others it names.
fn with_cut_types(message: &str) -> String {
    if let Some((wanted, found)) = message.strip_prefix("expected ").and_then(|types| types.split_once(", found ")) {
        return format!("expected {}, found {}", cut(wanted), cut(found));
    }
    let parts = message.split('`').enumerate().map(|(at, part)| if at % 2 == 1 { cut(part) } else { part.to_string() });
    parts.collect::<Vec<String>>().join("`")
}

pub fn line_and_column(db: &RootDatabase, file: FileId, at: u32) -> (u32, u32) {
    let at = ide_db::line_index(db, file).try_line_col(at.into());
    at.map_or((1, 1), |at| (at.line + 1, at.col + 1))
}

fn config() -> DiagnosticsConfig {
    DiagnosticsConfig { style_lints: false, proc_macros_enabled: true, proc_attr_macros_enabled: true, ..DiagnosticsConfig::test_sample() }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// File, line, column and text of each.
    fn of(said: &str) -> Vec<(String, u32, u32, String)> {
        let folder: std::path::PathBuf = std::env::temp_dir().join(format!("rinko-said-{}", std::process::id()));
        std::fs::create_dir_all(&folder).unwrap();
        std::fs::write(folder.join("Cargo.toml"), "[package]\nname = \"app\"\n\n[dependencies]\nserde = \"^99\"\n").unwrap();
        let found: Vec<Mistake> = of_cargo(said, &folder, &folder.join("Cargo.toml"));
        std::fs::remove_dir_all(&folder).unwrap();
        found.into_iter().map(|one| (one.file.strip_prefix(&folder).unwrap_or(&one.file).display().to_string().replace('\\', "/"), one.line, one.column, one.text)).collect()
    }

    #[test]
    fn what_cargo_says_gets_its_place_and_loses_the_rest() {
        let one = |file: &str, line: u32, column: u32, text: &str| vec![(file.to_string(), line, column, text.to_string())];
        assert_eq!(of("error: extra `=`, expected nothing\n --> Cargo.toml:9:9\n  |\n9 | serde = = \"1\"\n  |         ^\n"), one("Cargo.toml", 9, 9, "extra `=`, expected nothing"));
        assert_eq!(
            of("    Updating crates.io index\nerror: failed to select a version for the requirement `serde = \"^99\"`\ncandidate versions found which didn't match: 1.0.230, 1.0.228\nlocation searched: crates.io index\nrequired by package `app v0.1.0 (/home/app)`\n"),
            one("Cargo.toml", 5, 1, "failed to select a version for the requirement `serde = \"^99\"` candidate versions found which didn't match: 1.0.230, 1.0.228")
        );
        assert_eq!(
            of("`cargo` failed:\n   Compiling rules v0.1.0\nerror[E0308]: mismatched types\n --> rules/src/lib.rs:3:5\n  |\n3 |     \"a\"\n  |     ^^^ expected `u32`, found `&str`\n\nFor more information about this error, try `rustc --explain E0308`.\nerror: could not compile `rules` (lib) due to 1 previous error\n"),
            one("rules/src/lib.rs", 3, 5, "mismatched types")
        );
        assert_eq!(of("\nthread 'main' (412) panicked at build.rs:7:5:\nset.txt is bad\nnote: run with `RUST_BACKTRACE=1` environment variable to display a backtrace\n"), one("build.rs", 7, 5, "set.txt is bad"));
        assert_eq!(of("Cargo.toml: bad words\n"), one("Cargo.toml", 1, 1, "bad words"));
        let pages = "ui/menu.gogo:12: error G2041: no such property `colour`\nui/menu.gogo:14: warning G5001: nothing shows it\nui/score.gogo:3: error G1002: a name is missing\n";
        assert_eq!(of(pages), [one("ui/menu.gogo", 12, 1, "G2041: no such property `colour`"), one("ui/score.gogo", 3, 1, "G1002: a name is missing")].concat());
    }
}
