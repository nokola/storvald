//! In which order functions get their short steps: what a function calls comes
//! before it.
//!
//! Functions that call each other in a circle are all read first, and then made
//! together. So the functions alone decide what is copied into what, and not
//! where in the circle a thread came in: the same source gives the same code
//! each time.

use std::sync::Arc;

use rustc_hash::FxHashMap;

use super::waits::{Waits, calls, waits};
use super::{Short, Shortener, calls_to_copy, types, weight};
use crate::steps::*;
use crate::world::{Inlining, Instance, Reads, Resolved, What};

/// A function that is not done yet.
#[derive(Clone, Default)]
pub(super) struct Unfinished<'db> {
    /// Once it is made, while others of its circle are not.
    pub short: Option<Arc<Short<'db>>>,
    /// Whether a call of it may take long. Known when its circle is.
    pub waits: bool,
}

/// The short steps of a function, for the next one that calls it.
pub struct MadeShort<'db> {
    pub of: Instance<'db>,
    /// `None`: it has none.
    pub short: Option<Arc<Short<'db>>>,
    pub reads: Reads,
}

/// A function on its way: its steps are read, and nothing is copied in yet.
struct Node<'db> {
    instance: Instance<'db>,
    /// `None`: it has no steps.
    short: Option<Short<'db>>,
    reads: Reads,
    /// See `Short::passed_over`.
    passed_over: Vec<Instance<'db>>,
    /// What it calls and drops, as far as nobody has looked at that yet.
    uses: Vec<Instance<'db>>,
    /// Those of them that another thread has begun with. Once the rest is done,
    /// they may be there too.
    later: Vec<Instance<'db>>,
    /// The first of the nodes that a way leads to from here.
    first_reached: usize,
}

/// What a function needs, and what those need, down to the ones that call
/// nothing. Tarjan's way to find circles.
#[derive(Default)]
struct Search<'db> {
    /// Each came in after the one that uses it. Those of a circle follow each
    /// other.
    nodes: Vec<Node<'db>>,
    numbers: FxHashMap<Instance<'db>, usize>,
    /// The nodes from the first one to the one that is looked at.
    path: Vec<usize>,
}

impl<'db> Search<'db> {
    /// The next function that this node uses and that is not in `nodes`.
    fn next_use(&mut self, of: usize, mut is_first: impl FnMut(&Instance<'db>) -> bool, is_known: impl Fn(&Instance<'db>) -> bool) -> Option<Instance<'db>> {
        loop {
            let node: &mut Node<'db> = &mut self.nodes[of];
            let (next, is_later): (Instance<'db>, bool) = match node.uses.pop() {
                Some(next) => (next, false),
                None => (node.later.pop()?, true),
            };
            if let Some(number) = self.numbers.get(&next) {
                node.first_reached = node.first_reached.min(*number);
            } else if !is_known(&next) {
                if is_later || is_first(&next) {
                    return Some(next);
                }
                node.later.push(next);
            }
        }
    }
}

