//! Every example in the docs is checked: gogo examples go through the
//! compiler, Rust examples are held against a program this test runs.
//!
//! Needed because people and AI assistants learn gogo by copying from
//! `docs/` and the README: an example that no longer compiles teaches a
//! dead spelling, and nothing else notices when the language moves on.
//!
//! What counts as a gogo example: a fenced block tagged `gogo` in the
//! README, `docs/gogo-spec.md`, `docs/REFERENCE.md`, `docs/COOKBOOK.md`,
//! `docs/gogo-errors.md`, `docs/asset-errors.md`, `docs/assets.md` and
//! `docs/cards/`. A block tagged `text` (or
//! another language) is not an example. Every block in those files says
//! its language: one tagged `kdl` or with no tag fails, so each gogo
//! example shows gogo's colors where Markdown is read (Storvald, the
//! preview's explanation of an error).
//!
//! A second word after the tag says how a gogo example is held to account:
//!
//! - no second word: it compiles with no error. A snippet with no `View`
//!   or `Panel` root is put inside a `View` first, and it may use the
//!   names of the docs' shared theme (`docs/examples/styles/theme.gogo`)
//!   as if it began with `uses "styles/theme.gogo"`.
//! - `partial`: it leans on something outside itself (a node from an
//!   earlier snippet, a control or a picture only a host has), so only
//!   its grammar is checked.
//! - `error=G1234`: it shows a mistake on purpose, and the compiler must
//!   refuse it with exactly that code. The example is tried as a snippet
//!   and, failing that, as a whole file exactly as written: a mistake
//!   about the file's root (G7003) only shows when nothing is wrapped
//!   around it.
//! - `warning=G1234`: it compiles, and the compiler must give that
//!   warning for it.
//!
//! `...` on a line of its own (also `...like this...`) and `{ ... }` mean
//! "parts left out"; they are dropped before the check.
//!
//! A block tagged `rust` must be cut, line for line, from one of two
//! programs:
//!
//! - `docs/examples/host_tour.rs`, for gogo with a host of one's own: a
//!   small host program that this test compiles (it is a module of this
//!   file) and runs.
//! - `examples/tour/src/lib.rs`, for a TurboDot program, and for calls
//!   that use names a build writes (the tour has a build script): a
//!   crate of the workspace, which `cargo test --workspace` builds and whose own tests
//!   run each recipe. This test reads its text only: gogo-ui cannot lean
//!   on TurboDot, which is built on it.
//!
//! `rust partial` marks a Rust example that cannot be held that way,
//! because it shows code only a build generates or a part an app writes
//! itself; nothing checks it, so the text beside it says so.

// Built with gogo's default features only: the docs teach them, and the
// host program shows Markdown (`markdown`).
#![cfg(feature = "markdown")]

use gogo_ui::{CompileOptions, Diagnostic, Page, Severity, compile, compile_file_with};
use std::fs;
use std::path::{Path, PathBuf};

/// The host program the docs' Rust examples of gogo are cut from.
#[path = "../../../docs/examples/host_tour.rs"]
mod host_tour;

mod zoom_kit;

/// The files a `rust` example is cut from, from the repository's root:
/// gogo with a host of one's own, and a TurboDot program in two files.
const RUST_TOURS: [&str; 3] = ["docs/examples/host_tour.rs", "examples/tour/src/lib.rs", "examples/tour/src/transitions.rs"];

fn repo_root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

/// One fenced block of a Markdown file.
struct Fence {
    /// Line of the opening fence in the file, counted from 1.
    line: usize,
    /// The words after the three backticks: `gogo`, `gogo partial`, or none.
    words: Vec<String>,
    body: String,
}

/// The fenced blocks of a Markdown text, in order.
///
/// A fence may sit inside a list item; the indent of its opening line is
/// taken off every body line, so the example reads as it would in a file.
fn fences(markdown: &str) -> Vec<Fence> {
    let mut out: Vec<Fence> = Vec::new();
    let mut open: Option<(Fence, usize)> = None;
    for (i, raw) in markdown.lines().enumerate() {
        let trimmed: &str = raw.trim_start();
        let indent: usize = raw.len() - trimmed.len();
        if let Some(info) = trimmed.strip_prefix("```") {
            match open.take() {
                Some((fence, _)) => out.push(fence),
                None => open = Some((Fence { line: i + 1, words: info.split_whitespace().map(str::to_string).collect(), body: String::new() }, indent)),
            }
            continue;
        }
        if let Some((fence, fence_indent)) = open.as_mut() {
            let cut: usize = (*fence_indent).min(indent);
            fence.body.push_str(&raw[cut..]);
            fence.body.push('\n');
        }
    }
    out
}

