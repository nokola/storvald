//! Many edits in a row of one running program, picked at random: a rule, a
//! function, a field, a mistake. It never starts again, keeps what it holds,
//! and its memory stops growing. Each edit is a save of its file.
//!
//! `RINKO_EDITS=1000`: how many, and `RINKO_SEED`: which. A failure names both,
//! and leaves the program's source in its folder.

use std::collections::BTreeSet;

use super::*;

/// A few of them, for every run of the tests.
const EDITS: u32 = 60;

/// The program's source as the edits left it.
struct Source {
    version: u32,
    words: u32,
    /// What `answer` does, one function each.
    rules: Vec<Rule>,
    enemy: Vec<Extra>,
    game: Vec<Extra>,
    has_mistake: bool,
}

/// One more field.
#[derive(Clone)]
struct Extra {
    number: u32,
    kind: usize,
}

#[derive(Clone, Copy)]
struct Rule {
    kind: u32,
    by: u32,
}

/// A type with a `Default`, and how that one prints.
const KINDS: [(&str, &str); 9] = [
    ("u8", "0"),
    ("u64", "0"),
    ("f32", "0.0"),
    ("String", "\"\""),
    ("Vec<Place>", "[]"),
    ("Option<Box<Place>>", "None"),
    ("(u8, Place)", "(0, Place { x: 0 })"),
    ("std::collections::HashMap<u32, String>", "{}"),
    ("[Option<u16>; 3]", "[None, None, None]"),
];

impl Rule {
    fn code(self) -> String {
        let by: u32 = self.by;
        match self.kind {
            0 => format!("x.wrapping_add({by})"),
            1 => format!("x.wrapping_mul({by})"),
            2 => format!("(0..{by} % 7).fold(x, |sum, one| sum ^ (one << 3))"),
            _ => format!("[x, {by}, 9].iter().copied().filter(|one| one % 2 == {by} % 2).sum::<u32>()"),
        }
    }

    /// The same, compiled into the test.
    fn does(self, x: u32) -> u32 {
        let by: u32 = self.by;
        match self.kind {
            0 => x.wrapping_add(by),
            1 => x.wrapping_mul(by),
            2 => (0..by % 7).fold(x, |sum, one| sum ^ (one << 3)),
            _ => [x, by, 9].iter().copied().filter(|one| one % 2 == by % 2).fold(0, u32::wrapping_add),
        }
    }
}

impl Source {
    fn text(&self) -> String {
        let fields = |extras: &[Extra]| -> String { extras.iter().map(|one| format!("    f{}: {},\n", one.number, KINDS[one.kind].0)).collect() };
        let defaults: String = self.game.iter().map(|one| format!(", f{}: Default::default()", one.number)).collect();
        let shown: String = self.game.iter().map(|one| format!("text += &format!(\"{{:?}} \", self.f{});\n        ", one.number)).collect();
        let rules: String = self.rules.iter().enumerate().map(|(at, rule)| format!("fn rule_{at}(x: u32) -> u32 {{\n    {}\n}}\n\n", rule.code())).collect();
        let calls: String = (0..self.rules.len()).map(|at| format!("Box::new(rule_{at}), ")).collect();
        let mistake: &str = if self.has_mistake { "let _: u32 = \"a mistake\";\n        " } else { "" };
        format!(
            r#"use std::cell::RefCell;
use std::rc::Rc;

#[derive(Default, Clone, Debug, PartialEq)]
struct Place {{
    x: i32,
}}

#[derive(Default, Clone, Debug)]
struct Enemy {{
    health: u32,
{enemy}}}

struct Game {{
    frame: u32,
{game}    enemies: Vec<Enemy>,
    first: Rc<RefCell<Enemy>>,
    again: Rc<RefCell<Enemy>>,
}}

impl window::App for Game {{
    fn frame(&mut self) {{
        {mistake}self.frame += 1;
        self.enemies[1].health += 1;
        self.first.borrow_mut().health += 1;
        println!("version = {version} frame {{}} is_whole {{}} answer {{}} memory {{}} rest {{}}", self.frame, self.is_whole(), answer({words}), window::memory::own_bytes(), self.rest());
    }}
}}

impl Game {{
    fn is_whole(&self) -> bool {{
        self.enemies[1].health == self.frame && self.first.borrow().health == self.frame && Rc::ptr_eq(&self.first, &self.again)
    }}

    fn rest(&self) -> String {{
        let mut text = format!("{{:?}} ", Enemy {{ health: 7, ..self.enemies[1].clone() }});
        {shown}text
    }}
}}

{rules}fn answer(x: u32) -> u32 {{
    let rules: Vec<Box<dyn Fn(u32) -> u32>> = vec![{calls}];
    rules.iter().fold(x, |x, rule| rule(x))
}}

fn main() {{
    let first = Rc::new(RefCell::new(Enemy::default()));
    window::start(Game {{ frame: 0{defaults}, enemies: vec![Enemy::default(); 3], first: first.clone(), again: first }});
}}
"#,
            enemy = fields(&self.enemy),
            game = fields(&self.game),
            version = self.version,
            words = self.words,
        )
    }

