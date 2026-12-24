//! Makes up programs: for mistakes that nobody thought of a test for.
//!
//! Each has functions that change a few locals of different types in loops,
//! and print them on the way. A panic comes only where one is caught, with a
//! value there whose `drop` prints it. A few functions are one small loop
//! over a list, with sums and indexes that fail at some turn. A few others
//! move values out of larger ones and set them again, and some of these values
//! panic when they are dropped. The last few keep a value from one turn of a
//! loop to the next. The same seed gives the same program.

use std::fmt::Write;

const FUNCTIONS: u32 = 16;
const LOOPS: u32 = 8;
const MOVES: u32 = 8;
const KEEPS: u32 = 8;
const DEPTH_AT_MOST: u32 = 3;

const HEAD: &str = r#"
#[derive(Clone, Copy, Debug, PartialEq)]
struct Pair {
    left: u32,
    both: (u32, u32),
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum Kind {
    Nothing,
    One(u32),
    Two { a: u32, pair: Pair },
}

impl Kind {
    fn number(&self) -> u32 {
        match self {
            Kind::Nothing => 7,
            Kind::One(one) => one.wrapping_mul(3),
            Kind::Two { a, pair } => a ^ pair.sum(),
        }
    }
}

impl Pair {
    fn sum(self) -> u32 {
        self.left.wrapping_add(self.both.0).wrapping_sub(self.both.1)
    }

    fn turn(&mut self) {
        *self = Pair { left: self.both.0, both: (self.both.1, self.left) };
    }
}

#[derive(Clone, Copy)]
struct Ring {
    next: &'static Ring,
    value: u32,
}

static ONE: Ring = Ring { next: &TWO, value: 1 };
static TWO: Ring = Ring { next: &THREE, value: 22 };
static THREE: Ring = Ring { next: &ONE, value: 333 };

/// Runs it from many places to many others.
fn show_loop(run: fn(&[u8], usize, usize, &mut [u8; 9]) -> String) {
    let list: [u8; 14] = [3, 1, 4, 1, 5, 9, 2, 60, 5, 3, 5, 80, 9, 7];
    for (from, until) in [(0, 0), (1, 2), (1, 5), (0, 9), (2, 8), (1, 13), (3, 14), (5, 15), (9, 4), (12, 40)] {
        for length in [14, 6] {
            let mut to: [u8; 9] = [0; 9];
            let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| run(&list[..length], from, until, &mut to)));
            println!("{from} {until} {length}: {:?} {to:?}", result.ok());
        }
    }
}

fn add_to(to: &mut u32, more: u32) -> u32 {
    let old: u32 = *to;
    *to = to.wrapping_add(more);
    old
}

/// Prints itself as it is when it is dropped, or when a panic does that.
struct Watch {
    count: u32,
    pair: Pair,
    maybe: Option<u32>,
    more: ([u32; 2], bool),
}

impl Drop for Watch {
    fn drop(&mut self) {
        print!("<{} {:?} {:?} {:?}> ", self.count, self.pair, self.maybe, self.more);
    }
}

const SMALL: [u32; 5] = [9, 1, 77, 4, 30];

/// Says when it is dropped. Some panic then, but only once and never on the
/// way of another panic: that would end the program.
struct Loud {
    number: u32,
    breaks: bool,
}

impl Drop for Loud {
    fn drop(&mut self) {
        print!("<{}> ", self.number);
        if std::mem::take(&mut self.breaks) && !std::thread::panicking() {
            panic!("dropped");
        }
    }
}

fn loud(number: u32) -> Loud {
    Loud { number: number % 1000, breaks: number % 11 == 5 }
}

enum Held {
    Nothing,
    One(Loud),
    Two(Loud, Loud),
    Boxed(Box<(Loud, Loud)>, Loud),
}

fn held(number: u32) -> Held {
    match number % 4 {
        0 => Held::Nothing,
        1 => Held::One(loud(number)),
        2 => Held::Two(loud(number), loud(number / 2)),
        _ => Held::Boxed(Box::new((loud(number), loud(number / 2))), loud(number / 3)),
    }
}

struct Case {
    one: Loud,
    two: (Loud, Loud),
    three: Held,
}

fn case(number: u32) -> Case {
    Case { one: loud(number), two: (loud(number / 2), loud(number / 3)), three: held(number / 5) }
}

fn put<T>(to: &mut T, new: T) {
    *to = new;
}

#[derive(Clone, Copy, Debug, PartialEq)]
struct Last {
    maybe: Option<u32>,
    count: u32,
}

const WORDS: [&str; 4] = ["", "a", "bc", "def"];

