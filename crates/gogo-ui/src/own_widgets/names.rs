//! Written by the test `their_types_are_what_a_build_writes`: the parts of
//! gogo's own widgets by name, the same in every program.

use crate as gogo_ui;
use gogo_ui::NodeId;

/// The body of one `FindBar` instance, by node id (`root` = the instance itself).
#[allow(dead_code)]
#[derive(Clone, Copy, Debug)]
pub struct FindBarNames {
    pub root: NodeId,
    pub text: NodeId,
    pub count: NodeId,
    pub more: NodeId,
    pub back: NodeId,
    pub next: NodeId,
    pub close: NodeId,
}

impl FindBarNames {
    /// The same names over the instance `instance` of a page compiled at run time (a test's host page); `None` when a body node is missing.
    pub fn bind(page: &gogo_ui::Page, instance: &str) -> Option<FindBarNames> {
        Some(FindBarNames {
            root: page.find(instance)?,
            text: page.find(&format!("{instance}/text"))?,
            count: page.find(&format!("{instance}/count"))?,
            more: page.find(&format!("{instance}/more"))?,
            back: page.find(&format!("{instance}/back"))?,
            next: page.find(&format!("{instance}/next"))?,
            close: page.find(&format!("{instance}/close"))?,
        })
    }
}

impl FindBarNames {
    /// The same names under a subtree cloned from `from` to `to` (a repeat's row).
    pub fn rebase(self, from: NodeId, to: NodeId) -> FindBarNames {
        FindBarNames {
            root: self.root.rebase(from, to),
            text: self.text.rebase(from, to),
            count: self.count.rebase(from, to),
            more: self.more.rebase(from, to),
            back: self.back.rebase(from, to),
            next: self.next.rebase(from, to),
            close: self.close.rebase(from, to),
        }
    }
}

impl gogo_ui::RowNames for FindBarNames {
    fn row_root(&self) -> NodeId {
        self.root
    }

    fn rebase(self, from: NodeId, to: NodeId) -> FindBarNames {
        FindBarNames::rebase(self, from, to)
    }
}

/// The body of one `OnOffSwitch` instance, by node id (`root` = the instance itself).
#[allow(dead_code)]
#[derive(Clone, Copy, Debug)]
pub struct OnOffSwitchNames {
    pub root: NodeId,
    pub track: NodeId,
    pub thumb: NodeId,
    pub on_word: NodeId,
    pub off_word: NodeId,
}

impl OnOffSwitchNames {
    /// The same names over the instance `instance` of a page compiled at run time (a test's host page); `None` when a body node is missing.
    pub fn bind(page: &gogo_ui::Page, instance: &str) -> Option<OnOffSwitchNames> {
        Some(OnOffSwitchNames {
            root: page.find(instance)?,
            track: page.find(&format!("{instance}/track"))?,
            thumb: page.find(&format!("{instance}/thumb"))?,
            on_word: page.find(&format!("{instance}/onWord"))?,
            off_word: page.find(&format!("{instance}/offWord"))?,
        })
    }
}

impl OnOffSwitchNames {
    /// The same names under a subtree cloned from `from` to `to` (a repeat's row).
    pub fn rebase(self, from: NodeId, to: NodeId) -> OnOffSwitchNames {
        OnOffSwitchNames {
            root: self.root.rebase(from, to),
            track: self.track.rebase(from, to),
            thumb: self.thumb.rebase(from, to),
            on_word: self.on_word.rebase(from, to),
            off_word: self.off_word.rebase(from, to),
        }
    }
}

impl gogo_ui::RowNames for OnOffSwitchNames {
    fn row_root(&self) -> NodeId {
        self.root
    }

    fn rebase(self, from: NodeId, to: NodeId) -> OnOffSwitchNames {
        OnOffSwitchNames::rebase(self, from, to)
    }
}

/// The body of one `ProgressBar` instance, by node id (`root` = the instance itself).
#[allow(dead_code)]
#[derive(Clone, Copy, Debug)]
pub struct ProgressBarNames {
    pub root: NodeId,
    pub track: NodeId,
    pub done: NodeId,
}

impl ProgressBarNames {
    /// The same names over the instance `instance` of a page compiled at run time (a test's host page); `None` when a body node is missing.
    pub fn bind(page: &gogo_ui::Page, instance: &str) -> Option<ProgressBarNames> {
        Some(ProgressBarNames {
            root: page.find(instance)?,
            track: page.find(&format!("{instance}/track"))?,
            done: page.find(&format!("{instance}/done"))?,
        })
    }
}

impl ProgressBarNames {
    /// The same names under a subtree cloned from `from` to `to` (a repeat's row).
    pub fn rebase(self, from: NodeId, to: NodeId) -> ProgressBarNames {
        ProgressBarNames {
            root: self.root.rebase(from, to),
            track: self.track.rebase(from, to),
            done: self.done.rebase(from, to),
        }
    }
}

impl gogo_ui::RowNames for ProgressBarNames {
    fn row_root(&self) -> NodeId {
        self.root
    }

    fn rebase(self, from: NodeId, to: NodeId) -> ProgressBarNames {
        ProgressBarNames::rebase(self, from, to)
    }
}

