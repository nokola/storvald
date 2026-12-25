//! Puts the lines of a panic where they are in the source now.
//!
//! Needed because an edit makes only those functions again that it changes, and
//! gives the players only those with other code. One below a new line goes on
//! with the lines it had, and a person opens the file at the line that a panic
//! names.

use hir_ty::db::HirDatabase;
use rinko_player::message::{Copied, LineAt, Within};
use rinko_talk::{Call, Panic};
use rustc_hash::FxHashMap;

use super::made::{Made, Piece};
use crate::refusal::caught;
use crate::world::StartLine;

/// Where a call of a trace is in the source.
#[derive(Clone, Copy)]
struct Place {
    /// When the function was last made.
    line: u32,
    /// The line on which the function started then.
    from: u32,
    /// The line on which it starts now.
    to: u32,
}

impl Place {
    /// Of another line of the same function, too.
    fn now(self, line: u32) -> u32 {
        (line + self.to).saturating_sub(self.from)
    }
}

impl Made {
    pub fn move_to_lines_now(&self, db: &dyn HirDatabase, panic: &mut Panic) {
        let places: Vec<Option<Place>> = self.places_of(db, &panic.calls);
        let in_file = || panic.calls.iter().zip(&places).filter(|(call, _)| call.file == panic.file).filter_map(|(call, place)| Some((call.line, (*place)?)));
        let of_call: Option<u32> = in_file().find(|(line, _)| *line == panic.line).map(|(_, place)| place.now(place.line));
        // The place of a panic can be in another line of the function than the
        // call that leads there.
        let around = || in_file().map(|(_, place)| place).filter(|place| place.from <= panic.line).max_by_key(|place| place.from).map(|place| place.now(panic.line));
        panic.line = of_call.or_else(around).unwrap_or(panic.line);
        for (call, place) in panic.calls.iter_mut().zip(places) {
            call.line = place.map_or(call.line, |place| place.now(place.line));
        }
    }

    /// Beside `calls`. `None`: the source does not have the function.
    fn places_of(&self, db: &dyn HirDatabase, calls: &[Call]) -> Vec<Option<Place>> {
        let mut by_name: FxHashMap<&str, Option<&Piece>> = calls.iter().map(|call| (call.name.as_str(), None)).collect();
        // The source has another version of an old one.
        for (_, piece) in self.all().filter(|(_, piece)| !piece.is_old) {
            if let Some(found) = by_name.get_mut(piece.function.name.as_str()) {
                *found = Some(piece);
            }
        }
        let mut places: Vec<Option<Place>> = Vec::with_capacity(calls.len());
        while places.len() < calls.len() {
            let left: &[Call] = &calls[places.len()..];
            // Those of one function come together: it is the last of them, after
            // those that were copied into it.
            let together = (1..=left.len()).rev().find_map(|count| {
                let piece: &Piece = by_name[left[count - 1].name.as_str()]?;
                Some((piece, way_out(&piece.function.name, &piece.function.copied, &left[..count])?))
            });
            match together {
                Some((piece, way)) => places.extend(lines_on_way(piece, &way, left[0].line).into_iter().zip(way).map(|(line, within)| place(db, line, piece.starts.get(within as usize).copied()??))),
                None => places.push(None),
            }
        }
        places
    }
}

/// `None`: the source has the function no more.
fn place(db: &dyn HirDatabase, line: u32, start: StartLine) -> Option<Place> {
    Some(Place { line, from: start.line, to: caught(|| Ok(start.now(db))).ok()? })
}

/// Of each call on a way out of `piece`, the line when it was last made. In
/// what the players run, the first call is at `line`.
///
/// Needed because the players keep the code that they have when a comment comes
/// into a function: only its lines are others.
fn lines_on_way(piece: &Piece, way: &[Within], line: u32) -> Vec<u32> {
    let first: u32 = same_place(&piece.function.lines, &piece.newest.lines, way[0], line).unwrap_or(line);
    let outer = way.iter().filter_map(|within| Some(piece.newest.copied.get(within.checked_sub(1)? as usize)?.called_at.0));
    std::iter::once(first).chain(outer).collect()
}

/// The line that `newer` has for the code that has this one in `older`.
fn same_place(older: &[LineAt], newer: &[LineAt], within: Within, line: u32) -> Option<u32> {
    let from: u32 = older.iter().find(|part| (part.within, part.line) == (within, line))?.from;
    let count: usize = newer.partition_point(|part| part.from <= from);
    newer[..count].last().filter(|part| part.within == within).map(|part| part.line)
}

/// Which parts of a function `calls` are, from one that was copied into it out
/// to the function itself. `None`: they are something else.
fn way_out(function: &str, copied: &[Copied], calls: &[Call]) -> Option<Vec<Within>> {
    let is_named = |within: Within, name: &str| within.checked_sub(1).map_or(function, |index| copied[index as usize].name.as_str()) == name;
    let way_from = |innermost: Within| {
        let mut way: Vec<Within> = vec![innermost];
        for call in &calls[1..] {
            let (called_at, outer) = copied[way.last()?.checked_sub(1)? as usize].called_at;
            if called_at != call.line {
                return None;
            }
            way.push(outer);
        }
        let is_it: bool = way.last() == Some(&0) && way.iter().zip(calls).all(|(within, call)| is_named(*within, &call.name));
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
        let calls = |of: &[(&str, u32)]| -> Vec<Call> { of.iter().map(|(name, line)| Call { name: name.to_string(), file: "a.rs".into(), line: *line }).collect() };
        assert_eq!(way_out("f", &copied, &calls(&[("b", 5), ("a", 21), ("f", 10)])), Some(vec![3, 1, 0]));
        assert_eq!(way_out("f", &copied, &calls(&[("f", 7)])), Some(vec![0]));
        assert_eq!(way_out("f", &copied, &calls(&[("b", 5), ("a", 22), ("f", 10)])), None);
        assert_eq!(way_out("f", &copied, &calls(&[("b", 5), ("a", 20)])), None);
    }

    #[test]
    fn a_line_moves_with_its_function() {
        assert_eq!(Place { line: 12, from: 10, to: 13 }.now(12), 15);
        assert_eq!(Place { line: 12, from: 10, to: 1 }.now(12), 3);
    }

    #[test]
    fn the_same_code_has_another_line_after_a_comment() {
        let of = |parts: &[(u32, Within, u32)]| -> Vec<LineAt> { parts.iter().map(|&(from, within, line)| LineAt { from, within, line }).collect() };
        let older: Vec<LineAt> = of(&[(0, 0, 5), (8, 1, 20), (16, 0, 6)]);
        // What was on one line is on two.
        let newer: Vec<LineAt> = of(&[(0, 0, 7), (4, 0, 8), (8, 1, 20), (16, 0, 9)]);
        assert_eq!(same_place(&older, &newer, 0, 6), Some(9));
        assert_eq!(same_place(&older, &newer, 0, 5), Some(7));
        assert_eq!(same_place(&older, &newer, 1, 20), Some(20));
        assert_eq!(same_place(&older, &newer, 1, 6), None);
    }
}