fn show_kept(run: fn(&[u32]) -> String) {
    for list in [&[1, 2, 2, 3][..], &[], &[5], &[5, 5, 5], &[0, 3, 3, 0, 7, 7, 7, 1, 2, 1, 2], &[4, 4, 6, 6, 4, 9, 9, 9, 8, 0, 0]] {
        println!("{} {}", list.len(), run(list));
    }
}

fn show_moves(run: fn(u32)) {
    for x in 0..12 {
        let result = std::panic::catch_unwind(|| run(x * x));
        println!("{x} {}", result.is_ok());
    }
}

fn larger<'a>(one: &'a u32, other: &'a u32) -> &'a u32 {
    if one > other { one } else { other }
}
"#;

/// The types that the locals have. Each function has some of them.
#[derive(Clone, Copy, PartialEq)]
enum Type {
    Number,
    Bool,
    Maybe,
    Pair,
    Kind,
    Three,
    MaybePair,
    Many,
    Ring,
}

const TYPES: [(Type, &str, &str); 9] = [
    (Type::Number, "n", "u32"),
    (Type::Bool, "b", "bool"),
    (Type::Maybe, "m", "Option<u32>"),
    (Type::Pair, "p", "Pair"),
    (Type::Kind, "k", "Kind"),
    (Type::Three, "t", "[u32; 3]"),
    (Type::MaybePair, "o", "Option<(u32, Pair)>"),
    (Type::Many, "v", "Vec<u32>"),
    (Type::Ring, "r", "Ring"),
];

pub fn random_program(seed: u32) -> String {
    let mut maker = Maker { dice: 0x9E37_79B9_7F4A_7C15 ^ (u64::from(seed) << 20), text: HEAD.to_string(), names: 0, locals: Vec::new(), turns: Vec::new() };
    for number in 0..FUNCTIONS {
        maker.function(number);
    }
    for number in 0..LOOPS {
        maker.loop_over_list(number);
    }
    for number in 0..MOVES {
        maker.moves(number);
    }
    for number in 0..KEEPS {
        maker.keeps_last(number);
    }
    // The seed is in it because a function that only moves keeps the lines that
    // its panics name: no two programs may have the same `main`.
    _ = writeln!(maker.text, "\nfn main() {{\n    // Program {seed}.\n    std::panic::set_hook(Box::new(|_| {{}}));");
    for number in 0..FUNCTIONS {
        _ = writeln!(maker.text, "    for (x, y) in [(0, 1), (5, 3), (1000, 77)] {{\n        println!(\"f{number} {{}}\", f{number}(x, y));\n    }}");
    }
    maker.text.push_str("    std::panic::set_hook(Box::new(|info| print!(\"{}:{} \", info.location().unwrap().line(), info.location().unwrap().column())));\n");
    for number in 0..LOOPS {
        _ = writeln!(maker.text, "    show_loop(l{number});");
    }
    for number in 0..MOVES {
        _ = writeln!(maker.text, "    show_moves(m{number});");
    }
    for number in 0..KEEPS {
        _ = writeln!(maker.text, "    show_kept(k{number});");
    }
    maker.text.push_str("}\n");
    maker.text
}

struct Maker {
    dice: u64,
    text: String,
    names: u32,
    /// Of the function that is made now.
    locals: Vec<(Type, String)>,
    /// The names of the loops' own numbers here, and of what patterns bind.
    turns: Vec<String>,
}

impl Maker {
    fn below(&mut self, end: u32) -> u32 {
        self.dice ^= self.dice << 13;
        self.dice ^= self.dice >> 7;
        self.dice ^= self.dice << 17;
        ((self.dice >> 32) % u64::from(end)) as u32
    }

    fn line(&mut self, depth: u32, text: &str) {
        _ = writeln!(self.text, "{}{text}", "    ".repeat(depth as usize + 1));
    }

    fn new_name(&mut self) -> String {
        self.names += 1;
        format!("x{}", self.names)
    }

    fn function(&mut self, number: u32) {
        _ = writeln!(self.text, "\nfn f{number}(x: u32, y: u32) -> u32 {{");
        self.turns = vec!["x".into(), "y".into()];
        self.locals.clear();
        self.line(0, "let mut sum: u32 = 1;");
        // Few of them now and then: a mistake can need a local that only one
        // step sets.
        let one_in: u32 = 1 + self.below(4);
        for (ty, name, of) in TYPES {
            for at in 0..2 {
                if self.below(one_in) > 0 {
                    continue;
                }
                // Made of the parameters only: the others are not there yet.
                let value: String = self.simple(ty);
                self.line(0, &format!("let mut {name}{at}: {of} = {value};"));
                self.locals.push((ty, format!("{name}{at}")));
            }
        }
        for _ in 0..1 + self.below(6) {
            self.block(0, 3);
        }
        // A copy of each: one that has its address taken is not in a register.
        for (ty, name) in self.locals.clone() {
            let value: String = if ty == Type::Ring { format!("{name}.value") } else { name };
            self.line(0, &format!("print!(\"{{:?}} \", {{ {value} }});"));
        }
        self.line(0, "sum");
        self.text.push_str("}\n");
    }