    /// What the program prints behind `answer` and behind `rest`.
    fn expected(&self) -> (u32, String) {
        let fields: String = self.enemy.iter().map(|one| format!(", f{}: {}", one.number, KINDS[one.kind].1)).collect();
        let shown: String = self.game.iter().map(|one| format!("{} ", KINDS[one.kind].1)).collect();
        (self.rules.iter().fold(self.words, |x, rule| rule.does(x)), format!("Enemy {{ health: 7{fields} }} {shown}"))
    }

    /// One edit, and its name.
    fn change(&mut self, dice: &mut Dice) -> &'static str {
        self.version += 1;
        self.has_mistake = false;
        let new = |number: u32, dice: &mut Dice| Extra { number, kind: dice.below(KINDS.len() as u32) as usize };
        let number: u32 = self.version;
        match dice.below(12) {
            0..3 => {
                self.words = dice.below(1000);
                "a number in one function"
            }
            3..5 => {
                let at: usize = dice.below(self.rules.len() as u32) as usize;
                self.rules[at] = dice.rule();
                "a function's body"
            }
            5 if self.rules.len() < 12 => {
                self.rules.push(dice.rule());
                "a new function"
            }
            6 if self.rules.len() > 1 => {
                self.rules.pop();
                "a function less"
            }
            7 if self.enemy.len() < 8 => {
                self.enemy.insert(dice.below(self.enemy.len() as u32 + 1) as usize, new(number, dice));
                "a field in `Enemy`"
            }
            8 if !self.enemy.is_empty() => {
                self.enemy.remove(dice.below(self.enemy.len() as u32) as usize);
                "a field less in `Enemy`"
            }
            9 if self.game.len() < 8 => {
                self.game.insert(dice.below(self.game.len() as u32 + 1) as usize, new(number, dice));
                "a field in `Game`"
            }
            10 if !self.game.is_empty() => {
                self.game.remove(dice.below(self.game.len() as u32) as usize);
                "a field less in `Game`"
            }
            _ => {
                self.has_mistake = true;
                "a mistake"
            }
        }
    }
}

/// The same numbers for the same seed (`xorshift64`).
struct Dice(u64);

impl Dice {
    fn below(&mut self, end: u32) -> u32 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        ((self.0 >> 32) % u64::from(end)) as u32
    }

    fn rule(&mut self) -> Rule {
        Rule { kind: self.below(4), by: 1 + self.below(500) }
    }
}

fn from_env(name: &str, or: u32) -> u32 {
    std::env::var(name).ok().and_then(|text| text.parse().ok()).unwrap_or(or)
}

/// The word behind this one in a line.
fn after<'a>(line: &'a str, word: &str) -> &'a str {
    line.split_once(&format!(" {word} ")).unwrap_or_else(|| panic!("no `{word}` in `{line}`")).1
}

