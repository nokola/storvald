//! Values that move on some ways, in parts, and get a new value later: none of
//! this is a value used after it moved.

#[derive(Debug, Default)]
struct Star {
    name: String,
    notes: Vec<String>,
    size: u32,
}

struct Loud(&'static str);

impl Drop for Loud {
    fn drop(&mut self) {
        println!("{} is gone", self.0);
    }
}

fn in_parts(star: Star) -> String {
    let name = star.name;
    let count = star.notes.len();
    let notes = star.notes;
    format!("{name} {count} {notes:?} {}", star.size)
}

fn filled_again(mut star: Star) -> Star {
    let name = star.name;
    star.name = name + "!";
    let old = star;
    star = Star { size: old.size + 1, ..old };
    star
}

fn in_a_loop(words: Vec<String>) -> Vec<String> {
    let mut line = String::new();
    let mut lines = Vec::new();
    for word in words {
        if line.len() + word.len() > 6 {
            lines.push(line);
            line = String::new();
        }
        line += &word;
    }
    lines.push(line);
    lines
}

fn on_one_way(name: String, is_kept: bool) -> Option<String> {
    let found;
    if is_kept {
        found = Some(name);
    } else {
        drop(name);
        found = None;
    }
    found
}

fn ends_early(names: Vec<String>, wanted: &str) -> Result<Vec<String>, String> {
    for name in &names {
        if name == wanted {
            return Err(format!("{wanted} of {}", names.len()));
        }
    }
    Ok(names)
}

fn by_pattern(both: (Loud, Option<Loud>), all: [Loud; 4]) {
    let (first, second) = both;
    if let Some(second) = second {
        println!("second {}", second.0);
    }
    let [a, .., d] = all;
    println!("{} {} {}", first.0, d.0, a.0);
}

fn guarded(name: Option<String>) -> String {
    match name {
        Some(name) if name.is_empty() => "empty".into(),
        Some(name) if name.len() > 3 => name,
        Some(name) => name + "?",
        None => "none".into(),
    }
}

fn boxed(star: Box<Star>) -> (String, usize) {
    let Star { name, notes, .. } = *star;
    (name, notes.len())
}

fn taken(star: &mut Star) -> String {
    let notes = std::mem::take(&mut star.notes);
    let borrowed = &mut *star;
    borrowed.size += notes.len() as u32;
    let again = borrowed;
    again.size += 1;
    format!("{} {}", star.size, std::mem::replace(&mut star.name, "new".into()))
}

fn closures(name: String) -> usize {
    let long = name.clone();
    let count = move || long.len();
    let once = || name;
    let both = count() + count();
    both + once().len()
}

fn later(is_big: bool) -> u32 {
    let (small, big);
    small = 1;
    let size: u32;
    loop {
        if is_big {
            big = 10;
            size = big;
            break;
        }
        size = small;
        break;
    }
    size
}

fn from_a_loop() -> Vec<Vec<u32>> {
    let mut all = Vec::new();
    let mut row = vec![0];
    loop {
        let next = match row.last() {
            Some(&last) if last < 3 => { let mut next = row.clone(); next.push(last + 1); next }
            _ => break all,
        };
        all.push(row);
        row = next;
    }
}

/// Each use of a constant is a value of its own.
#[derive(Debug, PartialEq)]
struct Level(u8);

const LEVELS: (Level, [Level; 2]) = (Level(1), [Level(2), Level(3)]);
const FIRST: Level = LEVELS.0;

fn constants() -> (Level, Level, [Level; 2], Level) {
    let [_, last] = LEVELS.1;
    (LEVELS.0, FIRST, LEVELS.1, last)
}

fn star() -> Star {
    Star { name: "Vega".into(), notes: vec!["blue".into(), "near".into()], size: 2 }
}

fn main() {
    println!("{}", in_parts(star()));
    println!("{:?}", filled_again(star()));
    println!("{:?}", in_a_loop(["a", "bcd", "efg", "h", "ijklmnop"].map(String::from).to_vec()));
    println!("{:?} {:?}", on_one_way("a".into(), true), on_one_way("a".into(), false));
    println!("{:?} {:?}", ends_early(vec!["a".into(), "b".into()], "b"), ends_early(vec!["a".into()], "b"));
    by_pattern((Loud("one"), Some(Loud("two"))), [Loud("a"), Loud("b"), Loud("c"), Loud("d")]);
    println!("{} {} {}", guarded(None), guarded(Some("abc".into())), guarded(Some("abcd".into())));
    println!("{:?}", boxed(Box::new(star())));
    println!("{}", taken(&mut star()));
    println!("{} {} {}", closures("four".into()), later(true), later(false));
    println!("{:?}", from_a_loop());
    println!("{:?}", constants());
}