    fn turn(&mut self) -> String {
        let at: u32 = self.below(self.turns.len() as u32);
        self.turns[at as usize].clone()
    }

    fn simple(&mut self, ty: Type) -> String {
        let (one, number): (String, u32) = (self.turn(), self.below(9));
        match ty {
            Type::Number => format!("{one}.wrapping_add({number})"),
            Type::Bool => format!("{one} > {number}"),
            Type::Maybe => ["None::<u32>".to_string(), format!("Some({one})")][number as usize % 2].clone(),
            Type::Pair => format!("Pair {{ left: {one}, both: ({number}, 2) }}"),
            Type::Kind => ["Kind::Nothing".to_string(), format!("Kind::One({one})")][number as usize % 2].clone(),
            Type::Three => format!("[{one}, {number}, 1]"),
            Type::MaybePair => "None::<(u32, Pair)>".into(),
            Type::Many => format!("vec![{one}, {number}]"),
            Type::Ring => ["ONE", "TWO", "THREE"][number as usize % 3].into(),
        }
    }

    /// A local of this type.
    fn target(&mut self, ty: Type) -> Option<String> {
        let all: Vec<String> = self.locals.iter().filter(|(of, _)| *of == ty).map(|(_, name)| name.clone()).collect();
        (!all.is_empty()).then(|| all[self.below(all.len() as u32) as usize].clone())
    }

    /// The value of one, where there is one.
    fn local(&mut self, ty: Type) -> String {
        self.target(ty).unwrap_or_else(|| format!("({})", self.simple(ty)))
    }

    fn block(&mut self, depth: u32, count: u32) {
        let known: usize = self.turns.len();
        for _ in 0..1 + self.below(count) {
            self.statement(depth);
        }
        self.turns.truncate(known);
    }

    fn inner(&mut self, depth: u32, head: &str, bound: &[String]) {
        self.line(depth, &format!("{head} {{"));
        self.turns.extend_from_slice(bound);
        self.block(depth + 1, 4);
        self.turns.truncate(self.turns.len() - bound.len());
        self.line(depth, "}");
    }

    fn statement(&mut self, depth: u32) {
        let is_deep: bool = depth >= DEPTH_AT_MOST;
        match self.below(if is_deep { 10 } else { 21 }) {
            0..5 => {
                let ty: Type = TYPES[self.below(TYPES.len() as u32) as usize].0;
                let Some(to) = self.target(ty) else { return };
                let value: String = self.value(ty, 2);
                self.line(depth, &format!("{to} = {value};"));
            }
            5 => {
                let Some(number) = self.target(Type::Number) else { return };
                let more: String = self.value(Type::Number, 1);
                self.line(depth, &format!("let more: u32 = {more}; sum = sum.wrapping_mul(31) ^ add_to(&mut {number}, more);"));
            }
            6 => {
                let value: String = self.value(Type::Number, 2);
                self.line(depth, &format!("sum = sum.wrapping_mul(31).wrapping_add({value});"));
            }
            7 => {
                let Some(three) = self.target(Type::Three) else { return };
                let (value, at): (String, u32) = (self.value(Type::Number, 1), self.below(3));
                self.line(depth, &format!("{three}[{at}] = {value};"));
            }
            8 => {
                let (Some(pair), Some(other)) = (self.target(Type::Pair), self.target(Type::Pair)) else { return };
                let value: String = self.value(Type::Number, 1);
                let text: String = match self.below(3) {
                    0 => format!("{pair}.turn();"),
                    1 => format!("{pair}.both.1 = {value};"),
                    _ => format!("{pair}.both = ({other}.both.1, {pair}.both.0);"),
                };
                self.line(depth, &text);
            }
            9 => {
                let (name, value): (String, String) = (self.new_name(), self.value(Type::Number, 2));
                self.line(depth, &format!("let {name}: u32 = {value};"));
                self.turns.push(name);
            }
            10 | 11 => {
                let name: String = self.new_name();
                let head: String = match self.below(5) {
                    0 => format!("for {name} in 0..{}u32", self.below(7)),
                    1 => format!("for {name} in (1..{}u32).rev().step_by(2)", 1 + self.below(12)),
                    2 => format!("for {name} in {}", self.value(Type::Three, 1)),
                    3 => format!("for {name} in {}.iter().copied().filter(|one| one % 2 == {}).collect::<Vec<u32>>()", self.local(Type::Many), self.below(2)),
                    _ => format!("for ({name}, _) in {}.into_iter().zip({}..)", self.value(Type::Three, 0), self.below(3)),
                };
                self.inner(depth, &head, &[name]);
            }
            12 => {
                let test: String = self.value(Type::Bool, 2);
                self.inner(depth, &format!("if {test}"), &[]);
                if self.below(2) == 0 {
                    self.inner(depth, "else", &[]);
                }
            }
            13 | 14 => {
                let (one, other): (String, String) = (self.new_name(), self.new_name());
                let many: Option<String> = self.target(Type::Many);
                let (head, bound): (String, Vec<String>) = match self.below(if many.is_some() { 5 } else { 4 }) {
                    0 => (format!("if let Some({one}) = {}", self.value(Type::Maybe, 1)), vec![one]),
                    1 => (format!("if let Some(&{one}) = {}.as_ref()", self.local(Type::Maybe)), vec![one]),
                    2 => (format!("if let Some(({one}, Pair {{ both: ({other}, _), .. }})) = ({})", self.value(Type::MaybePair, 1)), vec![one, other]),
                    3 => (format!("if let Kind::Two {{ a: {one}, pair: Pair {{ left: {other}, .. }} }} = ({})", self.value(Type::Kind, 1)), vec![one, other]),
                    _ => (format!("while let Some({one}) = {}.pop()", many.unwrap_or_default()), vec![one]),
                };
                // A loop over a list must not make it longer.
                match head.starts_with("while") {
                    true => self.line(depth, &format!("{head} {{ sum = sum.wrapping_mul(17) ^ {}; }}", bound[0])),
                    false => self.inner(depth, &head, &bound),
                }
            }
            15 => {
                let (kind, one): (String, String) = (self.value(Type::Kind, 1), self.new_name());
                self.line(depth, &format!("match ({kind}) {{"));
                self.inner(depth + 1, "Kind::Nothing =>", &[]);
                self.inner(depth + 1, &format!("Kind::One({one}) =>"), std::slice::from_ref(&one));
                self.inner(depth + 1, "_ =>", &[]);
                self.line(depth, "}");
            }
            16 | 17 => self.keep(depth),
            18 | 19 => self.watch(depth),
            _ => {
                let Some(many) = self.target(Type::Many) else { return };
                let value: String = self.value(Type::Number, 1);
                self.line(depth, &format!("if {many}.len() < 9 {{ {many}.push({value}); }}"));
            }
        }
    }

