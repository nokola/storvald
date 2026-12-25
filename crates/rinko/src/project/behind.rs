//! A program from last time, behind the source: what it takes in of the code that
//! the source makes now.
//!
//! The project is read as it was when that program was made (`last`), but for
//! what no text of it says: the files that code takes in with `include_bytes!`,
//! and the crates. One of those can be another now, or gone, and then the old
//! source makes other code than the program has, or none.
//!
//! So nothing goes in for the old source alone, which was not written for the new
//! files. It comes with the first change, and where some code can't be made, the
//! program keeps what it has.

use rinko_player::message::{Change, Data, Function, Target};
use rinko_player::name::{Name, NameMap, NameSet};

use super::made;

/// What such a program has.
pub struct Behind {
    functions: NameMap<Function>,
    data: NameMap<Data>,
}

/// What it can take in.
pub struct Ahead {
    pub functions: Vec<Function>,
    pub data: Vec<Data>,
    /// The program is as the source is then.
    pub is_all: bool,
    /// The program does something else with it. Not when lines alone moved.
    pub does_other: bool,
}

impl Behind {
    /// `code`: what the program started with.
    pub fn of(code: Change) -> Behind {
        Behind { functions: code.functions.into_iter().map(|one| (one.name, one)).collect(), data: code.data.into_iter().map(|one| (one.name, one)).collect() }
    }

    /// Whether the program has all of this code.
    pub fn has(&self, code: &Change) -> bool {
        code.functions.iter().all(|one| self.functions.get(&one.name) == Some(one)) && code.data.iter().all(|one| self.data.get(&one.name) == Some(one))
    }

    /// Whether the program has a version of this function that does something
    /// else, or none.
    fn has_other(&self, now: &Function) -> bool {
        let meaning = |of: &Function| made::digest_of_function(of, &made::hash_without_line);
        self.functions.get(&now.name).is_none_or(|old| meaning(old) != meaning(now))
    }

    /// Takes in what the program can have of `functions` and `data`, which are all
    /// that the source makes. `broken`: functions that only say why they do not
    /// compile.
    ///
    /// Left out is what is broken, and what calls or reads something that is left
    /// out and that the program never had: a small function was copied into the
    /// ones that call it.
    pub fn take_in(&mut self, functions: Vec<Function>, data: Vec<Data>, broken: &NameSet) -> Ahead {
        let mut left_out: LeftOut = LeftOut::default();
        let (all_functions, all_data): (NameSet, NameSet) = (functions.iter().map(|one| one.name).collect(), data.iter().map(|one| one.name).collect());
        left_out.functions.extend(functions.iter().filter(|one| broken.contains(&one.name) && self.functions.get(&one.name) != Some(one)).map(|one| one.name));
        loop {
            let count: usize = left_out.functions.len() + left_out.data.len();
            let has_function = |left_out: &LeftOut, name: &Name| self.functions.contains_key(name) || (all_functions.contains(name) && !left_out.functions.contains(name));
            let has_data = |left_out: &LeftOut, name: &Name| self.data.contains_key(name) || (all_data.contains(name) && !left_out.data.contains(name));
            let has = |left_out: &LeftOut, target: &Target| match target {
                Target::Function(name) => has_function(left_out, name),
                Target::Data(name) => has_data(left_out, name),
                _ => true,
            };
            for one in &functions {
                if !(one.links.iter().all(|link| has(&left_out, &link.to)) && one.at_panic.drops.iter().all(|drop| has_function(&left_out, &drop.function))) {
                    left_out.functions.insert(one.name);
                }
            }
            for one in &data {
                if !(one.links.iter().all(|link| has(&left_out, &link.to)) && one.init.iter().all(|init| has_function(&left_out, init))) {
                    left_out.data.insert(one.name);
                }
            }
            if left_out.functions.len() + left_out.data.len() == count {
                break;
            }
        }
        let is_all: bool = left_out.functions.is_empty() && left_out.data.is_empty();
        let functions: Vec<Function> = functions.into_iter().filter(|one| !left_out.functions.contains(&one.name) && self.functions.get(&one.name) != Some(one)).collect();
        let data: Vec<Data> = data.into_iter().filter(|one| !left_out.data.contains(&one.name) && self.data.get(&one.name) != Some(one)).collect();
        let does_other: bool = functions.iter().any(|one| self.has_other(one)) || data.iter().any(|one| self.data.contains_key(&one.name));
        self.functions.extend(functions.iter().map(|one| (one.name, one.clone())));
        self.data.extend(data.iter().map(|one| (one.name, one.clone())));
        Ahead { functions, data, is_all, does_other }
    }
}

