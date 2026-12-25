//! Functions with sums of and questions about a few numbers of one type, some
//! of them close to where the type ends: a check that is left out shows as a
//! panic that does not come.

use std::fmt::Write;

use super::Maker;

const NAMES: [&str; 4] = ["a", "b", "c", "d"];
const DEPTH_AT_MOST: u32 = 2;

impl Maker {
    pub fn numbers(&mut self, number: u32) {
        let ty: &str = ["i8", "u8", "i16", "u16", "i32", "u32", "i64", "u64", "usize"][self.below(9) as usize];
        _ = writeln!(self.text, "\nfn n{number}(x: i64) -> String {{");
        let shift: u32 = self.below(9);
        self.line(0, &format!("let (mut a, mut b): ({ty}, {ty}) = (x as {ty}, (x >> {shift}) as {ty});"));
        let (c, d): (String, String) = (self.near_an_end(ty), self.near_an_end(ty));
        self.line(0, &format!("let (mut c, mut d): ({ty}, {ty}) = ({c}, {d});"));
        self.sums.clear();
        (0..3 + self.below(8)).for_each(|_| self.number_statement(ty, 0));
        let end: &str = if self.reads_once { ["a.to_string()", "b.to_string()", "c.to_string()", "d.to_string()"][self.below(4) as usize] } else { "format!(\"{a} {b} {c} {d}\")" };
        self.line(0, end);
        self.text.push_str("}\n");
    }

    fn number_block(&mut self, ty: &str, depth: u32, head: &str) {
        self.line(depth, &format!("{head} {{"));
        (0..1 + self.below(3)).for_each(|_| self.number_statement(ty, depth + 1));
        self.line(depth, "}");
    }

    fn number_statement(&mut self, ty: &str, depth: u32) {
        let to: &str = self.number_name();
        match self.below(if depth < DEPTH_AT_MOST { 14 } else { 9 }) {
            0..4 => {
                let value: String = self.number_sum(ty);
                self.line(depth, &format!("{to} = {value};"));
            }
            4 => {
                let (sign, other): (&str, String) = (["+", "-", "*"][self.below(3) as usize], self.number_or_constant(ty));
                self.line(depth, &format!("{to} {sign}= {other};"));
            }
            5 => {
                let (asked, one, other): (String, String, String) = (self.number_question(ty), self.number_or_constant(ty), self.number_sum(ty));
                self.line(depth, &format!("{to} = if {asked} {{ {one} }} else {{ {other} }};"));
            }
            6 => {
                let (from, small): (&str, &str) = (self.number_name(), ["u8", "i8", "u16", "i32"][self.below(4) as usize]);
                self.line(depth, &format!("{to} = {from} as {small} as {ty};"));
            }
            7 => {
                let (from, first, asked): (&str, u32, String) = (self.number_name(), self.below(9), self.number_question(ty));
                let end: &str = ["", " && ASKED", " || ASKED"][self.below(3) as usize];
                self.line(depth, &format!("{to} = (matches!({from}, {first}..={} | 20 | 21){}) as {ty};", first + 3, end.replace("ASKED", &asked)));
            }
            8 => {
                let (one, other): (&str, &str) = (self.number_name(), self.number_name());
                self.line(depth, &format!("({one}, {other}) = ({other}, {one});"));
            }
            9 | 10 => {
                let asked: String = self.number_question(ty);
                self.number_block(ty, depth, &format!("if {asked}"));
                if self.below(2) == 0 {
                    self.number_block(ty, depth, "else");
                }
            }
            11 => {
                let turns: u32 = 1 + self.below(9);
                self.number_block(ty, depth, &format!("for _ in 0..{turns}"));
            }
            12 => {
                // Something changes between the question and what asks for its
                // answer.
                let (asked, other): (String, String) = (self.number_question(ty), self.number_question(ty));
                let between: String = match self.below(3) {
                    0 => format!("{to} = {};", self.number_sum(ty)),
                    1 => format!("*black_box(&mut is) = {other};"),
                    _ => format!("is = is != ({other});"),
                };
                self.number_block(ty, depth, &format!("let mut is = {asked}; {between} if is"));
            }
            _ => {
                let from: &str = self.number_name();
                self.line(depth, &format!("match {from} {{"));
                let first: u32 = self.below(5);
                self.number_block(ty, depth + 1, &format!("{first} | 7 =>"));
                self.number_block(ty, depth + 1, "8..=40 =>");
                self.number_block(ty, depth + 1, "_ =>");
                self.line(depth, "}");
            }
        }
    }

    fn number_name(&mut self) -> &'static str {
        NAMES[self.below(4) as usize]
    }

    fn near_an_end(&mut self, ty: &str) -> String {
        let far: u32 = self.below(12);
        match self.below(4) {
            0 => format!("({ty}::MAX - {far})"),
            1 => format!("({ty}::MIN + {far})"),
            _ => far.to_string(),
        }
    }

    fn number_or_constant(&mut self, ty: &str) -> String {
        if self.below(3) == 0 { self.near_an_end(ty) } else { self.number_name().into() }
    }

    fn number_question(&mut self, ty: &str) -> String {
        let (one, other): (&str, String) = (self.number_name(), self.number_or_constant(ty));
        format!("{one} {} {other}", ["<", "<=", ">", ">=", "==", "!="][self.below(6) as usize])
    }

    /// Now and then one that is there already: it is worked out once where that
    /// is right.
    fn number_sum(&mut self, ty: &str) -> String {
        if !self.sums.is_empty() && self.below(4) == 0 {
            let at: u32 = self.below(self.sums.len() as u32);
            return self.sums[at as usize].clone();
        }
        let sum: String = self.new_number_sum(ty);
        self.sums.push(sum.clone());
        sum
    }

    fn new_number_sum(&mut self, ty: &str) -> String {
        let (one, other): (&str, String) = (self.number_name(), self.number_or_constant(ty));
        let (more, less): (u32, u32) = (self.below(9), self.below(9));
        match self.below(16) {
            0..3 => format!("{one} + {other}"),
            3 | 4 => format!("{one} - {other}"),
            5 => format!("{one} * {other}"),
            6 => format!("{one} / {other}"),
            7 => format!("{one} % {}", 1 + more),
            8 => format!("{one} & {other}"),
            9 => format!("({one} | {other}) ^ {more}"),
            10 => format!("{one} >> {}", more % 8),
            11 => format!("{one} << ({other} & 7)"),
            12 => format!("{one}.wrapping_sub({other})"),
            13 => format!("{one}.wrapping_mul({other})"),
            14 => format!("{one} + {more} - {less}"),
            _ => format!("{one} - {more} + {less}"),
        }
    }
}
