//! The four-finger tap that flips the app's debug switch on a phone
//! (`Hooks::debug_switch`; the desktop has F12): an app's debug overlay,
//! for one, shows or hides on it.
//!
//! Needed because a store build has no keyboard and must show a user
//! nothing of the overlay: it starts hidden, and four fingers landing
//! together is a touch no page or tool reads (one finger paints, two
//! pinch), so it can be the switch without taking anything from them.
//!
//! The switch fires the moment the FOURTH distinct finger is down. From
//! then until every finger lifts the touch is swallowed — the loop
//! cancels the fingers it already forwarded (so a pinch two of them
//! began is undone, not finished) and forwards nothing more, a fifth
//! finger included. Lifting all fingers re-arms it.
//!
//! Only while the app turns it on (`Hooks::is_four_finger_tap_on`, a
//! developer setting, say): with it off (the default) four fingers are
//! four ordinary fingers, because users of a store app opened its overlay
//! by accident. The fingers are counted either way, so
//! turning the setting on mid-touch never fires on a stale count.

/// Fingers down at once that flip the debug switch.
pub const FINGERS: usize = 4;

#[derive(Default)]
pub struct FourFingerTap {
    /// The fingers down right now, by the platform's touch id.
    down: Vec<u64>,
    /// Up from the fire until every finger lifts.
    swallowing: bool,
}

impl FourFingerTap {
    /// A finger landed. `is_enabled`: whether the app has the tap on
    /// (`Hooks::is_four_finger_tap_on`).
    ///
    /// Returns true exactly when the switch is enabled, this finger is the
    /// fourth down and the switch was not fired yet in this touch — the
    /// caller flips the switch and cancels the other fingers; swallowing
    /// starts.
    pub fn down(&mut self, id: u64, is_enabled: bool) -> bool {
        if !self.down.contains(&id) {
            self.down.push(id);
        }
        if is_enabled && !self.swallowing && self.down.len() >= FINGERS {
            self.swallowing = true;
            return true;
        }
        false
    }

    /// A finger lifted or was cancelled by the OS. The last one lifting
    /// re-arms the switch.
    pub fn up(&mut self, id: u64) {
        self.down.retain(|f| *f != id);
        if self.down.is_empty() {
            self.swallowing = false;
        }
    }

    /// Whether the current touch is the switch's: every sample of it is
    /// dropped, the fire itself included.
    pub fn swallowing(&self) -> bool {
        self.swallowing
    }

    /// The fingers down right now (the ones a fire cancels).
    pub fn fingers(&self) -> &[u64] {
        &self.down
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_fourth_finger_fires_once_and_the_touch_is_swallowed_until_all_lift() {
        let mut tap = FourFingerTap::default();
        assert!(!tap.down(1, true));
        assert!(!tap.down(2, true));
        assert!(!tap.down(3, true));
        assert!(!tap.swallowing(), "three fingers: nothing yet");
        assert!(tap.down(4, true), "the fourth fires");
        assert!(tap.swallowing());
        assert_eq!(tap.fingers(), &[1, 2, 3, 4]);
        assert!(!tap.down(5, true), "a fifth finger changes nothing");
        assert!(!tap.down(4, true), "a repeated id does not fire again");
        tap.up(4);
        tap.up(5);
        tap.up(1);
        assert!(tap.swallowing(), "still swallowing while any finger stays");
        assert!(!tap.down(6, true), "no re-fire until every finger lifted");
        tap.up(2);
        tap.up(3);
        tap.up(6);
        assert!(!tap.swallowing(), "all lifted: re-armed");
        assert!(tap.fingers().is_empty());
        assert!(!tap.down(1, true));
        assert!(!tap.down(2, true));
        assert!(!tap.down(3, true));
        assert!(tap.down(4, true), "the next four-finger touch fires again");
    }

    #[test]
    fn fewer_fingers_never_fire_and_leave_nothing_behind() {
        let mut tap = FourFingerTap::default();
        for round in 0..3u64 {
            assert!(!tap.down(round * 10 + 1, true));
            assert!(!tap.down(round * 10 + 2, true));
            assert!(!tap.down(round * 10 + 3, true));
            assert!(!tap.swallowing());
            tap.up(round * 10 + 1);
            tap.up(round * 10 + 2);
            tap.up(round * 10 + 3);
        }
        assert!(tap.fingers().is_empty());
    }

    #[test]
    fn with_developer_mode_off_four_fingers_never_fire_or_swallow() {
        let mut tap = FourFingerTap::default();
        for id in 1..=5u64 {
            assert!(!tap.down(id, false), "finger {id}");
            assert!(!tap.swallowing(), "the touch goes to the pages");
        }
        assert_eq!(tap.fingers(), &[1, 2, 3, 4, 5], "still counted");
        for id in 1..=5u64 {
            tap.up(id);
        }
        assert!(tap.fingers().is_empty());
        for id in 1..=3u64 {
            assert!(!tap.down(id, true));
        }
        assert!(tap.down(4, true), "turned on: the next four-finger touch fires");
    }
}
