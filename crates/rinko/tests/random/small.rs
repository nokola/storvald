//! Functions of one shape each.

use std::fmt::Write;

use super::Maker;

impl Maker {
    /// A function that is one small loop, with sums of one type.
    pub fn loop_over_list(&mut self, number: u32) {
        let ty: &str = ["u8", "u16", "u32", "u64", "usize", "i8", "i32", "i64"][self.below(8) as usize];
        _ = writeln!(self.text, "\nfn l{number}(list: &[u8], from: usize, until: usize, to: &mut [u8; 9]) -> String {{");
        // Now and then so near to the largest number that a turn is too much.
        let start: String = match self.below(3) {
            0 => format!("{ty}::MAX - {}", 5 + self.below(60)),
            _ => self.below(20).to_string(),
        };
        self.line(0, &format!("let (mut sum, mut count): ({ty}, {ty}) = ({start}, 0);"));
        let mut from: &str = "list";
        if self.reads_once {
            let (name, made): (&str, &str) = [
                ("list", ""),
                ("near", "let (mut near, mut other): (&[u8], &[u8]) = (list, &list[1..]);"),
                ("mine", "let (mut mine, mut other): (Vec<u8>, Vec<u8>) = (list.to_vec(), vec![4; 12]);"),
                ("grid.cells", "let grid = &mut Grid { cells: list.to_vec(), more: vec![4; 12] };"),
            ][self.below(4) as usize];
            from = name;
            self.line(0, &format!("let mut was: usize = 0; {made}"));
        }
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
            let mut item: String = format!("{from}[{near}]");
            if self.reads_once && self.below(2) == 0 {
                let name: String = self.new_name();
                self.line(1, &format!("let {name}: u8 = {item};"));
                item = name;
            }
            let text: String = match self.below(if self.reads_once { 14 } else { 9 }) {
                0 | 1 => format!("sum += {item} as {ty};"),
                2 => format!("sum = sum.wrapping_add({item} as {ty});"),
                3 => format!("to[at % 11] = {item};"),
                4 => format!("count += (matches!({item}, 3..=5 | 9) && {more} < at) as {ty};"),
                5 => format!("count += {more};"),
                6 => format!("sum += {item} as {ty} + {from}[at] as {ty};"),
                7 => format!("count ^= if {from}[at] == {more} {{ ({item} > {more}) as {ty} }} else {{ (sum > 90) as {ty} }};"),
                8 => format!("to[0] += ({item} % 7 < 3) as u8;"),
                9 => format!("to[was % 9] = {item}; was = {near};"),
                10 => format!("let old = was; was = {near}; sum = sum.wrapping_add((old % 5) as {ty});"),
                11 => format!("let old = count; count = {item} as {ty}; sum = sum.wrapping_add(old);"),
                12 if ["mine", "grid.cells"].contains(&from) => format!("{from}[{near}] = {item} % 50 + {more};"),
                _ => match from {
                    "near" => "(near, other) = (other, near);".into(),
                    "mine" => "std::mem::swap(&mut mine, &mut other);".into(),
                    "grid.cells" => "std::mem::swap(&mut grid.cells, &mut grid.more);".into(),
                    _ => format!("sum += {item} as {ty};"),
                },
            };
            self.line(1, &text);
        }
        self.line(1, &after);
        self.line(0, "}");
        let end: &str = match self.below(4) {
            0 if self.reads_once => "String::new()",
            1 if self.reads_once => "count.to_string()",
            2 if self.reads_once => "sum.to_string()",
            _ => "format!(\"{sum} {count}\")",
        };
        self.line(0, end);
        self.text.push_str("}\n");
    }

    /// A function that takes a `Case` apart and puts it together again.
    pub fn moves(&mut self, number: u32) {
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
            let other: usize = self.below(3) as usize;
            match self.below(if self.reads_once { 19 } else { 14 }) {
                0 | 1 => {
                    let new: String = self.by_way_of(if at == 3 { new.replacen("loud", "held", 1) } else { new });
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
                    let new: String = self.by_way_of(new);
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
                6 if at < 3 && !may_lack[at] => {
                    let new: String = self.by_way_of(new);
                    self.line(0, &format!("put(&mut {part}, {new});"));
                }
                7 => {
                    let new: String = self.by_way_of(new);
                    self.line(0, &format!("maybe = if {when} {{ Some({new}) }} else {{ None }};"));
                }
                8 => {
                    let new: String = self.by_way_of(new);
                    self.line(0, &format!("list[(x % 3) as usize] = {new};"));
                }
                9 => {
                    let new: String = self.by_way_of(new);
                    self.line(0, &format!("boxed.{} = {new};", at % 2));
                }
                10 => self.line(0, &format!("if {when} {{ panic!(\"here\"); }}")),
                11 => {
                    self.line(0, "case = self::case(x);");
                    may_lack = [false; 4];
                }
                12 if !may_lack[0] => self.line(0, &format!("for turn in 0..3 {{ case.one = loud(x + turn); if {when} {{ maybe = Some({new}); }} }}")),
                14 if at < 3 && !may_lack[at] => {
                    let new: String = self.by_way_of(new);
                    self.line(0, &format!("let old = std::mem::replace(&mut {part}, {new}); {} = old;", PARTS[other]));
                    may_lack[other] = false;
                }
                15 if at < 3 && at != other && !may_lack[at] && !may_lack[other] => {
                    let other: &str = PARTS[other];
                    self.line(0, &format!("let old = {part}; {part} = {other}; {other} = old;"));
                }
                16 | 17 if at < 3 && !may_lack[at] => {
                    let to: &str = ["maybe = Some(HERE);", "list[(x % 3) as usize] = HERE;"][other % 2];
                    self.line(0, &to.replace("HERE", part));
                    may_lack[at] = true;
                }
                18 => {
                    let new: String = new.replacen("loud", "held", 1);
                    self.line(0, &format!("let mut new = {new}; if {when} {{ new = through(held(x)); }} case.three = new;"));
                    may_lack[3] = false;
                }
                _ => self.line(0, "if let Some(one) = maybe.take() { print!(\"{} \", one.number); }"),
            }
        }
        self.line(0, "print!(\"end \");");
        self.text.push_str("}\n");
    }

    /// A new value, now and then by way of a local or a function.
    fn by_way_of(&mut self, new: String) -> String {
        if !self.reads_once {
            return new;
        }
        let name: String = self.new_name();
        match self.below(4) {
            0 => return new,
            1 => return format!("through({new})"),
            2 => self.line(0, &format!("let {name} = {new};")),
            _ => self.line(0, &format!("let {name} = through({new});")),
        }
        name
    }

    /// A function with a loop that takes what the turn before has left, puts a
    /// new value there, and then asks about the old one.
    ///
    /// Most read each value only once, and none takes an address of one. The
    /// functions above print every local at their end: that is a second reader,
    /// and hides a mistake with a value that has one.
    pub fn keeps_last(&mut self, number: u32) {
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
}
