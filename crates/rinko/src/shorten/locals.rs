//! What is known about each local: how often it is set, and whether something
//! else can reach it.

use super::visit::{self, Access};
use crate::steps::*;

#[derive(Clone, Copy, Debug, Default)]
pub(super) struct About {
    /// How many steps write it, or a part of it. A parameter is written once
    /// before the first step.
    pub writes: u32,
    /// How many steps read it by its name.
    pub reads: u32,
    /// Something has its address: it can change, and be read, without a step
    /// that names it.
    pub is_borrowed: bool,
    /// A panic drops it: it has to stay where it is.
    pub is_dropped_at_panic: bool,
    /// A call gets its own memory, and may write over it.
    pub is_given_away: bool,
    /// It may be read before anything has set it, for all that `separate`
    /// knows. In a loop such a read gets the value of the turn before.
    pub may_be_unset: bool,
}

impl About {
    /// Whether it has one value, for as long as anyone reads it.
    ///
    /// In a loop that is one value in each turn. What is made of it may stand
    /// for it all the same: the one write is on every way to that, and that is
    /// on every way to its readers. So no way sets it again in between.
    pub fn has_one_value(self) -> bool {
        self.writes == 1 && !self.is_borrowed && !self.may_be_unset
    }

    /// Whether it still has that value further on, where nothing read it so far.
    ///
    /// Needed because of `let count = big.count; change(big); count`: to read
    /// `big.count` there gives what `change` has made of it.
    pub fn keeps_its_value(self) -> bool {
        self.has_one_value() && !self.is_given_away
    }
}

/// Makes `about` right for the steps as they are now. What `separate` found out
/// stays: a value that was set is still set.
pub(super) fn count_again(steps: &mut Steps<'_>, about: &mut Vec<About>) {
    let old: Vec<About> = std::mem::replace(about, about_locals(steps));
    about.iter_mut().zip(old).for_each(|(about, old)| about.may_be_unset = old.may_be_unset);
}

pub(super) fn about_locals(steps: &mut Steps<'_>) -> Vec<About> {
    let mut about: Vec<About> = vec![About::default(); steps.locals.len()];
    for param in &mut about[1..=steps.param_count] {
        param.writes = 1;
    }
    // The caller reads it.
    about[RETURNED.0 as usize].reads = 1;
    visit::places(steps, &mut |place, access| {
        visit::indexes_in(place).for_each(|index| about[index.0 as usize].reads += 1);
        let local: &mut About = &mut about[place.local.0 as usize];
        if !visit::is_in_local(place) {
            local.reads += 1;
            local.is_dropped_at_panic |= access == Access::AtPanic;
            return;
        }
        match access {
            Access::Write => local.writes += 1,
            Access::Read | Access::Ask => local.reads += 1,
            Access::Address | Access::Drop => local.is_borrowed = true,
            Access::AtPanic => (local.is_borrowed, local.is_dropped_at_panic) = (true, true),
        }
    });
    for block in &steps.blocks {
        let End::Call(call) = &block.end else { continue };
        for arg in &call.args {
            if let Operand::Move(place) = arg
                && visit::is_in_local(place)
            {
                about[place.local.0 as usize].is_given_away = true;
            }
        }
    }
    about
}

/// Takes a step that is gone out of the count. Whether that is all there is to
/// it: not when the step took an address.
pub(super) fn forget(about: &mut [About], step: &mut Step<'_>) -> bool {
    let mut is_all: bool = true;
    visit::places_of_step(&mut step.kind, &mut |place, access| {
        visit::indexes_in(place).for_each(|index| about[index.0 as usize].reads -= 1);
        match access {
            _ if !visit::is_in_local(place) => about[place.local.0 as usize].reads -= 1,
            Access::Read | Access::Ask => about[place.local.0 as usize].reads -= 1,
            Access::Write => about[place.local.0 as usize].writes -= 1,
            Access::Address | Access::Drop | Access::AtPanic => is_all = false,
        }
    });
    is_all
}
