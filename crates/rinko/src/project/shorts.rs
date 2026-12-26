//! In which order the threads of a round make short steps, before the pieces
//! that need them.
//!
//! Needed because `main` needs those of nearly the whole program: one thread
//! made them all, and the others had nothing to do until then.
//!
//! No thread waits for another one here. A function is read as soon as somebody
//! needs it, which says what it calls. It is finished once all of those are:
//! each one that is done counts down for those that call it. Functions that call
//! each other in a circle never get there. So they are looked for when all is
//! read, and finished together.

use std::hash::Hash;
use std::mem;

use rustc_hash::FxHashMap;

use crate::shorten::circles;

/// What a thread can do next. The numbers are for `OpenShorts` alone.
pub enum Job<F, S> {
    Read(usize, F),
    /// The steps of a function, or of a circle of them. All that they call is
    /// done.
    Finish(usize, Vec<S>),
}

/// The short steps that are not there yet. `F`: a function. `S`: its steps when
/// they are read. `P`: a piece.
pub struct OpenShorts<F, S, P> {
    functions: Vec<Function<F, S, P>>,
    numbers: FxHashMap<F, usize>,
    to_read: Vec<usize>,
    /// The first of each circle.
    to_finish: Vec<usize>,
    /// How many are being read right now.
    reading: usize,
    /// How many of `functions` were looked at for circles.
    looked_at: usize,
}

/// One of them, or a whole circle in the place of its first.
struct Function<F, S, P> {
    function: F,
    /// Between `Job::Read` and `Job::Finish`. Boxed: most have none, and that
    /// would be a hundred MB of nothing.
    steps: Option<Box<S>>,
    /// Those that it calls and that were not done when it was read. Of no use
    /// once circles were looked for.
    uses: Vec<usize>,
    /// Those that have it in `uses`.
    users: Vec<usize>,
    /// How many of `uses` are not done. For the first of a circle: how many of
    /// all of them, without the circle itself.
    missing: usize,
    /// The first of its circle.
    first: usize,
    /// All of the circle, for its first.
    circle: Vec<usize>,
    /// Its machine code, which waits for it.
    piece: Option<P>,
    is_done: bool,
}

impl<F, S, P> Default for OpenShorts<F, S, P> {
    fn default() -> OpenShorts<F, S, P> {
        OpenShorts { functions: Vec::new(), numbers: FxHashMap::default(), to_read: Vec::new(), to_finish: Vec::new(), reading: 0, looked_at: 0 }
    }
}

impl<F: Copy + Eq + Hash, S, P> OpenShorts<F, S, P> {
    /// Has short steps made, unless that was asked for before. Returns the
    /// function's number.
    pub fn want(&mut self, function: F) -> usize {
        let next: usize = self.functions.len();
        let number: usize = *self.numbers.entry(function).or_insert(next);
        if number == next {
            self.functions.push(Function { function, steps: None, uses: Vec::new(), users: Vec::new(), missing: 0, first: number, circle: vec![number], piece: None, is_done: false });
            self.to_read.push(number);
        }
        number
    }

    /// The same for a piece that waits for them: `note_read` or `note_finished`
    /// returns it. `false`: they are there.
    pub fn holds_back(&mut self, piece: P, function: F) -> bool {
        let number: usize = self.want(function);
        let function = &mut self.functions[number];
        if !function.is_done {
            function.piece = Some(piece);
        }
        !function.is_done
    }

    /// How many threads could do something.
    pub fn count(&self) -> usize {
        self.to_read.len() + self.to_finish.len()
    }

    pub fn next(&mut self) -> Option<Job<F, S>> {
        // What is read takes more memory than what is finished.
        if let Some(first) = self.to_finish.pop() {
            let circle: Vec<usize> = self.functions[first].circle.clone();
            return Some(Job::Finish(first, circle.into_iter().filter_map(|one| self.functions[one].steps.take()).map(|steps| *steps).collect()));
        }
        let number: usize = self.to_read.pop()?;
        self.reading += 1;
        Some(Job::Read(number, self.functions[number].function))
    }