impl<'db> Shortener<'_, 'db> {
    /// Makes the function and all that it needs.
    pub(super) fn make_with_all_it_needs(&self, first: Instance<'db>) {
        let mut search = Search::default();
        self.bodies.is_first_at_short(&first);
        self.enter(&mut search, first);
        while let Some(&at) = search.path.last() {
            let is_known = |instance: &Instance<'db>| self.unfinished.borrow().contains_key(instance) || self.bodies.has_short(instance);
            if let Some(next) = search.next_use(at, |instance| self.bodies.is_first_at_short(instance), is_known) {
                self.enter(&mut search, next);
                continue;
            }
            search.path.pop();
            let first_reached: usize = search.nodes[at].first_reached;
            if first_reached == at {
                let circle: Vec<Node<'db>> = search.nodes.split_off(at);
                circle.iter().for_each(|node| _ = search.numbers.remove(&node.instance));
                self.finish(circle);
            } else if let Some(&before) = search.path.last() {
                // A way leads back: it is done with the one that leads to.
                search.nodes[before].first_reached = search.nodes[before].first_reached.min(first_reached);
            }
        }
    }

    fn enter(&self, search: &mut Search<'db>, instance: Instance<'db>) {
        self.unfinished.borrow_mut().insert(instance, Unfinished::default());
        let (mut reads, mut passed_over, mut short): (Reads, Vec<Instance<'db>>, Option<Short<'db>>) = Default::default();
        self.noting(&mut reads, &mut passed_over, &mut || short = self.begin(instance).ok());
        let uses: Vec<Instance<'db>> = short.iter().flat_map(|short| &short.uses).copied().collect();
        let number: usize = search.nodes.len();
        search.numbers.insert(instance, number);
        search.path.push(number);
        search.nodes.push(Node { instance, short, reads, passed_over, uses, later: Vec::new(), first_reached: number });
    }

    /// Runs `work`, and adds what it looked at to `reads` and to `passed_over`.
    fn noting(&self, reads: &mut Reads, passed_over: &mut Vec<Instance<'db>>, work: &mut dyn FnMut()) {
        let of_others: Vec<Instance<'db>> = self.passed_over.take();
        self.bodies.noting(reads, work);
        passed_over.extend(self.passed_over.replace(of_others));
    }

    pub(super) fn uses(&self, steps: &Steps<'db>) -> Vec<Instance<'db>> {
        let used = |block: &Block<'db>| match &block.end {
            End::Call(Call { what: Callee::Known(resolved), .. }) => match &**resolved {
                Resolved::Made(instance) => Some(*instance),
                resolved => self.can_copy(resolved),
            },
            End::Drop { place, what: DropWhat::All, .. } => types::type_of_place(self.world, &steps.locals, place).map(|ty| Instance::whole(What::Drop(ty))),
            _ => None,
        };
        steps.blocks.iter().filter_map(used).collect()
    }

    /// Copies into the functions of a circle what they call, and shortens them.
    fn finish(&self, circle: Vec<Node<'db>>) {
        let all: Vec<Instance<'db>> = circle.iter().map(|node| node.instance).collect();
        // All of a circle are kept at once. So when another thread was faster,
        // they are all there, also if this one found only some of them.
        if !self.bodies.has_short(&all[0]) {
            let waits: bool = circle.iter().any(|node| node.short.as_ref().is_some_and(|short| self.waits_itself(&short.steps)));
            all.iter().for_each(|instance| _ = self.unfinished.borrow_mut().insert(*instance, Unfinished { short: None, waits }));
            let order: Vec<usize> = self.order_of(&circle);
            let mut nodes: Vec<Option<Node<'db>>> = circle.into_iter().map(Some).collect();
            let made = order.into_iter().filter_map(|index| Some(self.complete(nodes[index].take()?, waits)));
            self.bodies.keep_shorts(made.collect());
        }
        all.iter().for_each(|instance| _ = self.unfinished.borrow_mut().remove(instance));
    }

    fn complete(&self, node: Node<'db>, waits: bool) -> MadeShort<'db> {
        let Node { instance: of, mut short, mut reads, mut passed_over, .. } = node;
        if let Some(short) = &mut short {
            short.waits = waits;
            self.noting(&mut reads, &mut passed_over, &mut || self.copy_and_settle(short, &of));
            short.passed_over = passed_over.into_boxed_slice();
        }
        let short: Option<Arc<Short<'db>>> = short.map(Arc::new);
        self.unfinished.borrow_mut().insert(of, Unfinished { short: short.clone(), waits });
        MadeShort { of, short, reads }
    }

    fn asks_to_be_copied(&self, instance: &Instance<'db>) -> bool {
        match instance.what {
            What::Function(id) => matches!(self.world.inlining(id), Inlining::Asked | Inlining::Always),
            _ => true,
        }
    }

    /// Whether the function calls one that may take long, other than through
    /// one that is not done.
    fn waits_itself(&self, steps: &Steps<'db>) -> bool {
        calls(steps).any(|call| match waits(self.world, call) {
            Waits::Yes => true,
            Waits::No => false,
            Waits::As(instance) => self.function_waits(instance),
        })
    }

    /// By their places in `circle`: first those that are copied into others.
    ///
    /// In each circle one function is copied into none of the others: the
    /// heaviest of those that do not ask to be copied.
    fn order_of(&self, circle: &[Node<'db>]) -> Vec<usize> {
        if circle.len() == 1 {
            return vec![0];
        }
        let numbers: FxHashMap<Instance<'db>, usize> = circle.iter().enumerate().map(|(index, node)| (node.instance, index)).collect();
        let copied_into = |(index, node): (usize, &Node<'db>)| {
            let calls = node.short.iter().flat_map(|short| calls_to_copy(&short.steps));
            let copied = calls.filter_map(|(_, resolved)| numbers.get(&self.can_copy(&resolved)?).copied());
            copied.filter(|copied| *copied != index).collect()
        };
        // What is not in its place in `order` yet.
        let mut copied: Vec<Vec<usize>> = circle.iter().enumerate().map(copied_into).collect();
        let weight_of = |node: &Node<'db>| (!self.asks_to_be_copied(&node.instance), node.short.as_ref().map_or(0, |short| weight(&short.steps)));
        let weights: Vec<(bool, usize)> = circle.iter().map(weight_of).collect();
        let mut order: Vec<usize> = Vec::new();
        let mut left: Vec<usize> = (0..circle.len()).collect();
        loop {
            let ready: Vec<usize> = left.iter().copied().filter(|index| copied[*index].is_empty()).collect();
            if ready.is_empty() {
                let heaviest: Vec<usize> = in_circles(&left, &copied);
                let most: (bool, usize) = heaviest.iter().map(|index| weights[*index]).max().unwrap_or_default();
                let heaviest = heaviest.into_iter().filter(|index| weights[*index] == most);
                let Some(cut) = heaviest.min_by_key(|index| self.world.name(&circle[*index].instance)) else { return order };
                copied.iter_mut().for_each(|copied| copied.retain(|index| *index != cut));
                continue;
            }
            left.retain(|index| !ready.contains(index));
            copied.iter_mut().for_each(|copied| copied.retain(|index| !ready.contains(index)));
            order.extend(ready);
        }
    }
}

/// Those of `left` that others are copied into, and that are copied into
/// others: a circle, or what is between two.
fn in_circles(left: &[usize], copied: &[Vec<usize>]) -> Vec<usize> {
    let mut found: Vec<usize> = left.to_vec();
    loop {
        let is_copied = |index: &usize| found.iter().any(|into| copied[*into].contains(index));
        let fewer: Vec<usize> = found.iter().copied().filter(is_copied).collect();
        if fewer.len() == found.len() {
            return found;
        }
        found = fewer;
    }
}
