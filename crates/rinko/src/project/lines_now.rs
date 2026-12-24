//! Puts the lines of a panic where they are in the source now.
//!
//! Needed because an edit makes only those functions again that it changes. One
//! below a new line goes on with the lines it had, and a person opens the file at
//! the line that a panic names.

use hir_ty::db::HirDatabase;
use rinko_player::message::{Copied, Panic, Within};
use rustc_hash::FxHashMap;

use super::made::{Made, Piece};
use crate::refusal::caught;
use crate::world::StartLine;

type Call = (String, String, u32);

/// How far a function is from where it was.
#[derive(Clone, Copy)]
struct Moved {
    /// The line on which it started.
    from: u32,
    to: u32,
}

impl Moved {
    fn line(self, line: u32) -> u32 {
        (line + self.to).saturating_sub(self.from)
    }
}

impl Made {
    pub fn move_to_lines_now(&self, db: &dyn HirDatabase, panic: &mut Panic) {
        let moved: Vec<Option<Moved>> = self.starts_of(&panic.calls).into_iter().map(|start| moved(db, start?)).collect();
        let in_file = || panic.calls.iter().zip(&moved).filter(|((_, file, _), _)| *file == panic.file).filter_map(|((.., line), moved)| Some((*line, (*moved)?)));
        // The place of a panic can be in another line of the function than the
        // call that leads there.
        let same_line: Option<Moved> = in_file().find(|(line, _)| *line == panic.line).map(|(_, moved)| moved);
        let around: Option<Moved> = same_line.or_else(|| in_file().map(|(_, moved)| moved).filter(|moved| moved.from <= panic.line).max_by_key(|moved| moved.from));
        if let Some(moved) = around {
            panic.line = moved.line(panic.line);
        }
        for ((.., line), moved) in panic.calls.iter_mut().zip(moved) {
            *line = moved.map_or(*line, |moved| moved.line(*line));
        }
    }

    /// Beside `calls`: where the source of each started.
    fn starts_of(&self, calls: &[Call]) -> Vec<Option<StartLine>> {
        let mut by_name: FxHashMap<&str, Option<&Piece>> = calls.iter().map(|(name, ..)| (name.as_str(), None)).collect();
        // The source has another version of an old one.
        for (_, piece) in self.all().filter(|(_, piece)| !piece.is_old) {
            if let Some(found) = by_name.get_mut(piece.function.name.as_str()) {
                *found = Some(piece);
            }
        }
        let mut starts: Vec<Option<StartLine>> = Vec::with_capacity(calls.len());
        while starts.len() < calls.len() {
            let left: &[Call] = &calls[starts.len()..];
            // Those of one function come together: it is the last of them, after
            // those that were copied into it.
            let together = (1..=left.len()).rev().find_map(|count| {
                let piece: &Piece = by_name[left[count - 1].0.as_str()]?;
                Some((piece, way_out(&piece.function.name, &piece.function.copied, &left[..count])?))
            });
            match together {
                Some((piece, way)) => starts.extend(way.into_iter().map(|within| piece.starts.get(within as usize).copied().flatten())),
                None => starts.push(None),
            }
        }
        starts
    }
}

/// `None`: the source has it no more.
fn moved(db: &dyn HirDatabase, start: StartLine) -> Option<Moved> {
    Some(Moved { from: start.line, to: caught(|| Ok(start.now(db))).ok()? })
}

/// Which parts of a function `calls` are, from one that was copied into it out
/// to the function itself. `None`: they are something else.
fn way_out(function: &str, copied: &[Copied], calls: &[Call]) -> Option<Vec<Within>> {
    let is_named = |within: Within, name: &str| within.checked_sub(1).map_or(function, |index| copied[index as usize].name.as_str()) == name;
    let way_from = |innermost: Within| {
        let mut way: Vec<Within> = vec![innermost];
        for (.., line) in &calls[1..] {
            let (called_at, outer) = copied[way.last()?.checked_sub(1)? as usize].called_at;
            if called_at != *line {
                return None;
            }
            way.push(outer);
        }
        let is_it: bool = way.last() == Some(&0) && way.iter().zip(calls).all(|(within, (name, ..))| is_named(*within, name));
        is_it.then_some(way)
    };
    (0..=copied.len() as Within).find_map(way_from)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn copied_functions_are_found_by_the_lines_of_their_calls() {
        let one = |name: &str, called_at: (u32, Within)| Copied { name: name.into(), file: "a.rs".into(), called_at };
        let copied: [Copied; 3] = [one("a", (10, 0)), one("b", (20, 1)), one("b", (21, 1))];
        let calls = |of: &[(&str, u32)]| -> Vec<Call> { of.iter().map(|(name, line)| (name.to_string(), "a.rs".to_string(), *line)).collect() };
        assert_eq!(way_out("f", &copied, &calls(&[("b", 5), ("a", 21), ("f", 10)])), Some(vec![3, 1, 0]));
        assert_eq!(way_out("f", &copied, &calls(&[("f", 7)])), Some(vec![0]));
        assert_eq!(way_out("f", &copied, &calls(&[("b", 5), ("a", 22), ("f", 10)])), None);
        assert_eq!(way_out("f", &copied, &calls(&[("b", 5), ("a", 20)])), None);
    }

    #[test]
    fn a_line_moves_with_its_function() {
        assert_eq!(Moved { from: 10, to: 13 }.line(12), 15);
        assert_eq!(Moved { from: 10, to: 1 }.line(12), 3);
    }
}