#[derive(Default)]
struct LeftOut {
    functions: NameSet,
    data: NameSet,
}

#[cfg(test)]
mod tests {
    use rinko_player::message::{AtPanic, DataKind, Link, LinkKind, Unwind};

    use super::*;

    /// `calls`: names of functions, and of data with `#` before.
    fn function(name: &str, code: u8, calls: &[&str]) -> Function {
        let to = |name: &&str| name.strip_prefix('#').map_or_else(|| Target::Function((*name).into()), |name| Target::Data(name.into()));
        let links = calls.iter().map(|name| Link { at: 0, kind: LinkKind::Relative32, to: to(name), add: 0 }).collect();
        Function { name: name.into(), code: vec![code].into(), links, libraries: Vec::new(), unwind: Unwind::None, at_panic: AtPanic::default(), file: "".into(), lines: Vec::new(), copied: Vec::new() }
    }

    fn data(name: &str, byte: u8, init: Option<&str>) -> Data {
        Data { name: name.into(), kind: DataKind::Constant, bytes: vec![byte].into(), align: 1, links: Vec::new(), init: init.map(Name::from) }
    }

    fn names(ahead: &Ahead) -> (Vec<&str>, Vec<&str>, bool) {
        (ahead.functions.iter().map(|one| one.name.as_str()).collect(), ahead.data.iter().map(|one| one.name.as_str()).collect(), ahead.is_all)
    }

    fn broken(names: &[&str]) -> NameSet {
        names.iter().map(|name| Name::from(*name)).collect()
    }

    /// `icon` was copied into `say`, and its file is gone: the new `say` would call
    /// it. `TONE` has no function that fills it.
    #[test]
    fn what_builds_on_something_broken_stays_as_it_is() {
        let start = Change { functions: vec![function("main", 1, &["say"]), function("say", 1, &["#TONE"]), function("other", 1, &[])], data: vec![data("TONE", 1, None)], ..Change::default() };
        let mut behind = Behind::of(start.clone());
        assert!(behind.has(&start));
        let main = || function("main", 1, &["say"]);
        let say = || function("say", 2, &["icon", "#TONE"]);
        let ahead: Ahead = behind.take_in(vec![main(), say(), function("icon", 9, &[]), function("other", 2, &[])], vec![data("TONE", 0, Some("TONE"))], &broken(&["icon"]));
        assert_eq!(names(&ahead), (vec!["other"], vec![], false));

        // The file is there again.
        let ahead: Ahead = behind.take_in(vec![main(), say(), function("icon", 3, &[]), function("other", 2, &[])], vec![data("TONE", 2, None)], &broken(&[]));
        assert_eq!(names(&ahead), (vec!["say", "icon"], vec!["TONE"], true));
    }

    /// The program has one that says the same, or an old one of its own.
    #[test]
    fn what_the_program_has_can_be_called() {
        let mut behind = Behind::of(Change { functions: vec![function("a", 1, &["b"]), function("b", 1, &[])], ..Change::default() });
        let now = vec![function("a", 2, &["b"]), function("b", 9, &[])];
        assert_eq!(names(&behind.take_in(now.clone(), Vec::new(), &broken(&["b"]))), (vec!["a"], vec![], false));
        let mut behind = Behind::of(Change { functions: now.clone(), ..Change::default() });
        assert_eq!(names(&behind.take_in(now.clone(), Vec::new(), &broken(&["b"]))), (vec![], vec![], true));
        let moved: Vec<Function> = now.into_iter().map(|one| Function { file: "elsewhere.rs".into(), ..one }).collect();
        let ahead: Ahead = behind.take_in(moved, Vec::new(), &broken(&[]));
        assert_eq!((ahead.functions.len(), ahead.does_other), (2, false));
    }
}
