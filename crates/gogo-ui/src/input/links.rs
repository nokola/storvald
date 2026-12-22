//! The keyboard on a link of a text: Tab goes from link to link of a sentence
//! or of a Document that is read, and Enter presses the one it is on.
//!
//! Needed because a link is no box: its Label or its Document has the
//! keyboard's focus, and `Runtime::focused_link` says which of its links.

use super::{EventKind, EventList, Input, event_action, scroll_ancestor};
use crate::layout::RectEpx;
use crate::page::{Kind, NodeId, Page};
use crate::rich::Tap;
use crate::runtime::{Resolved, Runtime, TapPlace};
use crate::units::Epx;

/// Whether `place` is of a link of `text` that shows: a Document keeps those
/// of a line that only touches its edge too.
fn is_shown_link(text: NodeId, height: Epx, place: &TapPlace) -> bool {
    place.label == text && matches!(place.tap, Some(Tap::Link(_) | Tap::Run(_))) && place.rect.bottom() > Epx::ZERO && place.rect.y < height
}

/// Whether Tab goes to the links of `node`: a Label, or a Document that is not
/// typed in, where Tab indents.
fn takes_links(page: &Page, rt: &Runtime, node: NodeId) -> bool {
    match page.nodes[node].kind {
        Kind::Label => true,
        Kind::Document => !rt.is_editable(page, node),
        _ => false,
    }
}

/// Whether `node` is a text with a link that Tab goes to.
pub(super) fn has_link(page: &Page, rt: &Runtime, res: &Resolved, node: NodeId) -> bool {
    // A Document takes the focus for itself, with a link or not.
    page.nodes[node].kind == Kind::Label && res.tap_places.iter().any(|place| is_shown_link(node, Epx(f32::MAX), place)) && takes_links(page, rt, node)
}

impl Input {
    /// The links of `text` in the order they are read, those out of view in a
    /// Document left out: Tab through a chat of 200 links would never reach
    /// the box under it.
    fn links_of(page: &Page, rt: &Runtime, res: &Resolved, rects: &[RectEpx], text: NodeId) -> Vec<Tap> {
        let mut links: Vec<Tap> = Vec::new();
        if !takes_links(page, rt, text) || rt.disabled(page, text) {
            return links;
        }
        for place in res.tap_places.iter().filter(|place| is_shown_link(text, rects[text].h, place)) {
            let Some(tap) = place.tap else { continue };
            let is_off: bool = matches!(tap, Tap::Run(run) if rt.disabled(page, run));
            // A link folded onto two lines has a place on each.
            if !is_off && !links.contains(&tap) {
                links.push(tap);
            }
        }
        links
    }

    /// Tab (Shift+Tab: `is_back`) in the text that has the keyboard: to its
    /// next link, or from its first one back to the text itself when that is a
    /// Document, which has keys of its own.
    ///
    /// Returns whether it went there. `false`: Tab leaves the text.
    pub(super) fn tab_inside_text(&mut self, page: &Page, rt: &mut Runtime, res: &Resolved, rects: &[RectEpx], is_back: bool) -> bool {
        let Some(text) = self.focus else { return false };
        let links: Vec<Tap> = Self::links_of(page, rt, res, rects, text);
        let at: Option<usize> = rt.focused_link().and_then(|(_, link)| links.iter().position(|other| *other == link));
        let next: Option<Tap> = match (at, is_back) {
            (Some(at), false) => links.get(at + 1).copied(),
            // It scrolled out of view, or is gone.
            (None, false) => links.first().copied(),
            (Some(0), true) if page.nodes[text].kind == Kind::Document => None,
            (Some(at), true) if at > 0 => Some(links[at - 1]),
            _ => return false,
        };
        if next.is_none() && !is_back {
            return false;
        }
        self.put_on_link(page, rt, res, rects, text, next);
        true
    }

    /// Tab came to `text`: the keyboard is on its first link, or on its last
    /// one for Shift+Tab (`is_back`). A Document comes first itself.
    pub(super) fn tab_into_text(&mut self, page: &Page, rt: &mut Runtime, res: &Resolved, rects: &[RectEpx], text: NodeId, is_back: bool) {
        if !is_back && page.nodes[text].kind == Kind::Document {
            return;
        }
        let links: Vec<Tap> = Self::links_of(page, rt, res, rects, text);
        let link: Option<Tap> = if is_back { links.last().copied() } else { links.first().copied() };
        self.put_on_link(page, rt, res, rects, text, link);
    }

    /// The keyboard goes to `link`, as a screen reader asks: the `Run` `of`, or
    /// a link of the text `of`. Nothing when it does not show.
    #[allow(clippy::too_many_arguments)]
    pub(super) fn focus_on_link(&mut self, page: &Page, rt: &mut Runtime, res: &Resolved, rects: &[RectEpx], of: NodeId, link: Tap, events: &mut EventList) {
        let text: Option<NodeId> = if matches!(link, Tap::Run(_)) { res.tap_places.iter().find(|place| place.tap == Some(link)).map(|place| place.label) } else { Some(of) };
        let Some(text) = text else { return };
        if Self::links_of(page, rt, res, rects, text).contains(&link) {
            self.grant(page, rt, res, rects, Some(text), true, events);
            self.put_on_link(page, rt, res, rects, text, Some(link));
        }
    }

    /// Presses the link the keyboard is on, as a click does.
    ///
    /// Returns whether it is on one that shows.
    pub(super) fn press_focused_link(&mut self, page: &Page, rt: &mut Runtime, res: &Resolved, rects: &[RectEpx], events: &mut EventList) -> bool {
        let Some((text, link)) = rt.focused_link().filter(|(text, link)| Self::links_of(page, rt, res, rects, *text).contains(link)) else { return false };
        self.press_link(page, rt, text, link, events);
        true
    }

    /// What a click on `link` of `text` reports.
    pub(super) fn press_link(&mut self, page: &Page, rt: &mut Runtime, text: NodeId, link: Tap, events: &mut EventList) {
        match link {
            Tap::Run(run) => self.push_event(page, rt, events, run, EventKind::Activate, event_action(page, run, "activate")),
            Tap::Link(link) => self.push_event(page, rt, events, text, EventKind::RunActivate(link), event_action(page, text, "run_activate")),
            Tap::Task(_) => {}
        }
    }

    fn put_on_link(&mut self, page: &Page, rt: &mut Runtime, res: &Resolved, rects: &[RectEpx], text: NodeId, link: Option<Tap>) {
        rt.focused_link = link.map(|link| (text, link));
        rt.dirty = true;
        let Some(place) = link.and_then(|link| res.tap_places.iter().filter(|place| place.label == text && place.tap == Some(link)).map(|place| place.rect).reduce(RectEpx::around)) else { return };
        let of: RectEpx = rt.rect_now(page, text, rects);
        let scroll: Option<NodeId> = if page.nodes[text].kind == Kind::Document { Some(text) } else { scroll_ancestor(page, res, text) };
        self.scroll_place_into_view(page, rt, res, rects, scroll, RectEpx { x: of.x + place.x, y: of.y + place.y, ..place });
    }
}