/// An example with its "parts left out" marks removed.
fn strip_elisions(example: &str) -> String {
    let mut out: String = String::new();
    for line in example.lines() {
        let t: &str = line.trim();
        if t == "// ..." || t == "…" || (t.starts_with("...") && t.ends_with("...")) {
            continue;
        }
        out.push_str(&line.replace("{ ... }", "{ }").replace("{...}", "{ }").replace("{ … }", "{ }"));
        out.push('\n');
    }
    out
}

/// Top-level words that declare something and are never a file's root
/// (the same list `compile` skips when it looks for the root).
const DECLARATIONS: &[&str] = &["uses", "allow", "theme", "style", "text_theme", "widget", "control", "anim", "page_transition", "arrangement", "atlas", "transition", "when"];

fn first_word(statement: &str) -> &str {
    let t: &str = statement.trim_start();
    let end: usize = t.char_indices().find(|(i, c)| !(c.is_alphanumeric() || *c == '_' || (*i == 0 && *c == '$'))).map(|(i, _)| i).unwrap_or(t.len());
    &t[..end]
}

/// The top-level statements of an example: each starts on a line at brace
/// depth zero and runs to the line before the next one. Braces inside
/// comments and strings do not count.
fn statements(example: &str) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    let mut cur: String = String::new();
    let mut depth: i32 = 0;
    for line in example.lines() {
        let starts_statement: bool = depth == 0 && !line.trim().is_empty() && !line.starts_with(' ') && !line.starts_with('\t') && !line.starts_with('}');
        if starts_statement && !cur.trim().is_empty() {
            out.push(std::mem::take(&mut cur));
        }
        let mut in_string: bool = false;
        let mut prev: char = ' ';
        let mut skip_next: bool = false;
        for c in line.chars() {
            if skip_next {
                skip_next = false;
            } else if in_string {
                match c {
                    '\u{5c}' => skip_next = true,
                    '"' => in_string = false,
                    _ => {}
                }
            } else if c == '"' {
                in_string = true;
            } else if c == '/' && prev == '/' {
                break;
            } else if c == '{' {
                depth += 1;
            } else if c == '}' {
                depth -= 1;
            }
            prev = c;
        }
        cur.push_str(line);
        cur.push('\n');
    }
    if !cur.trim().is_empty() {
        out.push(cur);
    }
    out
}

/// A whole file made from an example: one that already has a single
/// `View`/`Panel` root (or a root that is a control it declares) is
/// returned as it is; a snippet gets its nodes put inside
/// `View example { }`, with its declarations left at the top level.
fn as_file(example: &str) -> String {
    let all: Vec<String> = statements(example);
    let is_declaration = |s: &String| -> bool {
        let w: &str = first_word(s);
        s.trim_start().starts_with("//") || w.starts_with('$') || DECLARATIONS.contains(&w)
    };
    let declared_controls: Vec<&str> = all.iter().filter(|s| matches!(first_word(s), "control" | "widget")).filter_map(|s| s.split_whitespace().nth(1)).map(|w| w.trim_end_matches('{')).collect();
    let nodes: Vec<&String> = all.iter().filter(|s| !is_declaration(s)).collect();
    if nodes.is_empty() {
        return example.to_string();
    }
    if nodes.len() == 1 {
        let root: &str = first_word(nodes[0]);
        if root == "View" || root == "Panel" || root == "page" || declared_controls.contains(&root) {
            return example.to_string();
        }
    }
    let mut out: String = String::new();
    for s in all.iter().filter(|s| is_declaration(s)) {
        out.push_str(s);
    }
    out.push_str("View example {\n");
    for s in nodes {
        for line in s.lines() {
            out.push_str("    ");
            out.push_str(line);
            out.push('\n');
        }
    }
    out.push_str("}\n");
    out
}

