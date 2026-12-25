//! `rinko::build`: from Rust source to steps.
//!
//! `same_as_rustc` runs programs. Here is what running does not show: how the
//! steps look, what is refused, and where a panic says it was.

#[path = "../project/mod.rs"]
mod project;
#[cfg(feature = "other-computers")]
mod other_computers;
mod library;
mod parts;
mod source;
mod sweep;
mod uses;

use rinko::build::check::check;
use rinko::build::build;
use rinko::steps::{BlockId, Built, DropWhat, End, LocalId, Operand, Place, Step, StepKind, Value};

use source::{bodies, in_source, owner, refusal_of, steps_of, steps_of_all};

#[test]
fn a_match_on_many_numbers_is_one_switch() {
    let steps: String = steps_of("pub fn name(n: u8) -> u8 { match n { 0 => 5, 1 => 6, 2 | 3 => 7, 200 => 8, _ => 9 } }", "name");
    assert_eq!(steps.matches("switch").count(), 1, "{steps}");
    assert!(steps.contains("switch _1 [0: b1, 1: b2, 2: b3, 3: b3, 200: b4, otherwise: b5]"), "{steps}");
}

#[test]
fn a_value_that_always_moves_needs_no_drop_and_no_flag() {
    let source: &str = "pub fn give(text: String) -> Option<String> { let kept = text; Some(kept) }";
    let steps: String = steps_of(source, "give");
    assert!(steps.contains("0 flags") && !steps.contains("drop("), "{steps}");
}

#[test]
fn a_value_that_moves_sometimes_has_a_flag() {
    let source: &str = "pub fn run(text: String, gives: bool) { if gives { take(text) } } fn take(_: String) {}";
    let steps: String = steps_of(source, "run");
    assert!(steps.contains("1 flags") && steps.contains("drop(_1) if flag0"), "{steps}");
}

#[test]
fn a_variant_that_was_taken_out_leaves_nothing_to_look_at() {
    let source: &str = "pub fn length(text: Option<String>) -> usize { match text { Some(text) => text.len(), None => 0 } }";
    let steps: String = steps_of(source, "length");
    assert_eq!(steps.matches("discriminant(").count(), 1, "{steps}");
    assert_eq!(steps.matches("drop(").count(), 1, "{steps}");
}

#[test]
fn a_borrowed_constant_is_made_once_for_all() {
    let source: &str = "pub fn list(n: usize) -> &'static i32 { &[1, 2 + 3][n] } pub fn text() -> &'static Option<String> { &None }";
    let list: String = steps_of(source, "list");
    assert!(list.contains("&promoted0") && list.contains("[_1]"), "{list}");
    assert!(steps_of(source, "text").contains("&promoted0"));
}

#[test]
fn a_borrowed_value_that_can_change_is_not_shared() {
    let source: &str = "use std::cell::Cell; const ZERO: Cell<i32> = Cell::new(0); pub fn set() -> i32 { ZERO.set(5); ZERO.get() }";
    let steps: String = steps_of(source, "set");
    assert!(!steps.contains("promoted"), "{steps}");
}

#[test]
fn an_included_file_has_its_real_length() {
    let source: &str = "pub fn count() -> usize { let all = include_bytes!(\"three.bin\"); all.len() } pub static BYTES: &[u8] = include_bytes!(concat!(\"three\", \".bin\"));";
    let count: String = steps_of(source, "count");
    assert!(count.contains("b\"\\x01\\x02\\x03\"") && count.contains("[u8; 3]"), "{count}");
    assert!(steps_of(source, "BYTES").contains("b\"\\x01\\x02\\x03\""));
}

#[test]
fn a_missing_file_is_named() {
    let refusal = refusal_of("pub static BYTES: &[u8] = include_bytes!(\"nowhere.bin\");", "BYTES");
    assert!(refusal.what.contains("nowhere.bin"), "{refusal}");
}

#[test]
fn a_field_has_its_place_in_the_type() {
    let source: &str = "pub struct A { x: u8, y: (u16, B) } pub struct B { z: u32 } pub fn at() -> usize { std::mem::offset_of!(A, y.1.z) }";
    let steps: String = steps_of(source, "at");
    assert!(steps.contains("&(*_1).1.1.0"), "{steps}");
}

