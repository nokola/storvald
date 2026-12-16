//! The typed names of a `Tabs`, as a build writes them: the enum of its
//! tabs (`TabName`), and the `Tabs` itself in `NAMES` (`TabsName`).

use std::marker::PhantomData;

use crate::page::{NodeId, NodeName, Page};
use crate::runtime::ItemKey;

/// The enum a build writes for a `Tabs`: one variant per `Tab` line the
/// file writes out, and one, holding the row's key, for the `Tab` of its
/// `repeat`:
///
/// ```text
/// Tabs tabs … {
///     layout Row {
///         Tab home …                          // Tab::Home
///         repeat projects by $item.id {
///             Tab open …                      // Tab::Open(key)
///         }
///     }
/// }
/// ```
///
/// Needed so a pick is read (the handler of `on:change=`, of
/// `on:close=`, and of any line inside a tab) and written
/// (`Runtime::pick_tab`) as a variant the Rust compiler checks: a tab
/// the code does not name, or a name the file lost, stops the build at
/// the code's `match`. Only the build implements it.
pub trait TabName: Sized {
    /// The tab's place among the `Tab` lines of its `Tabs`, from 0 in the
    /// order the file writes them; every row of the `repeat` has the
    /// place of the repeat's one `Tab` line.
    fn place(&self) -> u16;

    /// The row's key, for a tab the `repeat` made; `None` for a tab the
    /// file writes out.
    fn key(&self) -> Option<&ItemKey>;

    /// The variant at `place`, holding `key` when it is the repeat's.
    ///
    /// Returns `None` past the last `Tab` line, and for the repeat's
    /// place with no key.
    fn from_tab(place: u16, key: Option<ItemKey>) -> Option<Self>;
}

/// A `Tabs` as a build names it in `NAMES`: its node, and the enum of
/// its tabs.
///
/// Needed so code picks a tab by that `Tabs`' own enum
/// (`rt.pick_tab(&page, NAMES.tabs, &Tab::Home)`): a tab of another
/// `Tabs` does not compile. Any call that takes a node takes it too.
#[derive(Debug)]
pub struct TabsName<T> {
    node: NodeId,
    tab: PhantomData<T>,
}

impl<T> Clone for TabsName<T> {
    fn clone(&self) -> Self {
        *self
    }
}

impl<T> Copy for TabsName<T> {}

impl<T: TabName> TabsName<T> {
    /// The `Tabs` as the build names it. Only the code a build writes
    /// calls this.
    #[doc(hidden)]
    pub const fn from_build(node: NodeId) -> TabsName<T> {
        TabsName { node, tab: PhantomData }
    }

    /// The `Tabs`' node.
    pub const fn node(&self) -> NodeId {
        self.node
    }

    /// Place of the `Tabs`' node in a frame's rectangles.
    pub const fn index(&self) -> usize {
        self.node.index()
    }

    /// The `Tabs` the page's file names `name`.
    ///
    /// Needed on a page compiled at run time (a test's page): a built
    /// page has its `Tabs` in `NAMES`.
    ///
    /// Returns `None` when no node has the name.
    pub fn bind(page: &Page, name: &str) -> Option<TabsName<T>> {
        Some(TabsName { node: page.find(name)?, tab: PhantomData })
    }

    /// The same `Tabs` in a subtree cloned from `from` to `to`. Every name
    /// of a widget's body has this call, for a widget in a `repeat`'s row.
    pub const fn rebase(self, from: NodeId, to: NodeId) -> TabsName<T> {
        TabsName { node: self.node.rebase(from, to), tab: PhantomData }
    }
}

impl<T> NodeName for TabsName<T> {
    #[inline]
    fn node(self) -> NodeId {
        self.node
    }
}

impl<T> PartialEq<NodeId> for TabsName<T> {
    fn eq(&self, node: &NodeId) -> bool {
        self.node == *node
    }
}

impl<T> PartialEq<TabsName<T>> for NodeId {
    fn eq(&self, tabs: &TabsName<T>) -> bool {
        *self == tabs.node
    }
}