    /// A loop that keeps a value of one turn for the ones after it, while what
    /// it was made of changes in each.
    fn keep(&mut self, depth: u32) {
        let (kept, turn, fresh, old): (String, String, String, String) = (self.new_name(), self.new_name(), self.new_name(), self.new_name());
        let known: usize = self.turns.len();
        let (ty, nothing, some, asks): (&str, &str, String, String) = match self.below(4) {
            0 => ("Option<u32>", "None", format!("Some({fresh})"), format!("if let Some({old}) = {kept}")),
            1 => ("Option<u32>", "None", format!("Some({fresh})"), format!("if let Some(&{old}) = {kept}.as_ref()")),
            2 => ("Option<(u32, Pair)>", "None", format!("Some((3, Pair {{ left: 1, both: ({fresh}, {turn}) }}))"), format!("if let Some((_, Pair {{ both: ({old}, _), .. }})) = {kept}")),
            _ => ("Kind", "Kind::Nothing", format!("Kind::One({fresh})"), format!("if let Kind::One({old}) = {kept}")),
        };
        self.line(depth, &format!("let mut {kept}: {ty} = {nothing};"));
        let turns: u32 = 2 + self.below(9);
        self.line(depth, &format!("for {turn} in 0..{turns}u32 {{"));
        self.turns.push(turn);
        let value: String = self.value(Type::Number, 2);
        self.line(depth + 1, &format!("let {fresh}: u32 = {value};"));
        self.turns.push(fresh);
        let test: String = self.value(Type::Bool, 2);
        self.line(depth + 1, &format!("if {test} {{ {kept} = {some}; }}"));
        self.block(depth + 1, 2);
        self.line(depth + 1, &format!("{asks} {{ sum = sum.wrapping_mul(31) ^ {old}; }}"));
        self.line(depth, "}");
        self.turns.truncate(known);
    }

