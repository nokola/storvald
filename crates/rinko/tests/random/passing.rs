//! Statements that only hand values on, and the small functions that they
//! call: what Rinko leaves most steps out of.

use std::fmt::Write;

use super::{Helper, Local, Maker, Pass, TYPES, Type};

impl Maker {
    /// Hands a value to a new local, or to one that is there.
    pub fn pass_on(&mut self, depth: u32) {
        let (ty, _, of): (Type, &str, &str) = TYPES[self.below(TYPES.len() as u32) as usize];
        let name: String = self.new_name();
        let new: String = match self.below(19) {
            0..3 => format!("let mut {name}: {of} = {};", self.value(ty, 2)),
            3 | 4 => format!("let mut {name} = {};", self.whole(ty)),
            5 | 6 => {
                let Some(to) = self.target(ty) else { return };
                let test: String = if self.below(2) == 0 { format!("if {} ", self.value(Type::Bool, 1)) } else { String::new() };
                let value: String = self.whole(ty);
                return self.line(depth, &format!("{test}{{ {to} = {value}; }}"));
            }
            7 => format!("let mut {name}: {of}; if {} {{ {name} = {}; }} else {{ {name} = {}; }}", self.value(Type::Bool, 1), self.whole(ty), self.whole(ty)),
            8 => {
                let value: String = self.whole(ty);
                let Some(to) = self.target(ty) else { return };
                format!("let new = {value}; let mut {name}: {of} = std::mem::replace(&mut {to}, new);")
            }
            9 => {
                let (Some(one), Some(other)) = (self.target(ty), self.target(ty)) else { return };
                return match ty {
                    _ if one == other => {}
                    _ if !ty.is_copy() => self.line(depth, &format!("std::mem::swap(&mut {one}, &mut {other});")),
                    _ => self.line(depth, &format!("let old = {one}; {one} = {other}; {other} = old;")),
                };
            }
            10 => {
                let copy: &str = if ty.is_copy() { "" } else { ".clone()" };
                format!("let near: &{of} = &{}; let mut {name}: {of} = (*near){copy};", self.local(ty))
            }
            11 => format!("let mut {name}: {of} = loop {{ if {} {{ break {}; }} break {}; }};", self.value(Type::Bool, 1), self.whole(ty), self.whole(ty)),
            12 => {
                let other: String = self.new_name();
                let of_other: Type = TYPES[self.below(TYPES.len() as u32) as usize].0;
                let values: (String, String) = (self.whole(ty), self.whole(of_other));
                self.line(depth, &format!("let (mut {name}, mut {other}) = ({}, {});", values.0, values.1));
                self.add_local(of_other, &other);
                return self.add_local(ty, &name);
            }
            13 => {
                let value: String = self.whole(ty);
                return self.print(depth, &value);
            }
            14 => return self.call_many_times(depth, ty),
            15 | 16 => return self.give_away(depth),
            _ => match self.change(ty, &name) {
                Some(call) => call,
                None => return,
            },
        };
        self.line(depth, &new);
        self.add_local(ty, &name);
    }

    /// Prints a copy.
    pub fn print(&mut self, depth: u32, value: &str) {
        self.line(depth, &format!("print!(\"{{:?}} \", {{ {value} }});"));
    }

    /// A small function. It has at most a few steps, so that most calls of it
    /// are copied into the function that calls it.
    pub fn helper(&mut self, number: u32) {
        let any = |maker: &mut Maker| TYPES[maker.below(TYPES.len() as u32) as usize].0;
        let returns: Type = any(self);
        let mut params: Vec<(Type, Pass)> = Vec::new();
        for at in 0..1 + self.below(3) {
            let pass: Pass = match self.below(5) {
                0 if at == 0 => Pass::Change,
                1 if params.first().is_none_or(|first| first.1 != Pass::Change) => Pass::Reference,
                _ => Pass::Value,
            };
            params.push((any(self), pass));
        }
        self.turns.clear();
        self.locals.clear();
        let mut head = String::new();
        for (at, (ty, pass)) in params.iter().enumerate() {
            let of: &str = TYPES.iter().find(|(one, ..)| one == ty).map_or("", |(.., of)| of);
            let (name, text): (String, String) = match pass {
                Pass::Value => (format!("a{at}"), format!("mut a{at}: {of}, ")),
                Pass::Reference => (format!("(*a{at})"), format!("a{at}: &{of}, ")),
                Pass::Change => (format!("(*a{at})"), format!("a{at}: &mut {of}, ")),
            };
            head += &text;
            let open_blocks: Option<u32> = (*pass == Pass::Value).then_some(self.open_blocks);
            let reads_left: u32 = self.reads();
            self.locals.push(Local { ty: *ty, name, can_change: *pass != Pass::Reference, reads_left, is_gone: false, open_blocks });
        }
        // One that is never copied gets its parameters in registers.
        let attribute: &str = ["", "#[inline]", "#[inline(never)]"][self.below(3) as usize];
        let of: &str = TYPES.iter().find(|(one, ..)| *one == returns).map_or("", |(.., of)| of);
        _ = writeln!(self.text, "\n{attribute}\nfn h{number}({}) -> {of} {{", head.trim_end_matches(", "));
        (0..self.below(4)).for_each(|_| self.pass_on(0));
        // It may write over what it got: a caller that reads that again has
        // to have a copy.
        for (at, (ty, _)) in params.iter().enumerate().filter(|(_, (_, pass))| *pass == Pass::Value) {
            if self.below(2) == 0 && !self.locals[at].is_gone {
                let text: String = match ty {
                    // Nothing leaves this one out.
                    Type::Token => format!("black_box(&mut a{at}).add({});", 1 + self.below(9)),
                    _ => format!("a{at} = {};", self.simple(*ty)),
                };
                self.line(0, &text);
                self.locals[at].reads_left = 1;
            }
        }
        let value: String = if self.below(2) == 0 { self.whole(returns) } else { self.value(returns, 1) };
        self.line(0, &value);
        self.text.push_str("}\n");
        self.helpers.push(Helper { name: format!("h{number}"), params, returns });
    }

