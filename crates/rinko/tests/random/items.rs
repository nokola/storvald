//! Functions that read and write the same items of a few lists again and
//! again, while now and then the list, its length or an index becomes another.

use std::fmt::Write;

use super::Maker;

impl Maker {
    pub fn items(&mut self, number: u32) {
        _ = writeln!(self.text, "\nfn i{number}(mut at: usize, mut near: usize) -> u32 {{");
        self.line(0, "let mut sum: u32 = 1;");
        self.line(0, "let numbers: [u32; 12] = [3, 1, 4, 1, 5, 9, 2, 6, 5, 3, 5, 8];");
        self.line(0, "let mut list: &[u32] = &numbers;");
        self.line(0, "let mut rows: Vec<[u32; 3]> = rows_of(8);");
        self.line(0, "let mut more: Vec<[u32; 3]> = rows_of(7);");
        self.line(0, "let mut boxed: Box<[u32; 3]> = Box::new([7, 8, 9]);");
        let statements: u32 = 2 + self.below(5);
        (0..statements).for_each(|_| self.item(0));
        let head: String = match self.below(4) {
            0 => format!("for turn in 0..{}usize {{", 1 + self.below(6)),
            1 => "for turn in 0..rows.len() {".into(),
            2 => "for turn in at..more.len() {".into(),
            _ => "for turn in 0..near {".into(),
        };
        self.line(0, &head);
        self.line(1, "sum = sum.wrapping_mul(5) ^ turn as u32;");
        let statements: u32 = 1 + self.below(7);
        (0..statements).for_each(|_| self.item(1));
        self.line(0, "}");
        let statements: u32 = self.below(4);
        (0..statements).for_each(|_| self.item(0));
        self.line(0, "sum");
        self.text.push_str("}\n");
    }

    /// Most of them leave the lists and the indexes as they are.
    fn item(&mut self, depth: u32) {
        let (one, other): (u32, u32) = (self.below(3), self.below(3));
        let rows: &str = ["rows", "rows", "more"][self.below(3) as usize];
        let at: &str = ["at", "at", "near", "at + 1", "near + at"][self.below(5) as usize];
        let text: String = match self.below(34) {
            0..5 => format!("sum = sum.wrapping_mul(3) ^ {rows}[{at}][{one}];"),
            5..9 => format!("{rows}[{at}][{one}] = {rows}[{at}][{other}].wrapping_add(sum);"),
            9 | 10 => format!("let row: &mut [u32; 3] = &mut {rows}[{at}]; row[{one}] ^= sum; row[near % 3] = row[{other}].wrapping_add(1);"),
            11 | 12 => format!("let row: [u32; 3] = {rows}[{at}]; sum ^= row[{one}] + 1;"),
            13 | 14 => format!("sum = sum.rotate_left(3) ^ {rows}.len() as u32;"),
            15 | 16 => format!("sum = sum.rotate_left(5) ^ list[{at}];"),
            17 | 18 => format!("boxed[{one}] = boxed[near].wrapping_mul(sum | 1);"),
            19 => format!("at = (at + {}) % 5;", 1 + one),
            20 => format!("near = rows[at][{one}] as usize % 4;"),
            21 => format!("change(&mut at, {other});"),
            22 => format!("if {rows}.len() < 12 {{ {rows}.push([sum, 1, 2]); }}"),
            23 => format!("{rows}.truncate({});", 3 + 2 * other),
            24 => "std::mem::swap(&mut rows, &mut more);".into(),
            25 => format!("{rows} = vec![[sum, 2, 3]; {}];", 3 + 2 * other),
            26 => format!("if let Some(last) = {rows}.pop() {{ sum ^= last[{one}]; }}"),
            27 => "if let [_, rest @ ..] = list { list = rest; }".into(),
            28 => format!("let old: Vec<[u32; 3]> = std::mem::replace(&mut {rows}, rows_of({})); sum ^= old.len() as u32;", 4 + 2 * one),
            29 => format!("let len: usize = {rows}.len(); drop({rows}); {rows} = rows_of({}); sum ^= len as u32;", 4 + 2 * one),
            30 => format!("let len: usize = {rows}.len(); sum ^= last_of({rows}) + len as u32; {rows} = rows_of({});", 4 + 2 * one),
            31 => format!("let first: u32 = boxed[0]; boxed = Box::new([sum, first, {other}]);"),
            32 => format!("for row in &mut {rows} {{ row[{one}] ^= sum; }}"),
            _ => format!("*black_box(&mut {rows}[{at}][{one}]) += {other};"),
        };
        self.line(depth, &text);
    }
}
