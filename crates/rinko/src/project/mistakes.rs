//! What does not compile, and where: as rust-analyzer says it in an editor.

use std::path::PathBuf;

use base_db::SourceDatabase;
use hir_def::src::HasSource;
use hir_def::{FunctionId, Lookup};
use ide_db::RootDatabase;
use ide_db::assists::AssistResolveStrategy;
use ide_db::Severity;
use ide_diagnostics::{Diagnostic, DiagnosticsConfig};
use syntax::{AstNode, TextRange};
use vfs::FileId;

use super::files::Files;
use super::made::Failed;

/// Something in the source that keeps a change, or a part of it, from
/// running.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Mistake {
    pub file: PathBuf,
    /// Both count from 1.
    pub line: u32,
    pub column: u32,
    pub text: String,
    /// The function it is in, by its full name.
    pub function: Option<String>,
    /// The code compiles, and Rinko can't run it.
    pub is_limit: bool,
}

/// The mistakes of a file that keep its text from being read as Rust.
///
/// Returns each with its place in bytes.
pub fn in_syntax(db: &RootDatabase, files: &Files, file: FileId) -> Vec<(TextRange, Mistake)> {
    let found: Vec<Diagnostic> = ide_diagnostics::syntax_diagnostics(db, &config(), file);
    found.into_iter().map(|one| (one.range.range, mistake_of(db, files, &one, None))).collect()
}

/// What to tell about functions that could not be made.
///
/// Each function gets what rust-analyzer finds wrong in it. `why` alone, which
/// names the first thing that stopped Rinko, where it finds nothing.
pub fn of_failed(db: &RootDatabase, files: &Files, failed: &[Failed]) -> Vec<Mistake> {
    let mut mistakes: Vec<Mistake> = Vec::new();
    let mut of_file: Option<(FileId, Vec<Diagnostic>)> = None;
    for one in failed.iter().filter(|one| one.is_live || !one.has_old) {
        let Some((file, range)) = one.function.and_then(|id| place_of(db, id)) else {
            mistakes.push(Mistake { file: PathBuf::new(), line: 0, column: 0, text: one.why.what.clone(), function: Some(one.name.clone()), is_limit: !one.why.is_mistake });
            continue;
        };
        if one.is_live && one.why.is_mistake {
            if of_file.as_ref().is_none_or(|(known, _)| *known != file) {
                of_file = Some((file, ide_diagnostics::semantic_diagnostics(db, &config(), &AssistResolveStrategy::None, file)));
            }
            let all = of_file.iter().flat_map(|(_, found)| found);
            let here: Vec<Mistake> = all.filter(|it| it.severity == Severity::Error && it.range.file_id == file && range.contains_range(it.range.range)).map(|it| mistake_of(db, files, it, Some(&one.name))).collect();
            if !here.is_empty() {
                mistakes.extend(here);
                continue;
            }
        }
        let at: u32 = if one.why.span.start == 0 { range.start().into() } else { one.why.span.start };
        let (line, column) = line_and_column(db, file, at);
        mistakes.push(Mistake { file: files.get(file).path.clone(), line, column, text: one.why.what.clone(), function: Some(one.name.clone()), is_limit: !one.why.is_mistake });
    }
    // Every use of a generic function fails in the same place.
    mistakes.dedup_by(|a, b| (&a.file, a.line, a.column, &a.text) == (&b.file, b.line, b.column, &b.text));
    mistakes
}

/// The file a function is written in, and from where to where. `None`: a
/// macro wrote it.
fn place_of(db: &RootDatabase, id: FunctionId) -> Option<(FileId, TextRange)> {
    let file: FileId = id.lookup(db).id.file_id.file_id()?.file_id(db);
    Some((file, id.lookup(db).source(db).value.syntax().text_range()))
}

fn mistake_of(db: &RootDatabase, files: &Files, from: &Diagnostic, function: Option<&str>) -> Mistake {
    let (line, column) = line_and_column(db, from.range.file_id, from.range.range.start().into());
    Mistake { file: files.get(from.range.file_id).path.clone(), line, column, text: with_word(db, from), function: function.map(str::to_string), is_limit: false }
}

/// What is wrong, and about which word: "no such value in this scope" alone
/// does not say.
fn with_word(db: &RootDatabase, from: &Diagnostic) -> String {
    /// A longer piece of source says less than its place does.
    const LONGEST: usize = 40;
    let text: &str = db.file_text(from.range.file_id).text(db);
    if let Some((what, list)) = from.message.split_once('\n') {
        let list: Vec<&str> = list.lines().map(|line| line.trim_start_matches("- ")).filter(|line| !line.is_empty()).collect();
        return format!("{what} {}", list.join(", "));
    }
    match text.get(from.range.range.start().into()..from.range.range.end().into()) {
        Some(word) if !from.message.contains('`') && word.len() <= LONGEST && !word.contains('\n') => format!("{}: `{word}`", from.message),
        _ => from.message.clone(),
    }
}

pub fn line_and_column(db: &RootDatabase, file: FileId, at: u32) -> (u32, u32) {
    let at = ide_db::line_index(db, file).try_line_col(at.into());
    at.map_or((1, 1), |at| (at.line + 1, at.col + 1))
}

fn config() -> DiagnosticsConfig {
    DiagnosticsConfig { style_lints: false, proc_macros_enabled: true, proc_attr_macros_enabled: true, ..DiagnosticsConfig::test_sample() }
}