    /// After `Job::Read`. Returns the piece that waited for the function, if that
    /// is done.
    ///
    /// `read`: its steps, and what it calls, each with whether that has short steps
    /// from before. `None`: it has its own already, or will never have any.
    pub fn note_read(&mut self, number: usize, read: Option<(S, Vec<(F, bool)>)>) -> Vec<P> {
        self.reading -= 1;
        let mut ready: Vec<P> = Vec::new();
        match read {
            Some((steps, uses)) => {
                // One from before is made again all the same if its circle is.
                let number_of = |(used, is_known): (F, bool)| if is_known { self.numbers.get(&used).copied() } else { Some(self.want(used)) };
                let mut uses: Vec<usize> = uses.into_iter().filter_map(number_of).collect();
                uses.retain(|used| *used != number && !self.functions[*used].is_done);
                uses.sort_unstable();
                uses.dedup();
                uses.iter().for_each(|used| self.functions[*used].users.push(number));
                if uses.is_empty() {
                    self.to_finish.push(number);
                }
                let function = &mut self.functions[number];
                (function.steps, function.missing, function.uses) = (Some(Box::new(steps)), uses.len(), uses);
            }
            None => ready = self.note_finished(number),
        }
        if self.to_read.is_empty() && self.reading == 0 {
            self.find_circles();
        }
        ready
    }

    /// After `Job::Finish`: the function is done, or all of its circle. Returns
    /// the pieces that waited for them.
    pub fn note_finished(&mut self, first: usize) -> Vec<P> {
        let mut ready: Vec<P> = Vec::new();
        for one in mem::take(&mut self.functions[first].circle) {
            let function = &mut self.functions[one];
            function.is_done = true;
            ready.extend(function.piece.take());
            for user in mem::take(&mut function.users) {
                let waits: usize = self.functions[user].first;
                self.functions[waits].missing -= 1;
                if self.functions[waits].missing == 0 {
                    self.to_finish.push(waits);
                }
            }
        }
        ready
    }