/// Reads a file an example names with `uses "…"`: paths are relative to
/// `docs/examples/`, the sample project the docs speak about.
fn load_example_file(rel: &str) -> Option<String> {
    fs::read_to_string(repo_root().join("docs/examples").join(rel)).ok()
}

fn errors_of(source: &str) -> Vec<Diagnostic> {
    compile(source, &load_example_file).diags.into_iter().filter(|d| matches!(d.severity, Severity::Error)).collect()
}

fn warnings_of(source: &str) -> Vec<Diagnostic> {
    compile(source, &load_example_file).diags.into_iter().filter(|d| matches!(d.severity, Severity::Warning)).collect()
}

/// The `$name = value` lines of the docs' shared theme.
fn theme_values() -> String {
    let theme: String = load_example_file("styles/theme.gogo").expect("docs/examples/styles/theme.gogo");
    theme.lines().filter(|l| l.starts_with('$')).map(|l| format!("{l}\n")).collect()
}

/// The errors of an example checked as a whole file.
///
/// A snippet that does not compile alone gets up to two more tries with
/// the docs' shared theme in scope: first with the theme's values only
/// (a snippet may define a style the theme also has), then with the whole
/// theme, as `uses "styles/theme.gogo"` would bring it. The first try
/// with no error is the answer; failing all, the try with the fewest.
fn check_whole(example: &str) -> (String, Vec<Diagnostic>) {
    let file: String = as_file(&strip_elisions(example));
    let mut best: (String, Vec<Diagnostic>) = (file.clone(), errors_of(&file));
    if best.1.is_empty() || file.lines().any(|l| l.trim_start().starts_with("uses ")) {
        return best;
    }
    for with_theme in [format!("{}{file}", theme_values()), format!("uses \"styles/theme.gogo\"\n{file}")] {
        let errors: Vec<Diagnostic> = errors_of(&with_theme);
        if errors.len() < best.1.len() {
            best = (with_theme, errors);
        }
        if best.1.is_empty() {
            break;
        }
    }
    best
}

/// The grammar errors of an example: what the lexer and the parser say,
/// before any name is looked up.
fn grammar_errors(example: &str) -> Vec<Diagnostic> {
    let mut diags: Vec<Diagnostic> = Vec::new();
    gogo_ui::parser::parse(&strip_elisions(example), &mut diags);
    diags.into_iter().filter(|d| matches!(d.severity, Severity::Error)).collect()
}

fn describe(file: &str, errors: &[Diagnostic]) -> String {
    let lines: Vec<&str> = file.lines().collect();
    errors.iter().map(|e| format!("    error[{}]: {}\n        | {}", e.code, e.message, lines.get((e.line as usize).saturating_sub(1)).map(|l| l.trim()).unwrap_or(""))).collect::<Vec<String>>().join("\n")
}

fn markdown_files(dir: &Path, out: &mut Vec<PathBuf>) {
    let mut entries: Vec<PathBuf> = fs::read_dir(dir).unwrap_or_else(|e| panic!("{}: {e}", dir.display())).flatten().map(|e| e.path()).collect();
    entries.sort();
    for path in entries {
        if path.is_dir() {
            markdown_files(&path, out);
        } else if path.extension().is_some_and(|x| x == "md") {
            out.push(path);
        }
    }
}

/// The `.gogo` files in `dir` and the folders in it.
fn gogo_files(dir: &Path, out: &mut Vec<PathBuf>) {
    for path in fs::read_dir(dir).unwrap_or_else(|e| panic!("{}: {e}", dir.display())).flatten().map(|e| e.path()) {
        if path.is_dir() {
            gogo_files(&path, out);
        } else if path.extension().is_some_and(|x| x == "gogo") {
            out.push(path);
        }
    }
}

/// The Markdown files whose examples are checked, each with its name for
/// messages and whether a fence with no tag counts as gogo there.
fn checked_files() -> Vec<(PathBuf, String)> {
    let root: PathBuf = repo_root();
    let mut out: Vec<(PathBuf, String)> = Vec::new();
    for name in ["README.md", "docs/gogo-spec.md", "docs/REFERENCE.md", "docs/COOKBOOK.md", "docs/gogo-errors.md", "docs/asset-errors.md", "docs/assets.md"] {
        out.push((root.join(name), name.to_string()));
    }
    let cards_dir: PathBuf = root.join("docs/cards");
    let mut cards: Vec<PathBuf> = Vec::new();
    markdown_files(&cards_dir, &mut cards);
    for path in cards {
        let rel: String = path.strip_prefix(&cards_dir).expect("under cards").to_string_lossy().replace(std::path::MAIN_SEPARATOR, "/");
        out.push((path, format!("docs/cards/{rel}")));
    }
    out
}

