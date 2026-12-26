//! Functions that a new start makes in another way because of one that they
//! call, though nothing that they are made of was edited.
//!
//! Needed because what is copied into a function depends on those it calls. One
//! that was too long to copy is short now. One may take long now. Or one calls
//! back now, and those of a circle are made together.

use std::hash::Hash;
use std::mem;

use hir_def::AdtId;
use hir_expand::ErasedAstId;
use ide_db::RootDatabase;
use rayon::prelude::*;
use rustc_hash::{FxHashMap, FxHashSet};

use super::bodies::KeptShort;
use super::made::{KeptInstance, Made, in_round};
use super::round::Round;
use crate::refusal::caught;
use crate::world::{Instance, What, source_of};

/// What the rounds of one edit searched for, and found.
///
/// Needed for speed: a search looks at every function, and the second round makes
/// what the first one made again.
#[derive(Default)]
pub struct Searches {
    /// Whose callers, each with whether it may take long now.
    waiting: FxHashSet<(KeptInstance, bool)>,
    /// Which functions can be copied now.
    to_copy: FxHashSet<KeptInstance>,
    found: FxHashSet<KeptInstance>,
}

impl Made {
    /// Those that the round has to make too, and that no search in `done` found. Ask
    /// before `keep`.
    ///
    /// Not those that have to do with a crate of which the round made all.
    pub fn callers_after(&self, round: &Round, done: &mut Searches) -> FxHashSet<KeptInstance> {
        let mut callers: FxHashSet<KeptInstance> = self.callers_of_waiting(round, &mut done.waiting);
        callers.extend(self.callers_that_copy(round, &mut done.to_copy));
        callers.extend(self.in_new_circles(round));
        callers.retain(|caller| !done.found.contains(caller));
        let mut callers: FxHashSet<KeptInstance> = self.with_users(callers);
        callers.retain(|caller| self.shorts.get(caller).is_none_or(|kept| !kept.origin.crates.has_one_of(round.redo.all_of)));
        done.found.extend(&callers);
        callers
    }

    /// The short steps that an edit can change.
    pub(super) fn open_shorts(&self) -> impl Iterator<Item = (&KeptInstance, &KeptShort)> {
        self.shorts.iter().filter(|(_, kept)| !kept.origin.is_settled())
    }

    /// Those of `open_shorts` that `find` returns something for, on all cores: there are
    /// 40,000 in a large project.
    fn find_open<T: Send>(&self, find: impl Fn(&KeptShort) -> Option<T> + Sync) -> Vec<(KeptInstance, T)> {
        self.shorts.par_iter().filter(|(_, kept)| !kept.origin.is_settled()).filter_map(|(of, kept)| Some((*of, find(kept)?))).collect()
    }

    /// Whether a function has this one copied in, and an edit can change it.
    pub fn is_copied(&self, of: &KeptInstance) -> bool {
        self.open_shorts().any(|(_, kept)| kept.links.copied.contains(of))
    }

    /// Those that call a function which a type has by a `#[derive]`, or have its
    /// address. `is_any`: all that have to do with the type.
    ///
    /// Needed because no name in the source says so: `Vec::clone` calls the
    /// `clone` of what is in it, and is a faster one if that is `Copy`.
    pub fn users_of_type(&self, db: &RootDatabase, ty: ErasedAstId, is_any: bool) -> FxHashSet<KeptInstance> {
        let mut known: FxHashMap<AdtId, bool> = FxHashMap::default();
        // rust-analyzer panics about a type that no source has any more.
        let mut is_it = |id: AdtId| *known.entry(id).or_insert_with(|| caught(|| Ok(source_of(db, id) == ty)).unwrap_or(false));
        let mut names_it = |of: &KeptInstance| match in_round(*of) {
            Instance { what: What::Derived { id, .. }, .. } => is_it(id.loc(db).adt),
            of => is_any && of.names_type(&mut is_it),
        };
        let users = hir::attach_db(db, || {
            let mut users: FxHashSet<KeptInstance> = self.open_shorts().filter(|(of, kept)| names_it(of) || kept.links.uses.iter().any(&mut names_it)).map(|(of, _)| *of).collect();
            // An address is only looked up for the code.
            let instances = self.instances.lock().unwrap();
            let open = self.all().filter(|(_, piece)| !piece.origin.is_settled());
            users.extend(open.filter(|(_, piece)| piece.needs.iter().any(|need| names_it(&instances.get(*need)))).map(|(id, _)| instances.get(id)));
            users
        });
        self.with_users(users)
    }

    /// Of functions that may take long now and did not before, or the other way
    /// round.
    fn callers_of_waiting(&self, round: &Round, done: &mut FxHashSet<(KeptInstance, bool)>) -> FxHashSet<KeptInstance> {
        let waits = |of: &KeptInstance| round.shorts[of].as_ref().is_none_or(|new| new.short.waits);
        let mut open: FxHashMap<KeptInstance, bool> = round.shorts.keys().map(|of| (*of, waits(of))).filter(|(of, now)| self.waited(of).is_some_and(|before| before != *now)).filter(|one| done.insert(*one)).collect();
        let mut callers: FxHashSet<KeptInstance> = FxHashSet::default();
        while !open.is_empty() {
            let changed: FxHashMap<KeptInstance, bool> = mem::take(&mut open);
            for (caller, (now, before)) in self.find_open(|kept| Some((*kept.links.uses.iter().find_map(|one| changed.get(one))?, kept.short.waits))) {
                // It may take long because of another call too. Then its callers
                // are made again for nothing.
                if callers.insert(caller) && before != now && done.insert((caller, now)) {
                    open.insert(caller, now);
                }
            }
        }
        callers
    }

