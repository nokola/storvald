//! The typed name of a `choice`, as a build writes it in `NAMES` and in a
//! widget's `<Widget>Names`: the choice's radios, tied to the enum its
//! pick comes as.

use std::marker::PhantomData;

use crate::page::{NodeId, Page};

/// The enum a build writes for a named `choice`: one variant per Radio,
/// in the order the file writes them (`PaintModeRowMode::Rainbow` for
/// `choice mode { Radio color; Radio rainbow; … }` in widget
/// `PaintModeRow`; on a page the choice's name alone, `Size`).
///
/// Needed so a pick is read and written as that enum, never a name or a
/// number: a radio the code does not name, or a name the file lost, stops
/// the build at the code's `match`. Only the build implements it.
pub trait PickName: Copy {
    /// The Radio's place among the choice's radios, from 0.
    fn place(self) -> u16;

    /// The variant at `place` (what `Value::VPick` carries).
    ///
    /// Returns `None` past the choice's last Radio.
    fn from_place(place: u16) -> Option<Self>;
}

/// A `choice` as a build names it: its `N` radios in the order the file
/// writes them, picked as `P`.
///
/// Needed so code writes a pick by the choice's own enum:
/// `rt.pick(self.names.mode, PaintModeRowMode::Rainbow)` turns that Radio
/// on and the choice's other radios off, and handing a tone to the mode
/// choice is a rustc error.
#[derive(Debug)]
pub struct Choice<P, const N: usize> {
    radios: [NodeId; N],
    pick: PhantomData<P>,
}

impl<P, const N: usize> Clone for Choice<P, N> {
    fn clone(&self) -> Self {
        *self
    }
}

impl<P, const N: usize> Copy for Choice<P, N> {}

impl<P: PickName, const N: usize> Choice<P, N> {
    /// The choice as the build names it. Only the code a build writes
    /// calls this.
    #[doc(hidden)]
    pub const fn from_build(radios: [NodeId; N]) -> Choice<P, N> {
        Choice { radios, pick: PhantomData }
    }

    /// The choice's radios, in the order the file writes them.
    pub const fn radios(&self) -> &[NodeId; N] {
        &self.radios
    }

    /// The Radio of `pick`.
    pub fn radio(&self, pick: P) -> NodeId {
        self.radios[usize::from(pick.place())]
    }

    /// The same choice in a subtree cloned from `from` to `to` (a
    /// repeat's row).
    pub fn rebase(self, from: NodeId, to: NodeId) -> Choice<P, N> {
        Choice { radios: self.radios.map(|r| r.rebase(from, to)), pick: PhantomData }
    }

    /// The choice whose radios the page's file names `names`, in that
    /// order.
    ///
    /// Needed by `<Widget>Names::bind`, for a page compiled at run time (a
    /// test's page): a built page has its choices in `NAMES`.
    ///
    /// Returns `None` when a name finds no node.
    pub fn bind(page: &Page, names: [&str; N]) -> Option<Choice<P, N>> {
        let mut radios: [NodeId; N] = [NodeId::new(0); N];
        for (radio, name) in radios.iter_mut().zip(names) {
            *radio = page.find(name)?;
        }
        Some(Choice { radios, pick: PhantomData })
    }
}
