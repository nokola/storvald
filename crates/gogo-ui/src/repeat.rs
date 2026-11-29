//! The typed name of a `repeat`, as a build writes it in `NAMES` and in a
//! widget's `<Widget>Names`: the repeat's node, and the names of its
//! hidden template's row.

use crate::page::{NodeId, NodeName, Page};

/// The names of one row of a `repeat`: the row widget's `<Widget>Names`
/// when the row is a widget, the build's `<Repeat>Slot` otherwise.
///
/// Needed so `RepeatNames::at` moves the template's names to any row.
/// Only the build implements it.
pub trait RowNames: Copy {
    /// The row's root node.
    fn row_root(&self) -> NodeId;

    /// The same names under a row cloned from `from` to `to`.
    fn rebase(self, from: NodeId, to: NodeId) -> Self;
}

/// A `repeat` as a build names it: its node, and the names of the hidden
/// template its rows are cloned from.
///
/// Needed so code names the parts of a row by field, typed by the file:
/// `NAMES.big_rows.at(root).slider` on a page,
/// `self.names.marks.at(root).knob` in a widget's code, never a name
/// path.
///
/// The runtime's repeat calls take it as they take the node
/// (`rt.set_count(page, NAMES.big_rows, 3)`), and so does any call that
/// takes a node.
#[derive(Clone, Copy, Debug)]
pub struct RepeatNames<R> {
    node: NodeId,
    template: R,
}

impl<R: RowNames> RepeatNames<R> {
    /// The repeat as the build names it. Only the code a build writes
    /// calls this.
    #[doc(hidden)]
    pub const fn from_build(node: NodeId, template: R) -> RepeatNames<R> {
        RepeatNames { node, template }
    }

    /// The repeat's node: for a list of nodes, or a field that holds one.
    pub const fn node(&self) -> NodeId {
        self.node
    }

    /// Place of the repeat's node in a frame's rectangles.
    pub const fn index(&self) -> usize {
        self.node.index()
    }

    /// The names of the hidden template the rows are cloned from.
    pub fn template(&self) -> R {
        self.template
    }

    /// The names of the row whose root is `row_root` (one of
    /// `Runtime::items` or `Runtime::row_slots`).
    ///
    /// Costs one add per name: a row is the template's subtree cloned
    /// whole, each node at the same distance from the root.
    pub fn at(&self, row_root: NodeId) -> R {
        self.template.rebase(self.template.row_root(), row_root)
    }

    /// The same repeat in a subtree cloned from `from` to `to` (a repeat
    /// inside another repeat's row, or inside a widget in one).
    pub fn rebase(self, from: NodeId, to: NodeId) -> RepeatNames<R> {
        RepeatNames { node: self.node.rebase(from, to), template: self.template.rebase(from, to) }
    }

    /// The repeat the page's file names `name`, its row's names made by
    /// `row` from the template's root.
    ///
    /// Needed by `<Widget>Names::bind`, for a page compiled at run time
    /// (a test's page): a built page has its repeats in `NAMES`.
    ///
    /// Returns `None` when no node has the name, it is not a repeat, or
    /// `row` finds no row there.
    pub fn bind(page: &Page, name: &str, row: impl FnOnce(&Page, NodeId) -> Option<R>) -> Option<RepeatNames<R>> {
        let node: NodeId = page.find(name)?;
        let template: NodeId = page.repeats.iter().find(|r| r.node == node)?.template;
        Some(RepeatNames { node, template: row(page, template)? })
    }
}

impl<R: RowNames> NodeName for RepeatNames<R> {
    #[inline]
    fn node(self) -> NodeId {
        self.node
    }
}

impl<R> PartialEq<NodeId> for RepeatNames<R> {
    fn eq(&self, node: &NodeId) -> bool {
        self.node == *node
    }
}

impl<R> PartialEq<RepeatNames<R>> for NodeId {
    fn eq(&self, repeat: &RepeatNames<R>) -> bool {
        *self == repeat.node
    }
}

/// A name code has for a `repeat`: its typed name (`RepeatNames`), or its
/// node's id on a page compiled at run time (`page.find("tasks")`).
///
/// Needed so the runtime's repeat calls (`set_count`, `set_items`,
/// `items`, `row_slots`, `reserve`) take what `NAMES` holds, and never a
/// Surface.
pub trait RepeatName: Copy {
    /// The repeat's node.
    fn repeat_node(self) -> NodeId;
}

impl RepeatName for NodeId {
    #[inline]
    fn repeat_node(self) -> NodeId {
        self
    }
}

impl<R: RowNames> RepeatName for RepeatNames<R> {
    #[inline]
    fn repeat_node(self) -> NodeId {
        self.node
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::compile::compile;
    use crate::runtime::Runtime;

    /// One row's names, as a build writes them.
    #[derive(Clone, Copy, Debug, PartialEq)]
    struct Tag {
        root: NodeId,
        word: NodeId,
    }

    impl RowNames for Tag {
        fn row_root(&self) -> NodeId {
            self.root
        }

        fn rebase(self, from: NodeId, to: NodeId) -> Tag {
            Tag { root: self.root.rebase(from, to), word: self.word.rebase(from, to) }
        }
    }

    /// `at` moves the template's names to a row the runtime made, `bind`
    /// finds a repeat and its template on a page compiled at run time,
    /// and the runtime's repeat calls take the typed name.
    ///
    /// Needed so a row's parts named by field are the row's own nodes,
    /// the ones its name path finds.
    #[test]
    fn at_names_the_parts_of_a_row_the_runtime_made() {
        let c = compile("View v { Column c { repeat tags capacity=2 { Layers tag { Label word text=\"w\" } } } }", &|_| None);
        assert!(!crate::has_errors(&c.diags), "{:#?}", c.diags);
        let mut page: Page = c.page.clone();
        let tags: RepeatNames<Tag> = RepeatNames::bind(&page, "tags", |page, template| Some(Tag { root: template, word: page.find("tags/item/word")? })).expect("a repeat");
        assert_eq!(tags.node(), page.find("tags").unwrap());
        assert!(RepeatNames::<Tag>::bind(&page, "c", |_, template| Some(Tag { root: template, word: template })).is_none(), "a Column is no repeat");
        let mut rt = Runtime::new(&page);
        rt.set_count(&mut page, tags, 2);
        let rows: Vec<NodeId> = rt.items(&page, tags);
        assert_eq!(rows.len(), 2);
        assert_eq!(rt.row_slots(tags), &rows[..]);
        assert_eq!(tags.at(rows[1]), Tag { root: rows[1], word: page.find("tags/1/word").unwrap() });
        assert_eq!(tags.template().word, page.find("tags/item/word").unwrap());
        // Moved to a subtree cloned 100 nodes on: the repeat and its row.
        let moved: RepeatNames<Tag> = tags.rebase(NodeId::new(0), NodeId::new(100));
        assert_eq!(moved.node().index(), tags.node().index() + 100);
        assert_eq!(moved.template().word.index(), tags.template().word.index() + 100);
    }
}