    /// A function that takes a `Case` apart and puts it together again.
    fn moves(&mut self, number: u32) {
        /// The parts that move alone.
        const PARTS: [&str; 4] = ["case.one", "case.two.0", "case.two.1", "case.three"];
        _ = writeln!(self.text, "\nfn m{number}(x: u32) {{");
        self.line(0, "let mut case: Case = case(x * 7);");
        self.line(0, "let mut list: [Loud; 3] = [loud(x), loud(x + 1), loud(x + 2)];");
        self.line(0, "let mut boxed: Box<(Loud, Loud)> = Box::new((loud(x + 3), loud(x + 4)));");
        self.line(0, "let mut maybe: Option<Loud> = None;");
        let mut may_lack: [bool; 4] = [false; 4];
        for _ in 0..4 + self.below(9) {
            let (new, at): (String, usize) = (format!("loud(x * {} + {})", 1 + self.below(9), self.below(90)), self.below(4) as usize);
            let part: &str = PARTS[at];
            let when: String = format!("x % {} {} {}", 2 + self.below(4), ["==", "!=", "<"][self.below(3) as usize], self.below(3));
            match self.below(14) {
                0 | 1 => {
                    let new: String = if at == 3 { new.replacen("loud", "held", 1) } else { new };
                    self.line(0, &format!("{part} = {new};"));
                    may_lack[at] = false;
                }
                2 | 3 if !may_lack[at] => {
                    self.line(0, &format!("if {when} {{ drop({part}); }}"));
                    may_lack[at] = true;
                }
                4 if !may_lack[at] => {
                    let name: String = self.new_name();
                    self.line(0, &format!("let {name} = {part};"));
                    may_lack[at] = true;
                }
                5 if !may_lack[3] => {
                    self.line(0, &format!("if {when} {{"));
                    self.line(1, "match case.three {");
                    self.line(2, "Held::Two(one, _) => print!(\"{} \", one.number),");
                    self.line(2, "Held::Boxed(both, _) => {");
                    self.line(3, "let second = both.1;");
                    self.line(3, "print!(\"{} \", second.number);");
                    self.line(3, &format!("case.one = {new};"));
                    self.line(2, "}");
                    self.line(2, "Held::Nothing => maybe = None,");
                    self.line(2, "_ => {}");
                    self.line(1, "}");
                    self.line(0, "}");
                    may_lack[3] = true;
                }
                6 if at < 3 && !may_lack[at] => self.line(0, &format!("put(&mut {part}, {new});")),
                7 => self.line(0, &format!("maybe = if {when} {{ Some({new}) }} else {{ None }};")),
                8 => self.line(0, &format!("list[(x % 3) as usize] = {new};")),
                9 => self.line(0, &format!("boxed.{} = {new};", at % 2)),
                10 => self.line(0, &format!("if {when} {{ panic!(\"here\"); }}")),
                11 => {
                    self.line(0, "case = self::case(x);");
                    may_lack = [false; 4];
                }
                12 if !may_lack[0] => self.line(0, &format!("for turn in 0..3 {{ case.one = loud(x + turn); if {when} {{ maybe = Some({new}); }} }}")),
                _ => self.line(0, "if let Some(one) = maybe.take() { print!(\"{} \", one.number); }"),
            }
        }
        self.line(0, "print!(\"end \");");
        self.text.push_str("}\n");
    }