/// The lines of a text with their indent and blank lines taken off, so
/// that an example may be shown at another indent than the program has.
fn code_lines(text: &str) -> Vec<&str> {
    text.lines().map(str::trim).filter(|l| !l.is_empty()).collect()
}

/// Is `example` a run of lines of `program`, in order and with none left
/// out between them?
fn is_cut_from(example: &str, program: &str) -> bool {
    let want: Vec<&str> = code_lines(example);
    let have: Vec<&str> = code_lines(program);
    !want.is_empty() && have.windows(want.len()).any(|w| w == want.as_slice())
}

#[test]
fn every_docs_example_holds() {
    let mut failures: Vec<String> = Vec::new();
    let (mut whole, mut partial, mut shown_errors, mut shown_warnings) = (0u32, 0u32, 0u32, 0u32);
    let (mut rust_cut, mut rust_unchecked) = (0u32, 0u32);
    let tours: [String; 3] = RUST_TOURS.map(|tour| fs::read_to_string(repo_root().join(tour)).unwrap_or_else(|e| panic!("{tour}: {e}")));
    for (path, rel) in checked_files() {
        let text: String = fs::read_to_string(&path).unwrap_or_else(|e| panic!("{}: {e}", path.display()));
        for fence in fences(&text) {
            let tag: &str = fence.words.first().map(String::as_str).unwrap_or("");
            let mode: &str = fence.words.get(1).map(String::as_str).unwrap_or("");
            if tag == "rust" {
                match mode {
                    "" if tours.iter().any(|tour| is_cut_from(&fence.body, tour)) => rust_cut += 1,
                    "" => failures.push(format!("{rel}:{} is a `rust` example that is not a run of lines of {}: cut it from one of them, or mark it `rust partial` and say beside it why nothing compiles it", fence.line, RUST_TOURS.join(", "))),
                    "partial" => rust_unchecked += 1,
                    _ => failures.push(format!("{rel}:{}: `{mode}` is not a word this test knows after `rust` (`partial`)", fence.line)),
                }
                continue;
            }
            match tag {
                "gogo" => {}
                "kdl" => {
                    failures.push(format!("{rel}:{}: a gogo example is tagged `gogo`, not `kdl`, so it shows gogo's colors", fence.line));
                    continue;
                }
                "" => {
                    failures.push(format!("{rel}:{}: a block with no language: tag it `gogo` for an example, `text` for other words", fence.line));
                    continue;
                }
                _ => continue,
            }
            if mode == "partial" {
                partial += 1;
                let errors: Vec<Diagnostic> = grammar_errors(&fence.body);
                if !errors.is_empty() {
                    failures.push(format!("{rel}:{} (partial: grammar only)\n{}", fence.line, describe(&strip_elisions(&fence.body), &errors)));
                }
            } else if let Some(code) = mode.strip_prefix("error=") {
                shown_errors += 1;
                let (file, errors) = check_whole(&fence.body);
                let as_written: Vec<Diagnostic> = errors_of(&strip_elisions(&fence.body));
                if !errors.iter().chain(as_written.iter()).any(|e| e.code == code) {
                    let got: String = if errors.is_empty() { "no error".to_string() } else { errors.iter().map(|e| e.code.clone()).collect::<Vec<String>>().join(", ") };
                    failures.push(format!("{rel}:{} says it shows {code}, but the compiler reports {got}\n{}", fence.line, describe(&file, &errors)));
                }
            } else if let Some(code) = mode.strip_prefix("warning=") {
                shown_warnings += 1;
                let (file, errors) = check_whole(&fence.body);
                if !errors.is_empty() {
                    failures.push(format!("{rel}:{} says it shows warning {code}, but it does not compile\n{}", fence.line, describe(&file, &errors)));
                } else if !warnings_of(&file).iter().any(|w| w.code == code) {
                    let got: String = warnings_of(&file).iter().map(|w| w.code.clone()).collect::<Vec<String>>().join(", ");
                    failures.push(format!("{rel}:{} says it shows warning {code}, but the compiler gives [{got}]", fence.line));
                }
            } else if mode.is_empty() {
                whole += 1;
                let (file, errors) = check_whole(&fence.body);
                if !errors.is_empty() {
                    failures.push(format!("{rel}:{}\n{}", fence.line, describe(&file, &errors)));
                }
            } else {
                failures.push(format!("{rel}:{}: `{mode}` is not a word this test knows after the language tag (`partial`, `error=G1234`, `warning=G1234`)", fence.line));
            }
        }
    }
    println!("docs examples: {whole} compiled whole, {partial} checked for grammar only, {shown_errors} shown errors, {shown_warnings} shown warnings; rust: {rust_cut} cut from the tours, {rust_unchecked} unchecked");
    assert!(failures.is_empty(), "{} docs example(s) do not hold:\n\n{}\n", failures.len(), failures.join("\n\n"));
    assert!(whole >= 300, "only {whole} examples were compiled whole: did a docs folder move, or did the examples lose their tags?");
    assert!(partial <= whole / 5, "{partial} examples are `partial` against {whole} compiled whole: a partial example is checked for grammar only, so they should stay the few");
    assert!(shown_errors >= 20, "only {shown_errors} examples show an error on purpose: did docs/gogo-errors.md lose its `error=` tags?");
    assert!(rust_cut >= 50, "only {rust_cut} Rust examples were held against the tours: did they lose their `rust` tag?");
    assert!(rust_unchecked <= rust_cut / 4, "{rust_unchecked} Rust examples are `rust partial` against {rust_cut} cut from the tours: an unchecked example goes stale without a sound, so they should stay the few");
}