    /// A call of a small function with a value of this type.
    pub fn call(&mut self, ty: Type, depth: u32) -> Option<String> {
        let at: usize = self.helper_for(ty, false)?;
        let mut args: Vec<String> = Vec::new();
        for (ty, pass) in self.helpers[at].params.clone() {
            let value: String = self.value(ty, depth);
            args.push(if pass == Pass::Reference { format!("&({value})") } else { value });
        }
        Some(format!("{}({})", self.helpers[at].name, args.join(", ")))
    }

    /// The same call in each turn of a loop, with what is there before it.
    fn call_many_times(&mut self, depth: u32, ty: Type) {
        let Some(at) = self.helper_for(ty, false) else { return };
        let mut args: Vec<String> = Vec::new();
        for (ty, pass) in self.helpers[at].params.clone() {
            let (name, value): (String, String) = (self.new_name(), self.whole(ty));
            let value: String = if self.below(2) == 0 { value } else { format!("through({value})") };
            self.line(depth, &format!("let {name} = {value};"));
            args.push(match pass {
                Pass::Reference => format!("&{name}"),
                _ if !ty.is_copy() => format!("{name}.clone()"),
                _ if self.below(2) == 0 => format!("through({name})"),
                _ => name,
            });
        }
        let turns: u32 = 2 + self.below(3);
        self.line(depth, &format!("for _ in 0..{turns} {{ show(&{}({})); }}", self.helpers[at].name, args.join(", ")));
    }

    /// Reads parts of a value, and calls a function with the value, which may
    /// write over it.
    fn give_away(&mut self, depth: u32) {
        let Some(at) = self.pick(self.helpers.len(), |maker, at| maker.helpers[at].params.contains(&(Type::Token, Pass::Value)) && maker.helpers[at].params[0].1 != Pass::Change) else { return };
        let open_blocks: u32 = self.open_blocks;
        let is_here = |maker: &Maker, at: usize| {
            let local: &Local = &maker.locals[at];
            local.ty == Type::Token && !local.is_gone && local.open_blocks == Some(open_blocks)
        };
        let (number, pair, new): (String, String, String) = (self.new_name(), self.new_name(), self.new_name());
        let token: String = match self.pick(self.locals.len(), is_here) {
            Some(at) => {
                self.locals[at].is_gone = true;
                self.locals[at].name.clone()
            }
            None => {
                let (name, value): (String, String) = (self.new_name(), self.value(Type::Token, 1));
                self.line(depth, &format!("let {name}: Token = {value};"));
                name
            }
        };
        let part: String = match self.below(3) {
            0 => format!("{token}.number"),
            1 => format!("{token}.number.wrapping_add({})", self.below(9)),
            _ => format!("{token}.more[{}]", self.below(3)),
        };
        self.line(depth, &format!("let {number}: u32 = {part}; let mut {pair}: Pair = {token}.pair;"));
        let mut args: Vec<String> = Vec::new();
        let mut is_given: bool = false;
        for (ty, pass) in self.helpers[at].params.clone() {
            args.push(match (ty, pass) {
                (Type::Token, Pass::Value) if !std::mem::replace(&mut is_given, true) => token.clone(),
                (_, Pass::Reference) => format!("&({})", self.simple(ty)),
                _ => self.simple(ty),
            });
        }
        self.line(depth, &format!("let mut {new} = {}({});", self.helpers[at].name, args.join(", ")));
        self.add_turn(&number);
        self.add_local(Type::Pair, &pair);
        self.add_local(self.helpers[at].returns, &new);
    }

    /// The number of a function that gives back a value of this type.
    fn helper_for(&mut self, ty: Type, changes: bool) -> Option<usize> {
        self.pick(self.helpers.len(), |maker, at| maker.helpers[at].returns == ty && (maker.helpers[at].params[0].1 == Pass::Change) == changes)
    }

    /// A call of one that changes its first argument. `name`: of the local for
    /// what it returns.
    fn change(&mut self, ty: Type, name: &str) -> Option<String> {
        let at: usize = self.helper_for(ty, true)?;
        let params: Vec<(Type, Pass)> = self.helpers[at].params.clone();
        // They may read what the call changes, so they are worked out before.
        let args: Vec<String> = params[1..].iter().map(|(ty, _)| self.whole(*ty)).collect();
        let first: String = self.target(params[0].0)?;
        let before: String = if args.is_empty() { String::new() } else { format!("let args = ({},); ", args.join(", ")) };
        let rest: String = (0..args.len()).map(|at| format!(", args.{at}")).collect();
        Some(format!("{before}let mut {name} = {}(&mut {first}{rest});", self.helpers[at].name))
    }
}
