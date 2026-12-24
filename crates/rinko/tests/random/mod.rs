//! Makes up programs: for mistakes that nobody thought of a test for.
//!
//! Each has functions that change a few locals of different types in loops,
//! and print them on the way. Nothing in them overflows or panics. The same
//! seed gives the same program.

use std::fmt::Write;

const FUNCTIONS: u32 = 16;
const DEPTH_AT_MOST: u32 = 3;

const HEAD: &str = "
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

fn add_to(to: &mut u32, more: u32) -> u32 {
    let old: u32 = *to;
    *to = to.wrapping_add(more);
    old
}

fn larger<'a>(one: &'a u32, other: &'a u32) -> &'a u32 {
    if one > other { one } else { other }
}
";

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
    maker.text.push_str("\nfn main() {\n");
    for number in 0..FUNCTIONS {
        _ = writeln!(maker.text, "    for (x, y) in [(0, 1), (5, 3), (1000, 77)] {{\n        println!(\"f{number} {{}}\", f{number}(x, y));\n    }}");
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
        match self.below(if is_deep { 10 } else { 19 }) {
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
