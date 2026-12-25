//! Functions that change a few locals of different types in loops.

use std::fmt::Write;

use super::{DEPTH_AT_MOST, Local, Maker, TYPES, Type};

impl Maker {
    pub fn function(&mut self, number: u32) {
        _ = writeln!(self.text, "\nfn f{number}(x: u32, y: u32) -> u32 {{");
        let reads: u32 = if self.reads_once { 3 } else { u32::MAX };
        self.turns = vec![("x".into(), reads), ("y".into(), reads)];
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
                self.add_local(ty, &format!("{name}{at}"));
            }
        }
        if self.reads_once {
            (0..4 + self.below(12)).for_each(|_| self.statement(0));
        } else {
            (0..1 + self.below(6)).for_each(|_| self.block(0, 3));
        }
        // A copy of each: one that has its address taken is not in a register.
        for Local { name, reads_left, is_gone, .. } in std::mem::take(&mut self.locals) {
            let is_printed: bool = !self.reads_once || (reads_left > 0 && !is_gone && self.below(3) > 0);
            if is_printed {
                self.print(0, &name);
            }
        }
        self.line(0, "sum");
        self.text.push_str("}\n");
    }

    pub fn block(&mut self, depth: u32, count: u32) {
        let (turns, locals): (usize, usize) = (self.turns.len(), self.locals.len());
        for _ in 0..1 + self.below(count) {
            self.statement(depth);
        }
        self.turns.truncate(turns);
        self.locals.truncate(locals);
    }

    pub fn inner(&mut self, depth: u32, head: &str, bound: &[String]) {
        self.line(depth, &format!("{head} {{"));
        bound.iter().for_each(|name| self.add_turn(name));
        self.open_blocks += 1;
        self.block(depth + 1, 4);
        self.open_blocks -= 1;
        self.turns.truncate(self.turns.len() - bound.len());
        self.line(depth, "}");
    }

    pub fn statement(&mut self, depth: u32) {
        if self.reads_once && self.below(2) == 0 {
            return match self.below(if depth < DEPTH_AT_MOST { 9 } else { 8 }) {
                0 | 1 => self.refer(depth),
                2..8 => self.pass_on(depth),
                _ => self.refer_back(depth),
            };
        }
        let is_deep: bool = depth >= DEPTH_AT_MOST;
        match self.below(if is_deep { 11 } else { 22 }) {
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
                let Some(pair) = self.target(Type::Pair) else { return };
                let text: String = match self.below(3) {
                    0 => format!("{pair}.turn();"),
                    1 => format!("{pair}.both.1 = {};", self.value(Type::Number, 1)),
                    _ => format!("{pair}.both = ({}.both.1, {pair}.both.0);", self.local(Type::Pair)),
                };
                self.line(depth, &text);
            }
            9 => {
                let (name, value): (String, String) = (self.new_name(), self.value(Type::Number, 2));
                self.line(depth, &format!("let {name}: u32 = {value};"));
                self.add_turn(&name);
            }
            10 => {
                let Some(token) = self.target(Type::Token) else { return };
                let value: String = self.value(Type::Number, 1);
                self.line(depth, &format!("{token}.add({value});"));
            }
            11 | 12 => {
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
            13 => {
                let test: String = self.value(Type::Bool, 2);
                self.inner(depth, &format!("if {test}"), &[]);
                if self.below(2) == 0 {
                    self.inner(depth, "else", &[]);
                }
            }
            14 | 15 => {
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
            16 => {
                let (kind, one): (String, String) = (self.value(Type::Kind, 1), self.new_name());
                self.line(depth, &format!("match ({kind}) {{"));
                self.inner(depth + 1, "Kind::Nothing =>", &[]);
                self.inner(depth + 1, &format!("Kind::One({one}) =>"), std::slice::from_ref(&one));
                self.inner(depth + 1, "_ =>", &[]);
                self.line(depth, "}");
            }
            17 | 18 => self.keep(depth),
            19 | 20 => self.watch(depth),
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
        // `asks` and `asked_part` go around the name.
        let which: u32 = self.below(4);
        let (ty, nothing, some, asks, asked_part): (&str, &str, String, String, &str) = match which {
            0 => ("Option<u32>", "None", format!("Some({fresh})"), format!("if let Some({old}) = "), ""),
            1 => ("Option<u32>", "None", format!("Some({fresh})"), format!("if let Some(&{old}) = "), ".as_ref()"),
            2 => ("Option<(u32, Pair)>", "None", format!("Some((3, Pair {{ left: 1, both: ({fresh}, {turn}) }}))"), format!("if let Some((_, Pair {{ both: ({old}, _), .. }})) = "), ""),
            _ => ("Kind", "Kind::Nothing", format!("Kind::One({fresh})"), format!("if let Kind::One({old}) = "), ""),
        };
        self.line(depth, &format!("let mut {kept}: {ty} = {nothing};"));
        let turns: u32 = 2 + self.below(9);
        self.line(depth, &format!("for {turn} in 0..{turns}u32 {{"));
        self.open_blocks += 1;
        self.add_turn(&turn);
        let value: String = self.value(Type::Number, 2);
        self.line(depth + 1, &format!("let {fresh}: u32 = {value};"));
        if !self.reads_once {
            self.add_turn(&fresh);
        }
        let test: String = self.value(Type::Bool, 2);
        // Asks for what the turn before has left.
        let before: String = if self.reads_once && self.below(2) == 0 { self.new_name() } else { kept.clone() };
        if before != kept {
            self.line(depth + 1, &format!("let {before} = {kept};"));
        }
        self.line(depth + 1, &format!("if {test} {{ {kept} = {some}; }}"));
        self.block(depth + 1, 2);
        self.open_blocks -= 1;
        self.line(depth + 1, &format!("{asks}{before}{asked_part} {{ sum = sum.wrapping_mul(31) ^ {old}; }}"));
        self.line(depth, "}");
        self.turns.truncate(known);
        if self.reads_once {
            self.add_local([Type::Maybe, Type::Maybe, Type::MaybePair, Type::Kind][which as usize], &kept);
        }
    }

    /// A loop that changes a value which a panic drops, and that may panic at
    /// a sum, an index or a division.
    fn watch(&mut self, depth: u32) {
        let (watch, turn): (String, String) = (self.new_name(), self.new_name());
        let known: usize = self.turns.len();
        // With `move`, and none of the locals in it, no address of one is
        // taken for the closure.
        let how: &str = if self.reads_once { "move " } else { "" };
        let outside: Vec<Local> = if self.reads_once { std::mem::take(&mut self.locals) } else { Vec::new() };
        self.line(depth, &format!("let caught = std::panic::catch_unwind(std::panic::AssertUnwindSafe({how}|| {{"));
        self.open_blocks += 1;
        let (count, pair, maybe): (String, String, String) = (self.simple(Type::Number), self.simple(Type::Pair), self.simple(Type::Maybe));
        self.line(depth + 1, &format!("let mut {watch} = Watch {{ count: {count}, pair: {pair}, maybe: {maybe}, more: ([1, 2], false) }};"));
        let turns: u32 = 2 + self.below(7);
        self.line(depth + 1, &format!("for {turn} in 0..{turns}u32 {{"));
        self.open_blocks += 1;
        self.add_turn(&turn);
        for _ in 0..2 + self.below(5) {
            if self.reads_once && self.below(3) == 0 {
                self.pass_on(depth + 2);
                continue;
            }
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
        self.open_blocks -= 2;
        if self.reads_once {
            self.locals = outside;
        }
        self.line(depth, "sum = sum.wrapping_mul(31) ^ caught.unwrap_or(5);");
        self.turns.truncate(known);
    }
}
