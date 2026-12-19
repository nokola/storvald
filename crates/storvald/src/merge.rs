//! Brings what another program wrote into a file together with what was
//! typed in it since: both start from the text the file held before. Lines
//! that only one of the two changed are that one's; lines that both did, in
//! other words, are for the person to decide.

use std::ops::Range;
use std::time::{Duration, Instant};

use similar::{Algorithm, DiffOp, capture_diff_slices_deadline};

/// How long one text may be compared with another: past it, what is left
/// counts as one change. Two texts of megabytes with nothing in common would
/// hold the window for seconds.
const COMPARE_FOR: Duration = Duration::from_millis(200);

/// Whose lines stand where both changed the same ones.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Keep {
    /// What was typed stays.
    Mine,
    /// What the other program wrote comes.
    Theirs,
}

/// Lines that both changed, each in other words.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Clash {
    /// The first of them in the text typed in, from 1.
    pub line: usize,
    pub mine: String,
    pub theirs: String,
}

/// What `merge` found.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Merged {
    /// What changes in the text typed in: the bytes that go and the text that
    /// comes, in order, none over another.
    pub edits: Vec<(Range<usize>, String)>,
    pub clashes: Vec<Clash>,
}

/// Lines of one text that are others in another.
struct Hunk {
    before: Range<usize>,
    after: Range<usize>,
}

/// What differs between the lines `before` and `after`, in order.
fn hunks(before: &[&str], after: &[&str]) -> Vec<Hunk> {
    capture_diff_slices_deadline(Algorithm::Myers, before, after, Some(Instant::now() + COMPARE_FOR))
        .into_iter()
        .filter(|op| !matches!(op, DiffOp::Equal { .. }))
        .map(|op| Hunk { before: op.old_range(), after: op.new_range() })
        .collect()
}

fn lines_of(text: &str) -> Vec<&str> {
    text.split_inclusive('\n').collect()
}

/// The lines of one side that stand for the lines `region` of the text
/// before, whose changes there are `hunks` (one at least).
fn side_of(hunks: &[Hunk], region: &Range<usize>) -> Range<usize> {
    let (first, last): (&Hunk, &Hunk) = (&hunks[0], &hunks[hunks.len() - 1]);
    first.after.start - (first.before.start - region.start)..last.after.end + (region.end - last.before.end)
}

/// What to change in `mine`, the text typed in, so it has what another
/// program wrote too: `theirs`. `base`: the text both started from. With
/// nothing typed, `mine` is `base`.
///
/// `keep`: whose lines stand where both changed the same ones, or lines
/// right beside each other, as git has it. `None`: those stay as typed, and
/// are named in `Merged::clashes`.
pub fn merge(base: &str, mine: &str, theirs: &str, keep: Option<Keep>) -> Merged {
    let mut merged: Merged = Merged::default();
    let (base_lines, my_lines, their_lines): (Vec<&str>, Vec<&str>, Vec<&str>) = (lines_of(base), lines_of(mine), lines_of(theirs));
    let my_hunks: Vec<Hunk> = if mine == base { Vec::new() } else { hunks(&base_lines, &my_lines) };
    let their_hunks: Vec<Hunk> = hunks(&base_lines, &their_lines);
    // Where each line of `mine` starts, and its end.
    let mut starts: Vec<usize> = Vec::with_capacity(my_lines.len() + 1);
    starts.push(0);
    starts.extend(my_lines.iter().scan(0, |at, line| {
        *at += line.len();
        Some(*at)
    }));
    let (mut my_next, mut their_next): (usize, usize) = (0, 0);
    // How many lines further the next lines are in `mine` than in `base`.
    let mut moved: isize = 0;
    while their_next < their_hunks.len() {
        // A region: changes of either side that lie over or beside each other.
        let (my_first, their_first): (usize, usize) = (my_next, their_next);
        let start: usize = my_hunks.get(my_next).map_or(usize::MAX, |hunk| hunk.before.start).min(their_hunks[their_next].before.start);
        let mut region: Range<usize> = start..start;
        loop {
            if let Some(hunk) = my_hunks.get(my_next).filter(|hunk| hunk.before.start <= region.end) {
                region.end = region.end.max(hunk.before.end);
                my_next += 1;
            } else if let Some(hunk) = their_hunks.get(their_next).filter(|hunk| hunk.before.start <= region.end) {
                region.end = region.end.max(hunk.before.end);
                their_next += 1;
            } else {
                break;
            }
        }
        let (my_here, their_here): (&[Hunk], &[Hunk]) = (&my_hunks[my_first..my_next], &their_hunks[their_first..their_next]);
        let in_mine: Range<usize> = if my_here.is_empty() { region.start.strict_add_signed(moved)..region.end.strict_add_signed(moved) } else { side_of(my_here, &region) };
        moved = in_mine.end as isize - region.end as isize;
        if their_here.is_empty() {
            continue;
        }
        let bytes: Range<usize> = starts[in_mine.start]..starts[in_mine.end];
        let their_text: String = their_lines[side_of(their_here, &region)].concat();
        if mine[bytes.clone()] == their_text {
            continue;
        }
        if !my_here.is_empty() && keep != Some(Keep::Theirs) {
            if keep.is_none() {
                merged.clashes.push(Clash { line: in_mine.start + 1, mine: mine[bytes].to_string(), theirs: their_text });
            }
            continue;
        }
        merged.edits.push((bytes, their_text));
    }
    merged
}

#[cfg(test)]
mod tests {
    use super::*;

    /// `mine` with what `merged` changes.
    fn with_edits(mine: &str, merged: &Merged) -> String {
        let mut text: String = mine.to_string();
        for (range, new) in merged.edits.iter().rev() {
            text.replace_range(range.clone(), new);
        }
        text
    }

