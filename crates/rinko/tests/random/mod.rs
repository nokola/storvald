//! Makes up programs: for mistakes that nobody thought of a test for.
//!
//! Each has functions that change a few locals of different types in loops,
//! and print them on the way. A panic comes only where one is caught, with a
//! value there whose `drop` prints it. A few functions are one small loop
//! over a list, with sums and indexes that fail at some turn. A few others
//! move values out of larger ones and set them again, and some of these values
//! panic when they are dropped. Others add numbers up close to where their
//! type ends, and panic where a sum does not fit. A few keep a value from one
//! turn of a loop to the next. The last few use the same items of a list again
//! and again. The same seed gives the same program.
//!
//! There are two forms of them. With an even seed most locals are read many
//! times, and printed at the end. With an odd one each is read once, or never:
//! only then does Rinko make one of two, or leave a copy out, and a mistake
//! with that shows only there.

mod head;
mod items;
mod numbers;
mod passing;
mod references;
mod small;
mod statements;
mod values;

use std::fmt::Write;

const FUNCTIONS: u32 = 16;
const HELPERS: u32 = 10;
const LOOPS: u32 = 8;
const NUMBERS: u32 = 8;
const MOVES: u32 = 8;
const KEEPS: u32 = 8;
const ITEMS: u32 = 8;
const DEPTH_AT_MOST: u32 = 3;

/// The types that the locals have. Each function has some of them.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Type {
    Number,
    Bool,
    Maybe,
    Pair,
    Kind,
    Three,
    MaybePair,
    Many,
    Token,
    Ring,
}

impl Type {
    fn is_copy(self) -> bool {
        !matches!(self, Type::Many | Type::Token)
    }
}

const TYPES: [(Type, &str, &str); 10] = [
    (Type::Number, "n", "u32"),
    (Type::Bool, "b", "bool"),
    (Type::Maybe, "m", "Option<u32>"),
    (Type::Pair, "p", "Pair"),
    (Type::Kind, "k", "Kind"),
    (Type::Three, "t", "[u32; 3]"),
    (Type::MaybePair, "o", "Option<(u32, Pair)>"),
    (Type::Many, "v", "Vec<u32>"),
    (Type::Token, "w", "Token"),
    (Type::Ring, "r", "Ring"),
];

pub fn random_program(seed: u32) -> String {
    let mut maker = Maker { dice: 0x9E37_79B9_7F4A_7C15 ^ (u64::from(seed) << 20), text: head::HEAD.to_string(), reads_once: seed % 2 == 1, names: 0, locals: Vec::new(), turns: Vec::new(), open_blocks: 0, helpers: Vec::new(), sums: Vec::new() };
    if maker.reads_once {
        (0..HELPERS).for_each(|number| maker.helper(number));
    }
    for number in 0..FUNCTIONS {
        maker.function(number);
    }
    for number in 0..LOOPS {
        maker.loop_over_list(number);
    }
    for number in 0..NUMBERS {
        maker.numbers(number);
    }
    for number in 0..MOVES {
        maker.moves(number);
    }
    for number in 0..KEEPS {
        maker.keeps_last(number);
    }
    for number in 0..ITEMS {
        maker.items(number);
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
    for number in 0..ITEMS {
        _ = writeln!(maker.text, "    show_items(i{number});");
    }
    for number in 0..NUMBERS {
        _ = writeln!(maker.text, "    show_numbers(n{number});");
    }
    maker.text.push_str("}\n");
    maker.text
}

struct Maker {
    dice: u64,
    text: String,
    reads_once: bool,
    names: u32,
    /// Of the function that is made now.
    locals: Vec<Local>,
    /// The loops' own numbers here, and what patterns bind: a name, and how
    /// often it may still be read.
    turns: Vec<(String, u32)>,
    open_blocks: u32,
    helpers: Vec<Helper>,
    /// Of the function with numbers that is made now.
    sums: Vec<String>,
}

struct Local {
    ty: Type,
    /// `(*x1)` behind a reference.
    name: String,
    can_change: bool,
    reads_left: u32,
    /// Its value was moved out.
    is_gone: bool,
    /// `None`: nothing can move out of it.
    open_blocks: Option<u32>,
}

/// A small function that the others call.
struct Helper {
    name: String,
    params: Vec<(Type, Pass)>,
    returns: Type,
}

/// How a function gets what it is called with.
#[derive(Clone, Copy, PartialEq)]
enum Pass {
    Value,
    Reference,
    /// `&mut`
    Change,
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

    /// How often a new local may be read.
    fn reads(&mut self) -> u32 {
        match self.below(8) {
            _ if !self.reads_once => u32::MAX,
            0 => 0,
            1..6 => 1,
            6 => 2,
            _ => u32::MAX,
        }
    }

    fn add_local(&mut self, ty: Type, name: &str) {
        let reads_left: u32 = self.reads();
        self.locals.push(Local { ty, name: name.into(), can_change: true, reads_left, is_gone: false, open_blocks: Some(self.open_blocks) });
    }

    fn add_turn(&mut self, name: &str) {
        let reads_left: u32 = self.reads();
        self.turns.push((name.into(), reads_left));
    }

    /// One of the numbers of these that `is_it` is true for.
    fn pick(&mut self, count: usize, is_it: impl Fn(&Maker, usize) -> bool) -> Option<usize> {
        let all: Vec<usize> = (0..count).filter(|at| is_it(self, *at)).collect();
        (!all.is_empty()).then(|| all[self.below(all.len() as u32) as usize])
    }

    /// The name of a number, or another number where each was read.
    fn turn(&mut self) -> String {
        let Some(at) = self.pick(self.turns.len(), |maker, at| maker.turns[at].1 > 0) else {
            return if self.below(4) == 0 { format!("{}u32", self.below(9)) } else { "fresh()".into() };
        };
        self.turns[at].1 -= 1;
        self.turns[at].0.clone()
    }

    /// A local of this type that a statement can change. Its new value may be
    /// read again.
    fn target(&mut self, ty: Type) -> Option<String> {
        let at: usize = self.pick(self.locals.len(), |maker, at| {
            let local: &Local = &maker.locals[at];
            local.ty == ty && local.can_change && !local.is_gone
        })?;
        let has_new_reader: bool = self.below(2) == 0;
        let local: &mut Local = &mut self.locals[at];
        local.reads_left = local.reads_left.max(has_new_reader.into());
        Some(local.name.clone())
    }

    /// The number of one that may be read, which is one time less then.
    fn readable(&mut self, ty: Type) -> Option<usize> {
        let at: usize = self.pick(self.locals.len(), |maker, at| {
            let local: &Local = &maker.locals[at];
            local.ty == ty && local.reads_left > 0 && !local.is_gone
        })?;
        self.locals[at].reads_left -= 1;
        Some(at)
    }

    /// The value of a local, where there is one.
    fn local(&mut self, ty: Type) -> String {
        match self.readable(ty) {
            Some(at) => self.locals[at].name.clone(),
            None => format!("({})", self.simple(ty)),
        }
    }

    /// The same, as a value that can be handed on: moved out of the local where
    /// that is possible.
    fn whole(&mut self, ty: Type) -> String {
        let Some(at) = self.readable(ty) else { return self.simple(ty) };
        let open_blocks: u32 = self.open_blocks;
        let local: &mut Local = &mut self.locals[at];
        if ty.is_copy() {
            return local.name.clone();
        }
        local.is_gone = local.open_blocks == Some(open_blocks);
        if local.is_gone { local.name.clone() } else { format!("{}.clone()", local.name) }
    }
}