/// The host program the Rust examples are cut from runs to its end: every
/// call in it does what the docs say it does.
///
/// Needed because "the example is in the program" proves only that it
/// compiles; the asserts inside `tour` are what hold the claims.
#[test]
fn the_host_tour_runs() {
    host_tour::tour();
}

/// Every `.gogo` file under `docs/examples` compiles: the docs' shared
/// theme and the example pages the docs link to.
///
/// Needed because those files are what a reader opens to see a whole
/// project, and the snippets above lean on the theme being right.
#[test]
fn the_example_project_compiles() {
    let dir: PathBuf = repo_root().join("docs/examples");
    let mut files: Vec<PathBuf> = Vec::new();
    gogo_files(&dir, &mut files);
    assert!(!files.is_empty(), "no .gogo file under {}", dir.display());
    let mut failures: Vec<String> = Vec::new();
    for path in files {
        let source: String = fs::read_to_string(&path).expect("example file");
        let errors: Vec<Diagnostic> = errors_of(&source);
        if !errors.is_empty() {
            failures.push(format!("{}\n{}", path.display(), describe(&source, &errors)));
        }
    }
    assert!(failures.is_empty(), "example files that do not compile:\n\n{}\n", failures.join("\n\n"));
}

/// Every page of the docs, the examples and Storvald at `zoom=2` draws what it
/// draws as written in half the window, twice as large (`zoom_kit`).
///
/// Needed because a length read past `Resolved::prop` or
/// `Resolved::placement_of` stays small in a zoomed box, and each kind of box
/// has lengths of its own.
///
/// Not an `AdBanner`: its room is an ad's, whatever the page's zoom.
#[test]
fn every_page_zooms() {
    /// A docs example by its place, and what compiles it on any thread.
    type NamedPage = (String, Box<dyn Fn() -> Option<Page> + Send>);
    let root: PathBuf = repo_root();
    let mut pages: Vec<NamedPage> = Vec::new();
    for (path, rel) in checked_files() {
        let text: String = fs::read_to_string(&path).expect("a docs file");
        for fence in fences(&text) {
            if fence.words.iter().map(String::as_str).eq(["gogo"]) {
                let body: String = fence.body.clone();
                pages.push((format!("{rel}:{}", fence.line), Box::new(move || Some(compile(&check_whole(&body).0, &load_example_file).page))));
            }
        }
    }
    for dir in ["docs/examples", "docs/design/examples", "examples", "perf/ui", "crates/storvald/ui"] {
        let mut files: Vec<PathBuf> = Vec::new();
        gogo_files(&root.join(dir), &mut files);
        for path in files {
            let name: String = path.strip_prefix(&root).expect("in the repository").display().to_string();
            pages.push((
                name,
                Box::new(move || {
                    let compiled = compile_file_with(&path, CompileOptions::default()).ok()?;
                    (!gogo_ui::has_errors(&compiled.diags)).then_some(compiled.page)
                }),
            ));
        }
    }
    let count: usize = pages.len();
    // A thread a part: a thousand pages, each laid out sixty times.
    let threads: usize = std::thread::available_parallelism().map_or(4, |count| count.get()).min(8);
    let mut parts: Vec<Vec<NamedPage>> = (0..threads).map(|_| Vec::new()).collect();
    for (at, page) in pages.into_iter().enumerate() {
        parts[at % threads].push(page);
    }
    let found: Vec<(usize, Vec<String>)> = std::thread::scope(|scope| {
        let running: Vec<_> = parts
            .into_iter()
            .map(|part| {
                scope.spawn(move || {
                    let (mut compared, mut found): (usize, Vec<String>) = (0, Vec::new());
                    for (name, make) in part {
                        let (Some(page), Some(same)) = (make(), make()) else { continue };
                        if page.nodes.is_empty() || page.nodes.iter().any(|node| node.kind == gogo_ui::Kind::AdBanner) {
                            continue;
                        }
                        compared += 1;
                        found.extend(zoom_kit::differences(page, same, 8, 3).into_iter().take(1).map(|line| format!("{name}, {line}")));
                    }
                    (compared, found)
                })
            })
            .collect();
        running.into_iter().map(|part| part.join().expect("a part of the pages")).collect()
    });
    let compared: usize = found.iter().map(|(compared, _)| compared).sum();
    let mut found: Vec<String> = found.into_iter().flat_map(|(_, found)| found).collect();
    found.sort();
    println!("{compared} of {count} pages compared");
    assert!(found.is_empty(), "{} of {compared} pages do not zoom:\n\n{}\n", found.len(), found.join("\n"));
    assert!(compared >= 380, "only {compared} pages were compared: did a folder move?");
}