    /// What both give together, and how many places clash.
    fn both(base: &str, mine: &str, theirs: &str) -> (String, usize) {
        let merged: Merged = merge(base, mine, theirs, None);
        (with_edits(mine, &merged), merged.clashes.len())
    }

    const BASE: &str = "a\nb\nc\nd\ne\n";

    /// Red when what Claude wrote is lost, or takes what was typed away.
    #[test]
    fn lines_that_one_changed_are_that_ones() {
        assert_eq!(both(BASE, BASE, "a\nB\nc\nd\ne\nf\n"), ("a\nB\nc\nd\ne\nf\n".to_string(), 0), "nothing was typed");
        assert_eq!(both(BASE, "a\nb\nc\nd\nE\n", "A\nb\nc\nd\ne\n"), ("A\nb\nc\nd\nE\n".to_string(), 0));
        assert_eq!(both(BASE, "new\na\nb\nc\nd\ne\n", "a\nb\nc\ne\n"), ("new\na\nb\nc\ne\n".to_string(), 0), "lines further down than they were");
        assert_eq!(both(BASE, "c\nd\ne\n", "a\nb\nc\nd\ne\nlast"), ("c\nd\ne\nlast".to_string(), 0));
        assert_eq!(both("", "", "a\n"), ("a\n".to_string(), 0));
        assert_eq!(both(BASE, BASE, ""), (String::new(), 0));
        assert_eq!(both(BASE, "a\nx\nc\nd\ne\n", BASE), ("a\nx\nc\nd\ne\n".to_string(), 0), "nothing was written");
    }

    /// Red when the same change of both asks the person, or comes twice.
    #[test]
    fn the_same_change_of_both_comes_once() {
        assert_eq!(both(BASE, "a\nx\nc\nd\ne\n", "a\nx\nc\nd\nE\n"), ("a\nx\nc\nd\nE\n".to_string(), 0));
        assert_eq!(both(BASE, "a\nc\nd\ne\n", "a\nc\nd\ne\n"), ("a\nc\nd\ne\n".to_string(), 0));
    }

    /// Red when lines that both changed are taken from one of them with no
    /// word, or the person's answer is not what comes.
    #[test]
    fn lines_that_both_changed_wait_for_an_answer() {
        let (mine, theirs): (&str, &str) = ("a\nmine\nc\nd\ne\n", "a\ntheirs\nc\nd\nE\n");
        let merged: Merged = merge(BASE, mine, theirs, None);
        assert_eq!(merged.clashes, [Clash { line: 2, mine: "mine\n".to_string(), theirs: "theirs\n".to_string() }]);
        assert_eq!(with_edits(mine, &merged), "a\nmine\nc\nd\nE\n", "the other change comes at once");
        assert_eq!(with_edits(mine, &merge(BASE, mine, theirs, Some(Keep::Mine))), "a\nmine\nc\nd\nE\n");
        assert_eq!(with_edits(mine, &merge(BASE, mine, theirs, Some(Keep::Theirs))), theirs);
        // Two lines put at the same place, and lines right beside each other.
        assert_eq!(both(BASE, "a\n1\nb\nc\nd\ne\n", "a\n2\nb\nc\nd\ne\n").1, 1);
        assert_eq!(both(BASE, "a\nB\nc\nd\ne\n", "a\nb\nC\nd\ne\n").1, 1);
        // Deleted by one, changed by the other.
        assert_eq!(both(BASE, "a\ne\n", "a\nb\nC\nd\ne\n").1, 1);
    }

    /// Texts of chance: with one side unchanged the other comes whole, the
    /// answer "theirs" to every clash where nothing else was typed gives
    /// their text, and both sides' lines that never clash are all there.
    ///
    /// Red when a place is counted from the wrong text.
    #[test]
    fn texts_of_chance_come_together() {
        let mut seed: u64 = 7;
        let mut next = |below: usize| {
            seed = seed.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
            (seed >> 33) as usize % below
        };
        for round in 0..3000 {
            let base: Vec<String> = (0..next(12)).map(|_| format!("{}\n", next(5))).collect();
            let mut change = |who: &str| -> String {
                let mut lines: Vec<String> = base.clone();
                for index in 0..next(4) {
                    let at: usize = next(lines.len() + 1);
                    let end: usize = (at + next(3)).min(lines.len());
                    lines.splice(at..end, (0..next(3)).map(|line| format!("{who} {index} {line}\n")));
                }
                lines.concat()
            };
            let (mine, theirs): (String, String) = (change("mine"), change("theirs"));
            let base: String = base.concat();
            assert_eq!(both(&base, &base, &theirs), (theirs.clone(), 0), "round {round}");
            assert_eq!(both(&base, &mine, &base), (mine.clone(), 0), "round {round}");
            assert_eq!(both(&base, &mine, &mine), (mine.clone(), 0), "round {round}");
            let merged: Merged = merge(&base, &mine, &theirs, None);
            let (text, clashes): (String, usize) = both(&base, &mine, &theirs);
            let (other_way, other_clashes): (String, usize) = both(&base, &theirs, &mine);
            assert_eq!(clashes, other_clashes, "round {round}: {base:?} {mine:?} {theirs:?}");
            for line in mine.lines().filter(|line| line.starts_with("mine")) {
                assert!(text.contains(line), "round {round}: {line:?} is gone from {text:?}");
            }
            for line in theirs.lines().filter(|line| line.starts_with("theirs")) {
                assert!(text.contains(line) || merged.clashes.iter().any(|clash| clash.theirs.contains(line)), "round {round}: {line:?} never came: {text:?}");
            }
            if clashes == 0 {
                assert_eq!(text, other_way, "round {round}: the same from both sides");
            }
        }
    }
}