    /// Of functions that can be copied now, and that were passed over.
    fn callers_that_copy(&self, round: &Round, done: &mut FxHashSet<KeptInstance>) -> Vec<KeptInstance> {
        let before = |of: &KeptInstance| self.shorts.get(of).map(|kept| &*kept.short);
        let is_new = |(of, new): &(&KeptInstance, &KeptShort)| new.short.is_new_to_copy(before(of));
        let new: FxHashSet<KeptInstance> = round.shorts.iter().filter_map(|(of, new)| Some((of, new.as_ref()?))).filter(is_new).map(|(of, _)| *of).filter(|of| done.insert(*of)).collect();
        if new.is_empty() {
            return Vec::new();
        }
        self.find_open(|kept| kept.links.passed_over.iter().any(|one| new.contains(one)).then_some(())).into_iter().map(|(caller, ())| caller).collect()
    }

    /// Those in a circle with a function that calls one that it did not call
    /// before.
    fn in_new_circles(&self, round: &Round) -> Vec<KeptInstance> {
        let short_of = |of: &KeptInstance| -> Option<&KeptShort> {
            let kept: Option<&KeptShort> = round.shorts.get(of).map_or_else(|| self.shorts.get(of), Option::as_ref);
            kept.filter(|kept| !kept.origin.is_settled())
        };
        let uses = |of: &KeptInstance| -> &[KeptInstance] { short_of(of).map_or(&[], |kept| &kept.links.uses) };
        let is_old = |of: &KeptInstance| !round.shorts.contains_key(of) && short_of(of).is_some();
        let has_new_use = |of: &&KeptInstance| {
            let before: &[KeptInstance] = self.shorts.get(of).map_or(&[], |kept| &kept.links.uses);
            uses(of).iter().any(|one| is_old(one) && !before.contains(one))
        };
        let from: FxHashSet<KeptInstance> = round.shorts.keys().filter(has_new_use).copied().collect();
        let all: Vec<Vec<KeptInstance>> = circles(from.iter().copied().collect(), |of| uses(&of).to_vec());
        // The others were circles before, and stay as they are.
        all.into_iter().filter(|circle| circle.iter().any(|one| from.contains(one))).flatten().filter(is_old).collect()
    }

    /// Those that have one of these copied in too, or are made together with
    /// one.
    fn with_users(&self, of: FxHashSet<KeptInstance>) -> FxHashSet<KeptInstance> {
        let mut found: FxHashSet<KeptInstance> = of.clone();
        let mut open: FxHashSet<KeptInstance> = of;
        while !open.is_empty() {
            let users = self.find_open(|kept| kept.links.copied.iter().any(|one| open.contains(one)).then_some(()));
            let circles = open.iter().filter_map(|one| self.shorts.get(one)).flat_map(|kept| kept.circle.iter().copied());
            open = users.into_iter().map(|(user, ())| user).chain(circles).filter(|one| found.insert(*one)).collect();
        }
        found
    }
}

/// All that lead to each other, among what `from` leads to: each time two or
/// more. Tarjan's way to find them.
fn circles<T: Copy + Eq + Hash>(from: Vec<T>, next: impl Fn(T) -> Vec<T>) -> Vec<Vec<T>> {
    struct Node<T> {
        of: T,
        next: Vec<T>,
        /// The first of the nodes that a way leads to from here.
        first_reached: usize,
    }
    let mut nodes: Vec<Node<T>> = Vec::new();
    // `None`: all that lead to it are found.
    let mut numbers: FxHashMap<T, Option<usize>> = FxHashMap::default();
    let mut path: Vec<usize> = Vec::new();
    let mut found: Vec<Vec<T>> = Vec::new();
    for start in from {
        let mut entered: Option<T> = (!numbers.contains_key(&start)).then_some(start);
        loop {
            if let Some(of) = entered.take() {
                numbers.insert(of, Some(nodes.len()));
                path.push(nodes.len());
                nodes.push(Node { of, next: next(of), first_reached: nodes.len() });
            }
            let Some(&at) = path.last() else { break };
            if let Some(one) = nodes[at].next.pop() {
                match numbers.get(&one) {
                    None => entered = Some(one),
                    Some(Some(number)) => nodes[at].first_reached = nodes[at].first_reached.min(*number),
                    Some(None) => {}
                }
                continue;
            }
            path.pop();
            let first_reached: usize = nodes[at].first_reached;
            if first_reached == at {
                let circle: Vec<T> = nodes.split_off(at).into_iter().map(|node| node.of).collect();
                circle.iter().for_each(|one| _ = numbers.insert(*one, None));
                found.extend((circle.len() > 1).then_some(circle));
            } else if let Some(&before) = path.last() {
                nodes[before].first_reached = nodes[before].first_reached.min(first_reached);
            }
        }
    }
    found
}

#[test]
fn circles_are_found_once_each() {
    let next = |of: u32| match of {
        1 => vec![2, 5],
        2 => vec![3],
        3 => vec![4, 2],
        4 => vec![2, 6],
        6 => vec![7, 6],
        7 => vec![6],
        _ => Vec::new(),
    };
    let mut found: Vec<Vec<u32>> = circles(vec![1, 3, 7], next);
    found.iter_mut().for_each(|circle| circle.sort_unstable());
    found.sort_unstable();
    assert_eq!(found, [vec![2, 3, 4], vec![6, 7]]);
}