#[test]
fn what_rinko_cant_do_is_named() {
    assert_eq!(refusal_of("pub fn wait() { let _ = async || 1; }", "wait").what, "async closures");
    let assembly: &str = "pub fn stop() { unsafe { std::arch::asm!(\"nop\") } }";
    assert_eq!(refusal_of(assembly, "stop").what, "inline assembly");
}

/// rust-analyzer does not find it, and takes the `into` for a mistake.
#[test]
fn an_impl_for_a_type_of_others_in_a_function_is_refused() {
    let source: &str = "pub fn name() -> String { struct Local; impl From<Local> for String { fn from(_: Local) -> String { String::new() } } Local.into() }";
    let refusal = refusal_of(source, "name");
    assert_eq!((refusal.what.as_str(), refusal.is_mistake), ("`impl From<Local> for String` inside of a function", false));
}

#[test]
fn a_mistake_says_where() {
    let source: &str = "pub fn wrong() -> u32 {\n    let text = \"x\";\n    text\n}";
    let refusal = refusal_of(source, "wrong");
    assert!(refusal.is_mistake, "{refusal:?}");
    assert_eq!(refusal.span.start as usize, source.rfind("text").unwrap());
}

#[test]
fn a_match_without_an_arm_runs_until_it_gets_there() {
    let source: &str = "pub enum Handler { Opened, Saved } pub fn run(handler: Handler) -> i32 { match handler { Handler::Opened => 1 } }";
    let steps: String = steps_of(source, "run");
    assert!(steps.contains("unreachable: no code for `Handler::Saved` yet"), "{steps}");
    // Which number it is nobody works out.
    let steps: String = steps_of("pub fn run(at: u8) -> u8 { match at { 0..=9 => 1, 11.. => 2 } }", "run");
    assert!(steps.contains("unreachable: no code for this value yet"), "{steps}");
}

#[test]
fn what_has_no_code_is_told_with_its_place() {
    let gaps_of = |source: &str| {
        in_source(source, |db, krate| {
            let built = build(db, bodies(db, krate).remove(0).key).unwrap();
            built.gaps.iter().map(|gap| (source[gap.span.start as usize..].split(' ').next().unwrap().to_string(), gap.text.to_string())).collect::<Vec<_>>()
        })
    };
    let one = |at: &str, text: &str| vec![(at.to_string(), format!("no code for {text} yet"))];
    assert_eq!(gaps_of("pub fn run(at: (Option<u8>, bool)) -> u8 { match at { (Some(n), true) => n, (None, _) => 0 } }"), one("match", "`(Some(_), false)`"));
    assert_eq!(gaps_of("pub fn run(at: &Star) { let show = move || match at { Star::Blue => 1 }; show(); } pub enum Star { Red(u8), Blue, White }"), one("match", "`&Star::Red(_)` and `&Star::White`"));
    assert_eq!(gaps_of("pub fn run(at: Option<u8>) -> u8 { let Some(n) = at; n }"), one("Some(n)", "`None`"));
    assert_eq!(gaps_of("pub fn run(at: u8) -> u8 { match at {} }"), one("match", "any value"));
    assert_eq!(gaps_of("pub fn run(at: Result<u8, std::convert::Infallible>) -> u8 { let Ok(n) = at; match n { 0 => 1, n if n > 3 => 2, _ => 3 } }"), []);
}

#[test]
fn a_panic_names_the_method_and_not_its_receiver() {
    let source: &str = "pub fn first(all: &[i32]) -> i32 {\n    *all\n        .first()\n        .unwrap()\n}";
    in_source(source, |db, krate| {
        let body = bodies(db, krate).remove(0);
        let built: Built<'_> = build(db, body.key).unwrap();
        let calls = built.steps.blocks.iter().filter(|block| matches!(block.end, End::Call(_)));
        let places: Vec<usize> = calls.map(|block| block.end_span.start as usize).collect();
        assert_eq!(places, [source.find("first()").unwrap(), source.find("unwrap()").unwrap()]);
    });
}