    /// Puts those that wait for each other together. All are read now: so no way
    /// leads from those that were looked at before to one that was not.
    fn find_circles(&mut self) {
        let from: usize = mem::replace(&mut self.looked_at, self.functions.len());
        let open_uses = |one: usize| {
            let uses: Vec<usize> = mem::take(&mut self.functions[one].uses);
            uses.into_iter().filter(|used| *used >= from && !self.functions[*used].is_done).collect()
        };
        for circle in circles((from..self.looked_at).collect(), open_uses).into_iter().filter(|circle| circle.len() > 1) {
            let first: usize = circle[0];
            circle.iter().for_each(|one| self.functions[*one].first = first);
            let mut missing: usize = circle.iter().map(|one| self.functions[*one].missing).sum();
            for one in &circle {
                let users: Vec<usize> = mem::take(&mut self.functions[*one].users);
                let (within, others): (Vec<usize>, Vec<usize>) = users.into_iter().partition(|user| self.functions[*user].first == first);
                missing -= within.len();
                self.functions[*one].users = others;
            }
            if missing == 0 {
                self.to_finish.push(first);
            }
            (self.functions[first].missing, self.functions[first].circle) = (missing, circle);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    type Shorts = OpenShorts<usize, usize, usize>;

    /// Has them made for all of `pieces`, with up to `threads` at a time. `calls`:
    /// what each function calls. `choose`: which thread is done next, of so many.
    ///
    /// Returns what was finished together, in that order, and the pieces as they
    /// were let go.
    fn make(calls: &[Vec<usize>], known: &[usize], pieces: &[usize], threads: usize, mut choose: impl FnMut(usize) -> usize) -> (Vec<Vec<usize>>, Vec<usize>) {
        let mut shorts = Shorts::default();
        let mut let_go: Vec<usize> = pieces.iter().copied().filter(|piece| !shorts.holds_back(*piece, *piece)).collect();
        let (mut at_work, mut finished): (Vec<Job<usize, usize>>, Vec<Vec<usize>>) = Default::default();
        loop {
            while at_work.len() < threads && let Some(job) = shorts.next() {
                at_work.push(job);
            }
            if at_work.is_empty() {
                assert!(shorts.count() == 0 && shorts.functions.iter().all(|function| function.is_done));
                return (finished, let_go);
            }
            let job = at_work.swap_remove(choose(at_work.len()));
            let_go.extend(match job {
                Job::Read(number, function) => shorts.note_read(number, Some((function, calls[function].iter().map(|used| (*used, known.contains(used))).collect()))),
                Job::Finish(first, circle) => {
                    let is_there = |used: &usize| known.contains(used) || circle.contains(used) || finished.iter().flatten().any(|done| done == used);
                    assert!(circle.iter().flat_map(|one| &calls[*one]).all(is_there), "{circle:?} came before what it calls");
                    finished.push(circle);
                    shorts.note_finished(first)
                }
            });
        }
    }

    /// Numbers that look as if nobody chose them, the same each time.
    fn numbers(mut seed: u64) -> impl FnMut(usize) -> usize {
        move |below| {
            seed = seed.wrapping_mul(6_364_136_223_846_793_005).wrapping_add(1_442_695_040_888_963_407);
            (seed >> 33) as usize % below
        }
    }

    #[test]
    fn what_a_function_calls_comes_before_it() {
        let calls = [vec![1, 2], vec![3], vec![3], vec![]];
        let (finished, let_go) = make(&calls, &[], &[0], 1, |_| 0);
        assert_eq!((finished.first(), finished.last()), (Some(&vec![3]), Some(&vec![0])));
        assert_eq!(let_go, [0]);
    }

    #[test]
    fn a_circle_is_finished_together() {
        // 1, 2 and 3 call each other, 4 itself.
        let calls = [vec![1], vec![2, 4], vec![3, 1], vec![1, 5], vec![4], vec![]];
        let (finished, let_go) = make(&calls, &[], &[0, 2], 3, |count| count - 1);
        let mut circle = finished[2].clone();
        circle.sort_unstable();
        assert_eq!((finished.len(), circle, let_go), (4, vec![1, 2, 3], vec![2, 0]));
    }

    #[test]
    fn what_is_known_is_made_again_only_if_somebody_wants_it() {
        let calls = [vec![1, 2], vec![0], vec![]];
        assert_eq!(make(&calls, &[1, 2], &[0], 1, |_| 0).0, [[0]]);
        let (finished, _) = make(&calls, &[1, 2], &[0, 1], 1, |_| 0);
        assert_eq!((finished.len(), finished[0].len()), (1, 2));
    }

    #[test]
    fn many_threads_leave_none_out() {
        for seed in 0..400 {
            let mut choose = numbers(seed);
            let count: usize = 2 + choose(40);
            // Few calls make long ways, many make large circles.
            let most_calls: usize = 1 + choose(4);
            let calls: Vec<Vec<usize>> = (0..count).map(|_| (0..choose(most_calls + 1)).map(|_| choose(count)).collect()).collect();
            let pieces: Vec<usize> = (0..count).filter(|_| choose(5) == 0).collect();
            let threads: usize = 1 + choose(8);
            let sorted = |(mut finished, mut let_go): (Vec<Vec<usize>>, Vec<usize>)| {
                finished.iter_mut().for_each(|circle| circle.sort_unstable());
                finished.sort_unstable();
                let_go.sort_unstable();
                (finished, let_go)
            };
            let found = sorted(make(&calls, &[], &pieces, threads, &mut choose));
            // The functions alone say what is a circle.
            assert_eq!(found, sorted(make(&calls, &[], &pieces, 1, |_| 0)), "{seed}");
            assert_eq!(found.1, pieces, "{seed}");
            assert!(found.0.iter().all(|circle| circle.len() == 1 || circle.iter().all(|one| reaches(&calls, *one).contains(one))), "{seed}");
        }
    }

    fn reaches(calls: &[Vec<usize>], from: usize) -> Vec<usize> {
        let mut found: Vec<usize> = calls[from].clone();
        let mut at: usize = 0;
        while let Some(&one) = found.get(at) {
            let new: Vec<usize> = calls[one].iter().copied().filter(|used| !found.contains(used)).collect();
            found.extend(new);
            at += 1;
        }
        found
    }
}
