//! What came of all programs, on one page.

use std::fmt::Write as _;
use std::sync::atomic::Ordering;
use std::time::Duration;

use rustc_hash::FxHashMap;

use crate::Outcome;
use crate::make::Shared;
use crate::programs::Program;
use crate::run::Verdict;

type IsKind = fn(&Verdict) -> bool;

/// How many reasons of each kind are named.
const REASONS: usize = 45;

pub fn table(outcomes: &[Outcome], left_out: &[Program], took: Duration, shared: &Shared) -> String {
    let mut text = String::new();
    let count = |is_it: IsKind| outcomes.iter().filter(|one| is_it(&one.verdict)).count();
    let passed: usize = count(|it| *it == Verdict::Passed);
    let kinds: [(&str, IsKind); 5] = [
        ("refused", |it| matches!(it, Verdict::Refused(_))),
        ("wrong", |it| matches!(it, Verdict::Wrong(_))),
        ("crashed", |it| matches!(it, Verdict::Crashed(_))),
        ("hangs", |it| matches!(it, Verdict::Hangs)),
        ("broken", |it| matches!(it, Verdict::Broken(_))),
    ];
    let _ = writeln!(text, "{} programs in {took:.1?}: {passed} passed", outcomes.len());
    for (name, is_it) in kinds {
        let _ = writeln!(text, "\n{name}: {}", count(is_it));
        write_groups(&mut text, outcomes.iter().filter(|one| is_it(&one.verdict)).map(|one| (reason(&one.verdict), one.name.as_str())));
    }
    let _ = writeln!(text, "\nleft out: {}", left_out.len());
    write_groups(&mut text, left_out.iter().map(|one| (one.left_out.unwrap_or_default().to_string(), one.name.as_str())));
    let made: usize = shared.made_count.load(Ordering::Relaxed);
    let per_piece = |total: u64| total as f64 / 1e6 / made.max(1) as f64;
    let _ = writeln!(text, "\nmade {made} functions: steps {:.3} ms and code {:.3} ms each", per_piece(shared.build_nanoseconds.load(Ordering::Relaxed)), per_piece(shared.code_nanoseconds.load(Ordering::Relaxed)));
    text
}

fn write_groups<'a>(text: &mut String, all: impl Iterator<Item = (String, &'a str)>) {
    let mut groups: FxHashMap<String, Vec<&str>> = FxHashMap::default();
    for (reason, name) in all {
        groups.entry(reason).or_default().push(name);
    }
    let mut groups: Vec<(String, Vec<&str>)> = groups.into_iter().collect();
    groups.sort_by(|a, b| b.1.len().cmp(&a.1.len()).then_with(|| a.0.cmp(&b.0)));
    for (reason, names) in groups.iter().take(REASONS) {
        let _ = writeln!(text, "  {:>4}  {reason}  ({})", names.len(), names[0]);
    }
    if groups.len() > REASONS {
        let _ = writeln!(text, "        and {} more reasons", groups.len() - REASONS);
    }
}

fn detail(verdict: &Verdict) -> &str {
    match verdict {
        Verdict::Passed | Verdict::Hangs => "",
        Verdict::Refused(why) | Verdict::Wrong(why) | Verdict::Crashed(why) | Verdict::Broken(why) => why,
    }
}

/// The detail without what differs from program to program: names in
/// backticks, numbers, places.
fn reason(verdict: &Verdict) -> String {
    let line: &str = detail(verdict).lines().next().unwrap_or_default();
    let line: &str = line.rsplit_once(" at ").filter(|(_, place)| place.starts_with(|first: char| first.is_ascii_digit())).map_or(line, |(line, _)| line);
    let mut reason = String::new();
    let mut is_in_name: bool = false;
    for letter in line.chars() {
        match letter {
            '`' => {
                is_in_name = !is_in_name;
                reason.push_str(if is_in_name { "`" } else { "…`" });
            }
            _ if is_in_name => {}
            '0'..='9' if reason.ends_with('#') => {}
            '0'..='9' => reason.push('#'),
            _ => reason.push(letter),
        }
    }
    reason.chars().take(160).collect()
}

/// One line for each program.
pub fn list(outcomes: &[Outcome]) -> String {
    let mut text = String::new();
    for Outcome { name, verdict, functions, making, running } in outcomes {
        let kind: &str = match verdict {
            Verdict::Passed => "passed",
            Verdict::Refused(_) => "refused",
            Verdict::Wrong(_) => "wrong",
            Verdict::Crashed(_) => "crashed",
            Verdict::Hangs => "hangs",
            Verdict::Broken(_) => "broken",
        };
        let detail: String = detail(verdict).replace('\n', " | ");
        let _ = writeln!(text, "{kind}\t{name}\t{detail}\t{functions} functions, made in {:.1} ms, ran {:.0} ms", making.as_secs_f64() * 1e3, running.as_secs_f64() * 1e3);
    }
    text
}
