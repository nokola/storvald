//! rustc's tests: which of them are programs Rinko should run, and how.

use std::path::{Path, PathBuf};

use rayon::prelude::*;
use target_lexicon::{Architecture, Environment, OperatingSystem, Triple};

/// One program: a file with a `main` that ends with 0 when all is right.
pub struct Program {
    /// Its path in the folder with tests.
    pub name: String,
    pub path: PathBuf,
    pub text: String,
    pub edition: String,
    /// `--cfg` words, and the revision's name.
    pub cfgs: Vec<String>,
    pub has_debug_assertions: bool,
    pub args: Vec<String>,
    pub env: Vec<(String, String)>,
    /// What it should print, where the test says so.
    pub prints: Option<String>,
    /// Why it is not run.
    pub left_out: Option<&'static str>,
}

/// Words in a test's first lines that say it is not for this computer, or not
/// about running a program.
const LEFT_OUT: [(&str, &str); 14] = [
    ("aux-", "needs other crates"),
    ("proc-macro", "needs other crates"),
    ("needs-asm-support", "`asm!`"),
    ("needs-sanitizer", "needs a sanitizer"),
    ("needs-llvm-components", "for one compiler"),
    ("needs-xray", "for one compiler"),
    ("needs-profiler-runtime", "for one compiler"),
    ("needs-rustc-debug-assertions", "for one compiler"),
    ("needs-dynamic-linking", "needs other crates"),
    ("run-crash", "should not end well"),
    ("run-fail", "should not end well"),
    ("ignore-test", "rustc leaves it out"),
    ("known-bug", "rustc leaves it out"),
    ("incremental", "for one compiler"),
];

/// `computer`: the one they are for.
pub fn find(folder: &Path, words: &[String], computer: &Triple) -> Result<Vec<Program>, String> {
    let mut files: Vec<PathBuf> = Vec::new();
    let mut waiting: Vec<PathBuf> = vec![folder.to_path_buf()];
    while let Some(next) = waiting.pop() {
        for entry in std::fs::read_dir(&next).map_err(|why| format!("{}: {why}", next.display()))?.flatten() {
            let path: PathBuf = entry.path();
            match path.is_dir() {
                true if path.ends_with("auxiliary") => {}
                true => waiting.push(path),
                false if path.extension().is_some_and(|it| it == "rs") => files.push(path),
                false => {}
            }
        }
    }
    files.sort();
    let programs = files.into_par_iter().filter_map(|path| {
        let name: String = path.strip_prefix(folder).unwrap_or(&path).to_string_lossy().replace('\\', "/");
        if !words.is_empty() && !words.iter().any(|word| name.contains(word.as_str())) {
            return None;
        }
        let text: String = String::from_utf8(std::fs::read(&path).ok()?).ok()?.replace("\r\n", "\n");
        program(name, path, text, computer)
    });
    Ok(programs.collect())
}

/// `None`: the test is not about running a program.
fn program(name: String, path: PathBuf, text: String, computer: &Triple) -> Option<Program> {
    let mut program = Program { name, path, text: String::new(), edition: "2015".into(), cfgs: Vec::new(), has_debug_assertions: true, args: Vec::new(), env: Vec::new(), prints: None, left_out: None };
    let orders: Vec<(Option<&str>, &str)> = text.lines().filter_map(|line| line.trim_start().strip_prefix("//@")).map(order).collect();
    let revisions = orders.iter().find_map(|(_, order)| order.strip_prefix("revisions:")).map(|names| names.split_whitespace().collect::<Vec<&str>>()).unwrap_or_default();
    // The first of its forms that runs.
    let runs = |revision: Option<&str>| orders.iter().any(|(of, order)| order.starts_with("run-pass") && (of.is_none() || *of == revision));
    let revision: Option<&str> = match revisions.is_empty() {
        true => None,
        false => Some(*revisions.iter().find(|name| runs(Some(name)))?),
    };
    if !runs(revision) {
        return None;
    }
    program.cfgs.extend(revision.map(str::to_string));
    for (_, order) in orders.iter().filter(|(of, _)| of.is_none() || *of == revision) {
        program.take_order(order, computer);
    }
    if text.contains("feature(") && text.lines().any(|line| line.trim_start().starts_with("#![") && line.contains("feature(")) || text.contains("#![feature(") || text.contains("#![\n    feature(") {
        program.left_out = Some("only for a nightly rustc");
    } else if text.contains("#![no_std]") || text.contains("#![no_core]") || text.contains("#![no_main]") {
        program.left_out = Some("without `std` or `main`");
    } else if text.contains("rust_test_helpers") {
        program.left_out = Some("needs a C library of rustc's");
    } else if text.contains("Command") && ["current_exe", "env::args", "args_os"].iter().any(|word| text.contains(word)) {
        program.left_out = Some("starts itself once more");
    } else if program.name.starts_with("debuginfo/msvc-strip") {
        program.left_out = Some("for one compiler");
    } else if !text.contains("main") {
        program.left_out = Some("a part of another test");
    }
    if program.prints.is_some() {
        let of: String = revision.map(|name| format!("{name}.")).unwrap_or_default();
        let stem: String = program.path.file_stem()?.to_string_lossy().into_owned();
        program.prints = std::fs::read_to_string(program.path.with_file_name(format!("{stem}.{of}run.stdout"))).ok().map(|text| text.replace("\r\n", "\n"));
    }
    program.text = text;
    Some(program)
}

