//! How wide the strips of tabs of a page's Dock may be, where the page lays a
//! box of its own over one end of a strip: the window's buttons over the tabs of
//! projects, the button that hides the tree over those of files.

use turbodot::prelude::*;

/// Wider than any strip: one with nothing over it fills its group of tabs.
const ANY_WIDTH_EPX: Epx = Epx(100_000.0);

/// The widths a page wrote on its strips.
///
/// Needed because a strip belongs to another group of tabs once panes move, and
/// keeps what was written on it: each strip is asked about after each layout,
/// and what is right already is not written again. A page that writes at every
/// layout is laid out twice.
pub(crate) struct StripWidths {
    /// The end that a shortened strip keeps.
    keeps: prop::Halign,
    written: Vec<(NodeId, Epx)>,
}

impl StripWidths {
    pub fn new(keeps: prop::Halign) -> StripWidths {
        StripWidths { keeps, written: Vec::new() }
    }

    /// Has `strip` show `width` wide at the most; `None`: as wide as its group.
    ///
    /// Gotcha: what is written on a strip is zoomed with it, so it is written
    /// without the zoom. Zoomed tabs lay under the box beside them else.
    pub fn set(&mut self, ui: &mut PageUi, strip: NodeId, width: Option<Epx>) {
        let zoom: f32 = ui.runtime.resolved().zoom_of(strip);
        let width: Epx = width.map_or(ANY_WIDTH_EPX, |width| width.max(Epx::ZERO) / zoom);
        match self.written.iter_mut().find(|(known, _)| *known == strip) {
            Some((_, written)) if *written == width => return,
            Some((_, written)) => *written = width,
            // It fills its group as the file says.
            None if width == ANY_WIDTH_EPX => return,
            None => {
                self.written.push((strip, width));
                ui.runtime.set_prop_instant(strip, prop::HALIGN, self.keeps);
            }
        }
        ui.runtime.set_prop_instant(strip, prop::MAX_WIDTH, width);
    }
}