/// The helpers above are run on inputs with known answers.
///
/// Needed so that "every example holds" cannot pass because a helper
/// quietly read nothing or wrapped nothing.
#[test]
fn the_example_helpers_do_what_they_say() {
    let md: &str = "text\n```gogo\nButton ok text=\"OK\"\n```\n- item\n  ```gogo partial\n  Label a\n  ```\n```rust\nlet x = 1;\n```\n";
    let found: Vec<Fence> = fences(md);
    assert_eq!(found.len(), 3);
    assert_eq!((found[0].line, found[0].words.join(" "), found[0].body.as_str()), (2, "gogo".to_string(), "Button ok text=\"OK\"\n"));
    assert_eq!((found[1].words.join(" "), found[1].body.as_str()), ("gogo partial".to_string(), "Label a\n"));
    assert_eq!(found[2].words, ["rust"]);

    assert_eq!(strip_elisions("Row {\n    ...\n    ...recents...\n}\nColumn { ... }\n"), "Row {\n}\nColumn { }\n");

    let snippet: &str = "style Big font_size=30\n$gap = 8\nLabel a .Big text=\"x\"\nLabel b text=\"y\"\n";
    assert_eq!(as_file(snippet), "style Big font_size=30\n$gap = 8\nView example {\n    Label a .Big text=\"x\"\n    Label b text=\"y\"\n}\n");
    let page: &str = "View v {\n    Label a text=\"x\"\n}\n";
    assert_eq!(as_file(page), page);

    assert!(errors_of(page).is_empty());
    assert!(errors_of("View v {\n    Label a no_such_word=1\n}\n").iter().any(|e| e.code == "G2001"));
    assert!(grammar_errors("Label a text=\"x\"\n").is_empty());
    assert!(!grammar_errors("Label a text=\n").is_empty());

    let program: &str = "fn main() {\n    let a = 1;\n\n    let b = 2;\n    let c = 3;\n}\n";
    assert!(is_cut_from("let a = 1;\nlet b = 2;\n", program), "indent and blank lines do not count");
    assert!(!is_cut_from("let a = 1;\nlet c = 3;\n", program), "a line left out between two is not a cut");
    assert!(!is_cut_from("let d = 4;\n", program));
    assert!(!is_cut_from("\n", program), "an empty example is cut from nothing");
}