/// Every other test trusts `check`: breaks good steps, and looks whether it
/// says so.
#[test]
fn the_check_finds_what_is_wrong() {
    let source: &str = "pub fn run(text: String) -> usize { let other = text; other.len() }";
    let faults_after = |break_it: &dyn Fn(&mut Built<'_>)| {
        in_source(source, |db, krate| {
            let key = bodies(db, krate).remove(0).key;
            let mut built: Built<'_> = build(db, key).unwrap();
            break_it(&mut built);
            check(db, owner(db, key), &built, false).join("\n")
        })
    };
    assert_eq!(faults_after(&|_| {}), "");
    let without_drop = faults_after(&|built| {
        for block in &mut built.steps.blocks {
            if let End::Drop { then, .. } = block.end {
                block.end = End::Goto(then);
            }
        }
    });
    assert!(without_drop.contains("nobody drops it"), "{without_drop}");
    let dropped_twice = faults_after(&|built| {
        let last = BlockId(built.steps.blocks.len() as u32 - 1);
        let twice = End::Drop { place: Place::of(LocalId(1)), what: DropWhat::All, flag: None, then: last };
        let block = built.steps.blocks.iter_mut().find(|block| matches!(block.end, End::Drop { .. })).unwrap();
        block.end = twice;
    });
    assert!(dropped_twice.contains("it was dropped after"), "{dropped_twice}");
    let not_set = faults_after(&|built| built.steps.blocks[0].steps.clear());
    assert!(not_set.contains("used before it was set"), "{not_set}");
    let moved_twice = faults_after(&|built| {
        let from = Operand::Move(Place::of(LocalId(1)));
        let step = Step::new(StepKind::Set { to: Place::of(LocalId(2)), value: Value::Use(from) }, Default::default());
        built.steps.blocks[0].steps.insert(0, step);
    });
    assert!(moved_twice.contains("it was moved after"), "{moved_twice}");
}

/// Prints the steps of a file: `RINKO_TRIAL=file cargo test --test build trial
/// -- --ignored --nocapture`.
#[test]
#[ignore = "a tool, not a test"]
fn trial() {
    let path: String = std::env::var("RINKO_TRIAL").expect("RINKO_TRIAL");
    for (name, steps) in source::steps_of_all(&std::fs::read_to_string(path).unwrap()) {
        println!("=== {name}\n{steps}");
    }
}

#[test]
fn a_panic_drops_what_others_can_see_and_leaves_memory_behind() {
    let source: &str = "pub fn add(cell: &std::cell::RefCell<u32>, names: Vec<String>, index: usize) -> usize {
        let mut held = cell.borrow_mut();
        let copy = names.clone();
        *held += 1;
        copy[index].len()
    }";
    let steps: String = steps_of(source, "add");
    let lists: Vec<&str> = steps.lines().filter_map(|line| line.split_once("// at a panic:")).map(|(_, list)| list.trim()).collect();
    assert!(!lists.is_empty(), "{steps}");
    assert!(lists.iter().all(|list| *list == lists[0] && list.matches("drop(").count() == 1), "{steps}");
}

#[test]
fn a_loop_that_is_told_to_stop_gives_its_locks_back() {
    let source: &str = "pub fn wait(lock: &std::sync::Mutex<u32>) {
        let _outer = lock.lock();
        loop {
            let _inner = lock.lock();
        }
    }";
    let steps: String = steps_of(source, "wait");
    let back: &str = steps.lines().rfind(|line| line.contains("goto")).unwrap();
    assert_eq!(back.matches("drop(").count(), 1, "{steps}");
}

#[test]
fn a_futures_flags_outlive_its_waits() {
    let source: &str = "pub async fn wait(lock: &std::sync::Mutex<u32>, moves: bool) {
        let guard = lock.lock();
        if moves { drop(guard); }
        std::future::ready(1).await;
        std::future::ready(2).await;
    }";
    let steps: String = steps_of_all(source).into_iter().map(|(_, steps)| steps).collect();
    let (_, keeps) = steps.split_once("keeps").unwrap();
    assert!(keeps.contains("types") && steps.contains("flag0 = true"), "{steps}");
}