    /// A function with a loop that takes what the turn before has left, puts a
    /// new value there, and then asks about the old one.
    ///
    /// Most read each value only once, and none takes an address of one. The
    /// functions above print every local at their end: that is a second reader,
    /// and hides a mistake with a value that has one.
    fn keeps_last(&mut self, number: u32) {
        /// A type, the value before the first turn, new ones made of `one`, and
        /// what is asked about the old one: a pattern, and a number of it.
        type OfType = (&'static str, &'static str, [&'static str; 3], [(&'static str, &'static str); 2]);
        const TYPES: [OfType; 10] = [
            ("Option<u32>", "None", ["Some(one)", "Some(one / 2)", "(one % 3 != 0).then_some(one)"], [("Some(x)", "x"), ("None", "5")]),
            ("Option<(u32, u32)>", "None", ["Some((one, 1))", "Some((1, one / 2))", "one.checked_sub(3).map(|x| (x, one))"], [("Some((x, _))", "x"), ("Some((_, y))", "y")]),
            ("Option<&'static str>", "None", ["Some(WORDS[one as usize % 4])", "WORDS.get(one as usize).copied()", "Some(WORDS[one as usize % 2])"], [("Some(text)", "text.len() as u32"), ("None", "3")]),
            ("Option<Option<u32>>", "None", ["Some(Some(one))", "Some((one > 2).then_some(one))", "Some(None)"], [("Some(Some(x))", "x"), ("Some(None)", "9")]),
            ("Result<u32, bool>", "Err(false)", ["Ok(one)", "if one > 3 { Ok(one / 2) } else { Err(one == 2) }", "Err(true)"], [("Ok(x)", "x"), ("Err(x)", "u32::from(x) + 2")]),
            ("Kind", "Kind::Nothing", ["Kind::One(one)", "Kind::Two { a: one, pair: Pair { left: 1, both: (one, 2) } }", "if one > 3 { Kind::One(one) } else { Kind::Nothing }"], [("Kind::One(x)", "x"), ("Kind::Two { pair, .. }", "pair.both.0")]),
            ("Last", "Last { maybe: None, count: 0 }", ["Last { maybe: Some(one), count: one / 2 }", "Last { maybe: Some(one), ..last }", "Last { maybe: None, count: last.count + 1 }"], [("Last { maybe: Some(x), .. }", "x"), ("Last { count, .. }", "count")]),
            ("(Option<u32>, bool)", "(None, true)", ["(Some(one), one > 2)", "(last.0, one > 2)", "(Some(one), last.1)"], [("(Some(x), _)", "x"), ("(_, true)", "8")]),
            ("[Option<u32>; 2]", "[None; 2]", ["[Some(one), last[0]]", "[last[1], Some(one)]", "[Some(one), None]"], [("[Some(x), _]", "x"), ("[_, Some(x)]", "x")]),
            ("(u32, u32)", "(0, 0)", ["(one, last.0)", "(last.1, one)", "(one, one / 2)"], [("(x, _)", "x"), ("(1, y)", "y")]),
        ];
        let (ty, first, new, asked): OfType = TYPES[self.below(TYPES.len() as u32) as usize];
        let new: &str = new[self.below(3) as usize];
        let has_older: bool = self.below(3) == 0;
        let is_printed: bool = self.below(4) == 0;
        _ = writeln!(self.text, "\nfn k{number}(list: &[u32]) -> String {{");
        self.line(0, &format!("let mut last: {ty} = {first};"));
        if has_older {
            self.line(0, &format!("let mut older: {ty} = {first};"));
        }
        self.line(0, "let (mut count, mut sum, mut at): (u32, u32, usize) = (0, 1, 0);");
        self.line(0, "let mut text = String::new();");
        match self.below(3) {
            0 => self.line(0, "for &one in list {"),
            1 => self.line(0, "while at < list.len() { let one = list[at];"),
            _ => self.line(0, "loop { if at == list.len() { break; } let one = list[at];"),
        }
        self.line(1, "at += 1;");
        let when: String = format!("one % {} == {}", 2 + self.below(3), self.below(2));
        if self.below(4) == 0 {
            self.line(1, &format!("if {when} {{ sum += one; continue; }}"));
        }
        match self.below(6) {
            0 | 1 => self.line(1, &format!("let old = last; last = {new};")),
            2 => self.line(1, &format!("let new = {new}; let old = std::mem::replace(&mut last, new);")),
            3 => self.line(1, &format!("let old = last; if {when} {{ last = {new}; }}")),
            4 => self.line(1, &format!("let old = last; let new = {new}; if old != new {{ last = new; count += 1000; }}")),
            _ if ty.starts_with("Option") => self.line(1, &format!("let old = match {new} {{ Some(x) => last.replace(x), None => last.take() }};")),
            _ => self.line(1, &format!("let old = last; for turn in 0..2 {{ if turn == one {{ continue; }} last = {new}; }}")),
        }
        for _ in 0..1 + self.below(4) {
            let (pattern, answer): (&str, &str) = asked[self.below(2) as usize];
            match self.below(7) {
                0 => self.line(1, "if old != last { count += 1; }"),
                1 => self.line(1, &format!("if old == ({new}) {{ count += 10; }}")),
                2 | 3 => self.line(1, &format!("if let {pattern} = old {{ sum = sum.wrapping_mul(31) ^ ({answer}); }}")),
                4 => self.line(1, &format!("sum = sum.wrapping_mul(17) ^ match old {{ {pattern} => {answer}, _ => 77 }};")),
                5 if has_older => self.line(1, &format!("if older == old {{ count += 100; }} else if let {pattern} = older {{ sum = sum.wrapping_add({answer}); }}")),
                _ => self.line(1, &format!("if {when} && old == last {{ sum ^= count; }}")),
            }
        }
        if has_older {
            self.line(1, "older = old;");
        }
        if is_printed {
            self.line(1, "text += &format!(\"{:?} \", { old });");
        }
        if self.below(5) == 0 {
            self.line(1, "if count > 40 { break; }");
        }
        self.line(0, "}");
        let end: &str = if self.below(3) == 0 { "format!(\"{count} {sum} {at} {:?} {text}\", { last })" } else { "format!(\"{count} {sum} {at} {text}\")" };
        self.line(0, end);
        self.text.push_str("}\n");
    }

    /// A function that is one small loop, with sums of one type.
    fn loop_over_list(&mut self, number: u32) {
        let ty: &str = ["u8", "u16", "u32", "u64", "usize", "i8", "i32", "i64"][self.below(8) as usize];
        _ = writeln!(self.text, "\nfn l{number}(list: &[u8], from: usize, until: usize, to: &mut [u8; 9]) -> String {{");
        // Now and then so near to the largest number that a turn is too much.
        let start: String = match self.below(3) {
            0 => format!("{ty}::MAX - {}", 5 + self.below(60)),
            _ => self.below(20).to_string(),
        };
        self.line(0, &format!("let (mut sum, mut count): ({ty}, {ty}) = ({start}, 0);"));
        let step: u32 = 1 + self.below(3);
        let (before, head, after): (&str, String, String) = match self.below(8) {
            0 | 1 => ("", "for at in from..until {".into(), String::new()),
            2 => ("", "for at in from..=until {".into(), String::new()),
            3 => ("", "for at in (from..until).rev() {".into(), String::new()),
            4 => ("let mut at: usize = from;", "while at < until {".into(), format!("at += {step};")),
            5 => ("let mut at: usize = from.min(until);", "while at != until {".into(), "at += 1;".into()),
            6 => ("let mut at: usize = until;", "while at > from {".into(), format!("at -= {step};")),
            _ => ("", "for (at, one) in list.iter().enumerate().skip(from) {".into(), "sum ^= (*one & 1) as TYPE;".replace("TYPE", ty)),
        };
        self.line(0, before);
        self.line(0, &head);
        for _ in 0..1 + self.below(5) {
            let near: String = match self.below(4) {
                0 => format!("at - {}", 1 + self.below(2)),
                1 => format!("at + {}", 1 + self.below(3)),
                2 => format!("at * {} + 1", 1 + self.below(2)),
                _ => "at".into(),
            };
            let more: u32 = self.below(9);
            let text: String = match self.below(9) {
                0 | 1 => format!("sum += list[{near}] as {ty};"),
                2 => format!("sum = sum.wrapping_add(list[{near}] as {ty});"),
                3 => format!("to[at % 11] = list[{near}];"),
                4 => format!("count += (matches!(list[{near}], 3..=5 | 9) && {more} < at) as {ty};"),
                5 => format!("count += {more};"),
                6 => format!("sum += list[{near}] as {ty} + list[at] as {ty};"),
                7 => format!("count ^= if list[at] == {more} {{ (list[{near}] > {more}) as {ty} }} else {{ (sum > 90) as {ty} }};"),
                _ => format!("to[0] += (list[{near}] % 7 < 3) as u8;"),
            };
            self.line(1, &text);
        }
        self.line(1, &after);
        self.line(0, "}");
        self.line(0, "format!(\"{sum} {count}\")");
        self.text.push_str("}\n");
    }

    /// A loop that changes a value which a panic drops, and that may panic at
    /// a sum, an index or a division.
    fn watch(&mut self, depth: u32) {
        let (watch, turn): (String, String) = (self.new_name(), self.new_name());
        let known: usize = self.turns.len();
        self.line(depth, "let caught = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {");
        let (count, pair, maybe): (String, String, String) = (self.simple(Type::Number), self.simple(Type::Pair), self.simple(Type::Maybe));
        self.line(depth + 1, &format!("let mut {watch} = Watch {{ count: {count}, pair: {pair}, maybe: {maybe}, more: ([1, 2], false) }};"));
        let turns: u32 = 2 + self.below(7);
        self.line(depth + 1, &format!("for {turn} in 0..{turns}u32 {{"));
        self.turns.push(turn);
        for _ in 0..2 + self.below(5) {
            let (number, at): (String, u32) = (self.value(Type::Number, 1), self.below(2));
            let text: String = match self.below(11) {
                0 => format!("{watch}.count += {number} % 9;"),
                1 => format!("{watch}.count = SMALL[({number} % 6) as usize];"),
                2 => format!("{watch}.pair.left = 100 / ({number} % 7);"),
                3 => format!("{watch}.pair.both.{at} -= {number} % 3;"),
                4 => format!("{watch}.maybe = Some({number});"),
                5 => format!("if {} {{ {watch}.maybe = None; }}", self.value(Type::Bool, 1)),
                6 => format!("{watch}.more.0[{at}] = {number};"),
                7 => format!("{watch}.more = ([{watch}.count, {number}], {});", self.value(Type::Bool, 1)),
                8 => format!("{watch}.pair.turn();"),
                9 => format!("if {} {{ {watch} = Watch {{ count: {number}, pair: {watch}.pair, maybe: None, more: ([3, 4], true) }}; }}", self.value(Type::Bool, 1)),
                _ => format!("{watch}.more.0[({number} % 3) as usize] += 1;"),
            };
            self.line(depth + 2, &text);
        }
        self.line(depth + 1, "}");
        self.line(depth + 1, &format!("{watch}.count"));
        self.line(depth, "}));");
        self.line(depth, "sum = sum.wrapping_mul(31) ^ caught.unwrap_or(5);");
        self.turns.truncate(known);
    }

    fn value(&mut self, ty: Type, depth: u32) -> String {
        if depth == 0 || self.below(6) == 0 {
            return match self.below(3) {
                0 => self.simple(ty),
                _ if ty == Type::Many => format!("{}.clone()", self.local(ty)),
                _ => self.local(ty),
            };
        }
        let number = |maker: &mut Maker| maker.value(Type::Number, depth - 1);
        match ty {
            Type::Ring => format!("*{}.next", self.local(Type::Ring)),
            Type::Number => self.number(depth),
            Type::Bool => match self.below(5) {
                0 => format!("({} < {})", number(self), number(self)),
                1 => format!("!{}", self.value(Type::Bool, depth - 1)),
                2 => format!("({} == {})", self.value(Type::Maybe, depth - 1), self.value(Type::Maybe, depth - 1)),
                3 => format!("({} && {})", self.value(Type::Bool, depth - 1), self.value(Type::Bool, depth - 1)),
                _ => format!("{}.iter().any(|one| *one == {})", self.local(Type::Three), number(self)),
            },
            Type::Maybe => match self.below(6) {
                0 | 1 => format!("Some({})", number(self)),
                2 => format!("{}.map(|one| one ^ {})", self.value(Type::Maybe, depth - 1), number(self)),
                3 => format!("{}.checked_sub({})", number(self), number(self)),
                4 => format!("{}.first().copied()", self.local(Type::Many)),
                _ => format!("{}.map(|(one, pair)| one.wrapping_add(pair.left))", self.value(Type::MaybePair, depth - 1)),
            },
            Type::Pair => match self.below(3) {
                0 => format!("Pair {{ left: {}, ..{} }}", number(self), self.value(Type::Pair, depth - 1)),
                1 => format!("Pair {{ left: {}, both: ({}, {}) }}", number(self), number(self), number(self)),
                _ => format!("(if {} {{ {} }} else {{ {} }})", self.value(Type::Bool, depth - 1), self.value(Type::Pair, depth - 1), self.value(Type::Pair, depth - 1)),
            },
            Type::Kind => match self.below(3) {
                0 => format!("Kind::One({})", number(self)),
                1 => format!("Kind::Two {{ a: {}, pair: {} }}", number(self), self.value(Type::Pair, depth - 1)),
                _ => format!("(if {} {{ {} }} else {{ {} }})", self.value(Type::Bool, depth - 1), self.value(Type::Kind, depth - 1), self.value(Type::Kind, depth - 1)),
            },
            Type::Three => match self.below(3) {
                0 => format!("[{}, {}, {}]", number(self), number(self), number(self)),
                1 => {
                    let three: String = self.local(Type::Three);
                    format!("[{three}[2], {three}[0], {three}[1]]")
                }
                _ => format!("{}.map(|one| one.wrapping_mul({}))", self.value(Type::Three, depth - 1), number(self)),
            },
            Type::MaybePair => match self.below(3) {
                0 => "None::<(u32, Pair)>".into(),
                1 => format!("Some(({}, {}))", number(self), self.value(Type::Pair, depth - 1)),
                _ => format!("{}.zip(Some({}))", self.value(Type::Maybe, depth - 1), self.value(Type::Pair, depth - 1)),
            },
            Type::Many => match self.below(3) {
                0 => format!("{}.to_vec()", self.value(Type::Three, depth - 1)),
                1 => format!("{}.iter().map(|one| one ^ {}).collect::<Vec<u32>>()", self.local(Type::Many), number(self)),
                _ => format!("{}.into_iter().chain({}).collect::<Vec<u32>>()", self.value(Type::Maybe, depth - 1), self.value(Type::Three, depth - 1)),
            },
        }
    }

    fn number(&mut self, depth: u32) -> String {
        let one: String = self.value(Type::Number, depth - 1);
        match self.below(14) {
            0 => format!("{one}.wrapping_add({})", self.value(Type::Number, depth - 1)),
            1 => format!("{one}.wrapping_mul({})", self.below(100)),
            2 => format!("({one} ^ {})", self.value(Type::Number, depth - 1)),
            3 => format!("({one} >> {})", self.below(32)),
            4 => format!("({one} / {})", 1 + self.below(9)),
            5 => format!("{}.sum()", self.value(Type::Pair, depth - 1)),
            6 => format!("{}.number()", self.local(Type::Kind)),
            7 => format!("{}.unwrap_or({one})", self.value(Type::Maybe, depth - 1)),
            8 => format!("{}[({one} % 3) as usize]", self.local(Type::Three)),
            9 => format!("(*larger(&{one}, &{}))", self.value(Type::Number, depth - 1)),
            10 => format!("{}.iter().fold({one}, |all, one| all.rotate_left(3) ^ one)", self.local(Type::Many)),
            11 => format!("{}.value", self.local(Type::Ring)),
            12 => format!("u32::from({})", self.value(Type::Bool, depth - 1)),
            _ => self.turn(),
        }
    }
}
