//! The numbers the nodes of a page have on the page that takes its place.

use crate::page::{NO_NODE, NodeId};

/// Which node of a new page each node of the page before it is.
///
/// Needed because each compile numbers the nodes in its file's order: with a
/// box added, all after it have other numbers. A hot reload gives the new page
/// the old numbers, for the program's code, which knows those
/// (`crate::reshape`). New code knows the new ones, and what the person and the
/// old code did is then brought to them (`crate::reload::renumber`).
#[derive(Clone, Debug)]
pub struct NewNumbers {
    /// By old number. `NO_NODE`: the node is gone. `None`: every node keeps
    /// its number.
    numbers: Option<Vec<NodeId>>,
}

impl NewNumbers {
    /// Every node keeps its number.
    pub(crate) fn same() -> NewNumbers {
        NewNumbers { numbers: None }
    }

    /// `numbers`: by old number, `NO_NODE` for a node that is gone.
    #[cfg(feature = "hot-reload")]
    pub(crate) fn new(numbers: Vec<NodeId>) -> NewNumbers {
        NewNumbers { numbers: Some(numbers) }
    }

    pub(crate) fn are_same(&self) -> bool {
        self.numbers.is_none()
    }

    /// How many nodes the page before had, rows and all; 0 when every node
    /// keeps its number.
    pub(crate) fn len(&self) -> usize {
        self.numbers.as_ref().map_or(0, Vec::len)
    }

    /// The number `old` has now. `None`: it is gone.
    pub fn of(&self, old: NodeId) -> Option<NodeId> {
        if old == NO_NODE {
            return None;
        }
        let Some(numbers) = &self.numbers else { return Some(old) };
        numbers.get(old.index()).copied().filter(|new| *new != NO_NODE)
    }

    /// Notes that the row node `old` is `new` now.
    pub(crate) fn note(&mut self, old: NodeId, new: NodeId) {
        if let Some(numbers) = &mut self.numbers {
            if numbers.len() <= old.index() {
                numbers.resize(old.index() + 1, NO_NODE);
            }
            numbers[old] = new;
        }
    }

    /// Brings `node` to its new number. A node that is gone is `None` after it.
    pub fn follow(&self, node: &mut Option<NodeId>) {
        *node = node.and_then(|old| self.of(old));
    }

    /// Brings the node of each entry of `list` to its new number. An entry
    /// whose node is gone leaves the list.
    pub fn follow_in<T>(&self, list: &mut Vec<T>, node_of: impl Fn(&mut T) -> &mut NodeId) {
        list.retain_mut(|entry| {
            let node: &mut NodeId = node_of(entry);
            let new: Option<NodeId> = self.of(*node);
            *node = new.unwrap_or(NO_NODE);
            new.is_some()
        });
    }
}
