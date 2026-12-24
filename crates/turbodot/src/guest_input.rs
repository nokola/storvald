//! What a person does over a box that shows another program (`inside::GuestBox`)
//! and that no event of a page tells: letters that are still being composed, a
//! turn of the wheel sideways, two fingers that zoom, files that are dropped.
//!
//! Needed because gogo knows such a box as a `Surface` like any other. The
//! program (`Program`) puts what is for it here, and the box hands it on.
#![cfg_attr(not(feature = "window"), allow(dead_code))]

use std::path::PathBuf;
use std::sync::{Arc, Mutex, MutexGuard};

use gogo_ui::{NodeId, PointEpx, RectEpx};

/// One thing the person did. Places are from the box's top left corner.
#[derive(Clone, Debug, PartialEq)]
pub(crate) enum ForGuest {
    /// Letters an input method has not decided on yet, in place of those before.
    Composing(String),
    /// The decided ones; empty when the person gave them up.
    Composed(String),
    /// `notches` above 0: to what is at the left.
    WheelSideways { at: PointEpx, notches: f32 },
    /// Two fingers on a touchpad went so many times as far apart.
    Pinch { at: PointEpx, factor: f32 },
    /// `None`: nobody knows where they were dropped.
    Files { files: Vec<PathBuf>, at: Option<PointEpx> },
}

/// What waits for the program of one box, shared by the box and its page.
#[derive(Clone, Default)]
pub(crate) struct GuestInput(Arc<Mutex<Kept>>);

#[derive(Default)]
struct Kept {
    waiting: Vec<ForGuest>,
    caret: Option<RectEpx>,
}

impl GuestInput {
    fn kept(&self) -> MutexGuard<'_, Kept> {
        self.0.lock().unwrap()
    }

    pub(crate) fn push(&self, did: ForGuest) {
        self.kept().waiting.push(did);
    }

    /// All that waits, oldest first.
    pub(crate) fn take(&self) -> Vec<ForGuest> {
        std::mem::take(&mut self.kept().waiting)
    }

    /// Where the program has its caret in the box. `None`: it types nothing.
    ///
    /// Needed by the window: the OS shows its choices beside the caret while
    /// letters are composed.
    pub(crate) fn caret(&self) -> Option<RectEpx> {
        self.kept().caret
    }

    pub(crate) fn set_caret(&self, caret: Option<RectEpx>) {
        self.kept().caret = caret;
    }
}

/// The boxes of one page that show another program.
#[derive(Default)]
pub(crate) struct GuestInputs(Vec<(NodeId, GuestInput)>);

impl GuestInputs {
    /// `node` shows a program from now on, or none (`None`).
    pub(crate) fn set(&mut self, node: NodeId, input: Option<GuestInput>) {
        self.0.retain(|(of, _)| *of != node);
        self.0.extend(input.map(|input| (node, input)));
    }

    pub(crate) fn of(&self, node: Option<NodeId>) -> Option<&GuestInput> {
        self.0.iter().find(|(of, _)| Some(*of) == node).map(|(_, input)| input)
    }
}