fn number_after(line: &str, word: &str) -> u64 {
    after(line, word).split(' ').next().and_then(|text| text.parse().ok()).unwrap_or_else(|| panic!("no number after `{word}` in `{line}`"))
}

#[test]
fn many_edits_in_a_row_leave_a_program_that_runs_on() {
    let (count, seed): (u32, u32) = (from_env("RINKO_EDITS", EDITS), from_env("RINKO_SEED", 1));
    let mut dice = Dice(0x9E37_79B9_7F4A_7C15 ^ u64::from(seed));
    let mut source = Source { version: 0, words: 1, rules: vec![Rule { kind: 0, by: 1 }], enemy: Vec::new(), game: Vec::new(), has_mistake: false };
    let live = Live::start_in_window("live-many", &source.text());
    live.until_printed("version = 0 ");

    let mut frame: u64 = 0;
    let mut took: Vec<(f32, &str)> = Vec::new();
    // With how many functions were new for the program.
    let mut slowest: Vec<(f32, usize, String)> = Vec::new();
    let mut before: &str = "the start";
    // After each edit: the program's and Rinko's.
    let mut memory: Vec<(u64, u64)> = Vec::new();
    for edit in 1..=count {
        let what: &str = source.change(&mut dice);
        let place = || format!("edit {edit} of seed {seed}, {what}");
        std::fs::write(live.folder.join("src/main.rs"), source.text()).unwrap();
        let news: News = live.until_news();
        let line: String = match (news, source.has_mistake) {
            (News::Mistakes { .. }, true) => live.until_printed("version = "),
            (News::Changed { milliseconds, functions, .. }, false) => {
                took.push((milliseconds, what));
                slowest.push((milliseconds, functions, format!("{}, after {before}", place())));
                live.until_printed(&format!("version = {} ", source.version))
            }
            (news, _) => panic!("{}: {news:?}", place()),
        };
        if !source.has_mistake {
            let (answer, rest): (u32, String) = source.expected();
            assert_eq!((number_after(&line, "answer"), after(&line, "rest")), (u64::from(answer), rest.as_str()), "{}", place());
        }
        assert!(after(&line, "is_whole").starts_with("true"), "{}: {line}", place());
        let now: u64 = number_after(&line, "frame");
        assert!(now > frame, "{}: {line} after frame {frame}", place());
        frame = now;
        before = what;
        memory.push((number_after(&line, "memory"), memory::own_bytes()));
    }

    let kinds: BTreeSet<&str> = took.iter().map(|(_, what)| *what).collect();
    for kind in kinds {
        let mut of_kind: Vec<f32> = took.iter().filter(|(_, what)| *what == kind).map(|(milliseconds, _)| *milliseconds).collect();
        of_kind.sort_by(f32::total_cmp);
        println!("{} times {kind}: half of them within {:.1} ms, the slowest {:.1} ms", of_kind.len(), of_kind[of_kind.len() / 2], of_kind[of_kind.len() - 1]);
    }
    slowest.sort_by(|one, other| other.0.total_cmp(&one.0));
    for (milliseconds, functions, edit) in slowest.iter().take(5) {
        println!("among the slowest: {milliseconds:.1} ms and {functions} functions, {edit}");
    }
    let mib = |bytes: u64| bytes as f64 / (1024.0 * 1024.0);
    let at = |part: usize| memory[(memory.len() - 1) * part / 4];
    for part in 0..=4 {
        println!("after {part}/4: the program has {:.1} MiB, Rinko {:.1} MiB", mib(at(part).0), mib(at(part).1));
    }
    if count >= 400 {
        let grown = |of: fn((u64, u64)) -> u64| mib(of(at(4))) - mib(of(at(2)));
        assert!(grown(|both| both.0) < 8.0, "the program's memory grows");
        assert!(grown(|both| both.1) < 100.0, "Rinko's memory grows");
    }
}
