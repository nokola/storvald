//! Statements that take the address of a value, or read an item of a list, and
//! change what is there before the value that was read is used.

use super::{Maker, TYPES, Type};

impl Maker {
    pub fn refer(&mut self, depth: u32) {
        let all: Vec<(Type, &str, &str)> = TYPES.into_iter().filter(|(ty, ..)| ty.is_copy()).collect();
        let (ty, _, of): (Type, &str, &str) = all[self.below(all.len() as u32) as usize];
        let [one, copy, near] = [(); 3].map(|()| self.new_name());
        let (first, second, new): (String, String, String) = (self.value(ty, 1), self.value(ty, 1), self.value(ty, 1));
        let (at, other_at): (String, String) = (self.turn_or_local(), self.turn_or_local());
        let test: String = self.value(Type::Bool, 1);
        let two_of_a_list: String = format!("let mut {one}: [{of}; 2] = [{first}, {second}]; let mut at = ({at} % 2) as usize;");
        let two: String = format!("let ({one}, other): ({of}, {of}) = ({first}, {second});");
        // By a call, or by an address that the steps themselves do not know.
        let is_called: bool = self.below(2) == 0;
        let set = |what: &str, to: &str| if is_called { format!("change(&mut {what}, {to});") } else { format!("*black_box(&mut {what}) = {to};") };
        let kind: u32 = self.below(9);
        let lines: [String; 2] = match kind {
            0 => [
                format!("let mut {one}: {of} = {first}; let {near} = &mut {one};"),
                format!("let mut {copy} = *{near}; *{near} = {second};"),
            ],
            1 => [
                format!("let {one}: {of} = {first}; let {near} = &{one};"),
                format!("let mut {copy} = {one}; {} show({near});", set(&copy, &second)),
            ],
            2 => [
                format!("let mut {one}: {of} = {first}; let mut {copy} = {one};"),
                set(&one, &second),
            ],
            3 => [
                format!("{two} let mut {near} = &{one}; let far = &mut {near}; let before = &**far;"),
                format!("*far = &other; let mut {copy} = *before; show({near});"),
            ],
            4 => [
                two_of_a_list,
                format!("let {near} = &mut {one}[at]; let mut {copy} = *{near}; at = 1 - at; *{near} = {new}; show(&{one}[at]);"),
            ],
            5 => [
                two_of_a_list,
                format!("let before = at; let mut {copy} = {one}[at]; at = ({other_at} % 2) as usize; {one}[at] = {new}; show(&{one}[before]);"),
            ],
            6 => [
                format!("{two_of_a_list} let mut {copy} = {one}[at];"),
                format!("for turn in 0..4 {{ let before = {one}[at]; at = (at + turn) % 2; {one}[at] = {copy}; {copy} = before; let {near} = &{one}[at]; at = 1 - at; show({near}); }}"),
            ],
            7 => [
                format!("{two} let mut {near} = &{one}; let mut before = &other; let mut {copy} = other;"),
                format!("for turn in 0..3 {{ before = &*{near}; {near} = if turn == 1 && {test} {{ &{one} }} else {{ &other }}; {copy} = *before; show(before); }}"),
            ],
            _ => [
                format!("{two} let mut {near}: Option<&{of}> = None;"),
                format!("if {test} {{ {near} = Some(&{one}); }} let mut {copy} = *{near}.unwrap_or(&other);"),
            ],
        };
        lines.iter().for_each(|line| self.line(depth, line));
        if matches!(kind, 0 | 2) {
            self.add_local(ty, &one);
        }
        self.add_local(ty, &copy);
    }

    /// A loop that asks for what the turn before has left, by its address.
    pub fn refer_back(&mut self, depth: u32) {
        let (ty, _, of): (Type, &str, &str) = TYPES[self.below(TYPES.len() as u32) as usize];
        let [kept, near, turn, fresh] = [(); 4].map(|()| self.new_name());
        let (known, turns): (usize, u32) = (self.turns.len(), 2 + self.below(5));
        self.line(depth, &format!("let mut {kept}: {of}; let mut {near}: Option<&{of}> = None;"));
        self.line(depth, &format!("for {turn} in 0..{turns}u32 {{"));
        self.open_blocks += 1;
        self.add_turn(&turn);
        let value: String = self.value(ty, 2);
        self.line(depth + 1, &format!("let {fresh}: {of} = {value};"));
        self.block(depth + 1, 2);
        self.open_blocks -= 1;
        self.turns.truncate(known);
        self.line(depth + 1, &format!("if let Some(one) = {near} {{ show(one); }}"));
        self.line(depth + 1, &format!("{kept} = {fresh}; {near} = Some(&{kept});"));
        self.line(depth, "}");
    }

    fn turn_or_local(&mut self) -> String {
        if self.below(2) == 0 { self.turn() } else { self.local(Type::Number) }
    }
}