/// `[revision] name: value`, without the brackets.
fn order(line: &str) -> (Option<&str>, &str) {
    let line: &str = line.trim();
    match line.strip_prefix('[').and_then(|rest| rest.split_once(']')) {
        Some((of, order)) => (Some(of), order.trim()),
        None => (None, line),
    }
}

impl Program {
    fn take_order(&mut self, order: &str, computer: &Triple) {
        let (name, value): (&str, &str) = order.split_once(':').map_or((order, ""), |(name, value)| (name, value.trim()));
        let name: &str = name.split_whitespace().next().unwrap_or_default();
        if let Some((_, why)) = LEFT_OUT.iter().find(|(start, _)| name.starts_with(start)) {
            self.left_out = Some(why);
        }
        match name {
            "edition" => self.edition = value.split("..").next().unwrap_or(value).trim().to_string(),
            "compile-flags" => self.take_flags(value),
            "run-flags" => self.args.extend(value.split_whitespace().map(str::to_string)),
            "exec-env" | "rustc-env" => self.env.extend(value.split_once('=').map(|(name, value)| (name.trim().to_string(), value.to_string()))),
            "check-run-results" => self.prints = Some(String::new()),
            _ if name.starts_with("only-") && !is_for(computer, &name["only-".len()..]) => self.left_out = Some("for another computer"),
            _ if name.starts_with("ignore-") && is_for(computer, &name["ignore-".len()..]) => self.left_out = Some("for another computer"),
            _ => {}
        }
    }

    fn take_flags(&mut self, flags: &str) {
        let mut flags = flags.split_whitespace();
        while let Some(flag) = flags.next() {
            match flag {
                "--cfg" => self.cfgs.extend(flags.next().map(|word| word.trim_matches('\'').to_string())),
                "--test" => self.left_out = Some("needs the test harness"),
                "--edition" => self.edition = flags.next().unwrap_or("2015").to_string(),
                "-O" => self.has_debug_assertions = false,
                "-C" => {
                    if let Some(flag) = flags.next() {
                        self.take_code_flag(flag);
                    }
                }
                _ if flag.starts_with("--cfg=") => self.cfgs.push(flag["--cfg=".len()..].to_string()),
                _ if flag.starts_with("--edition=") => self.edition = flag["--edition=".len()..].to_string(),
                _ if flag.starts_with("-C") => self.take_code_flag(&flag[2..]),
                _ if flag.starts_with("--crate-type") => self.left_out = Some("needs other crates"),
                _ => {}
            }
        }
    }

    fn take_code_flag(&mut self, flag: &str) {
        match flag {
            "debug-assertions=off" | "debug-assertions=no" | "debug_assertions=no" | "debug-assertions=false" | "opt-level=1" | "opt-level=2" | "opt-level=3" => self.has_debug_assertions = false,
            "debug-assertions=on" | "debug_assertions=yes" | "debug-assertions=yes" | "debug-assertions=true" | "debug_assertions=on" | "debug-assertions" => self.has_debug_assertions = true,
            _ if flag.starts_with("target-feature") => self.left_out = Some("for one compiler"),
            "panic=abort" => self.left_out = Some("ends at a panic"),
            _ if flag.starts_with("overflow-checks") => self.left_out = Some("sets the checks of `+` itself"),
            _ => {}
        }
    }
}

/// Whether rustc's word for some computers means this one too.
fn is_for(computer: &Triple, word: &str) -> bool {
    let is_windows: bool = computer.operating_system == OperatingSystem::Windows;
    match word {
        "windows" => is_windows,
        "unix" => !is_windows,
        "linux" => computer.operating_system == OperatingSystem::Linux,
        "macos" | "apple" => computer.operating_system.is_like_darwin(),
        "msvc" | "windows-msvc" => computer.environment == Environment::Msvc,
        "gnu" => computer.environment == Environment::Gnu,
        "x86_64" => computer.architecture == Architecture::X86_64,
        "aarch64" => matches!(computer.architecture, Architecture::Aarch64(_)),
        "64bit" => true,
        name => computer.to_string() == name,
    }
}
