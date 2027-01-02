//! A row or a tab that the person drags as a pane (`Host::drag_as_pane`):
//! a label with its name follows the pointer, and the page whose `Dock` it is
//! let go over opens it there. Outside every window, where windows follow the
//! pointer, the label is a window of its own (`is_pane_dragged_as_window`).
//!
//! Needed because gogo's own drag moves a pane that is open. A row of a list
//! is none yet: only the page's code knows what opens for it, and the `Dock`
//! may be another page's.
//!
//! That page hears of it as of a pane dragged out of a window
//! (`on:pane_from_outside=`, `Host::with_page_of_outside_panes`). It may be
//! the row's own page, with the list and the `Dock` in one file
//! (`Host::panes_from_outside`).

use gogo_ui::dock::{DesktopPlace, OutsidePane};
use gogo_ui::{DragLabel, DragPlate, Draw, Epx, Event, NO_NODE, NodeId, Phase, PointEpx, RectEpx, SizeEpx, Touch};

use super::Program;
use crate::app::App;
use crate::pages::{PageId, PageUi};
use crate::windows::WindowId;

/// What `Host::drag_as_pane` asked for, until the handler that called it
/// returned.
pub(crate) struct AskedPaneDrag {
    /// The page whose code asked.
    pub page: PageId,
    pub pane: OutsidePane,
    pub name: String,
    pub icon: Option<gogo_ui::ImageKey>,
    pub hint: String,
}

/// A row or a tab that a pointer drags as a pane.
pub(crate) struct PaneDrag {
    /// The pointer that holds it (`Touch::id`).
    pointer: u64,
    /// The page it is of, and how that page knows it.
    page: PageId,
    pane: OutsidePane,
    /// The page and the box it was dragged out of: a `List`, a `Tree` or a
    /// `Tabs`.
    from: (PageId, NodeId),
    #[cfg_attr(not(feature = "gpu"), allow(dead_code))]
    label: DragPlate,
    /// Whether the pane gets a window of its own when it is let go outside
    /// every one (`drop_dragged_pane_outside`).
    gets_window: bool,
    /// The window the drag began in: the system sends the pointer there
    /// until it lifts, wherever it is.
    began_in: WindowId,
    place: DragPlace,
    /// What the host said of the next sample
    /// (`Program::tell_window_under_dragged_pane`).
    told: Option<ToldPlace>,
}

/// Where the pointer is that drags a pane.
#[derive(Clone, Copy, Debug, PartialEq)]
struct DragPlace {
    /// The window under it; `None`: outside every window of the program.
    window: Option<WindowId>,
    /// The pointer in that window, from the top left of its inside. Outside
    /// every one: in the window the drag began in.
    at: PointEpx,
}

#[derive(Clone, Copy, Debug)]
struct ToldPlace {
    under: Option<(WindowId, PointEpx)>,
    outside: Option<DesktopPlace>,
}

impl<A: App> Program<A> {
    /// Whether the person drags something as a pane (`Host::drag_as_pane`).
    ///
    /// Needed by a host with several windows: it then says at each sample of
    /// the pointer which one is under it (`tell_window_under_dragged_pane`).
    #[inline]
    pub fn is_pane_dragged(&self) -> bool {
        self.pane_drag.is_some()
    }

    /// Says which window of the program is under the pointer that drags a
    /// pane, and where in it, from the top left of its inside. Called before
    /// the sample is handed on (`pointer`). `under`: `None` outside every one.
    /// `outside`: where a window opens if the person lets go outside, and how
    /// large; `None`: where the host puts it, as large as the open panes.
    ///
    /// Needed because the system sends the pointer to the window the drag
    /// began in, also over another one. Not told, the program takes the
    /// window whose turn it is, and the room around it as outside.
    pub fn tell_window_under_dragged_pane(&mut self, under: Option<(WindowId, PointEpx)>, outside: Option<DesktopPlace>) {
        if let Some(drag) = self.pane_drag.as_mut() {
            drag.told = Some(ToldPlace { under, outside });
        }
    }

    /// Starts the drag a page's handler of `on:drag_out=` asked for, with the
    /// pointer of `touch`, which holds nothing any more. `row`: what the event
    /// was on, a row or a tab, in its page.
    #[cold]
    #[inline(never)]
    pub(super) fn start_pane_drag(&mut self, touch: &Touch, row: (PageId, NodeId)) {
        let Some(asked) = self.nav.pane_drag.take() else { return };
        if !self.stack.contains(asked.page) || touch.phase != Phase::Move {
            return;
        }
        let place: DragPlace = self.place_of_dragging_pointer(touch.at);
        let list: NodeId = {
            let page: &gogo_ui::Page = &self.stack.get(row.0).page;
            std::iter::successors(Some(row.1), |node| Some(page.declared_parent(*node)).filter(|above| *above != NO_NODE)).find(|node| page.nodes[node.index()].kind.holds_rows() || page.nodes[node.index()].kind == gogo_ui::Kind::Tabs).unwrap_or(row.1)
        };
        let measure = self.assets.page_measure(self.window.px_per_epx);
        let page_ui: &mut PageUi = self.stack.get_mut(asked.page);
        let label: DragPlate = DragPlate::new(&mut page_ui.page, page_ui.runtime.resolved(), &DragLabel { name: &asked.name, icon: asked.icon, hint: &asked.hint }, &measure);
        let gets_window: bool = !self.windows.shows_one_window && self.page_and_those_around(asked.page).any(|page| self.stack.get(page).runtime.gives_outside_panes_a_window(&self.stack.get(page).page));
        self.stack.let_go_of(touch.id);
        self.windows.is_dragged_pane_opening = false;
        let began_in: WindowId = place.window.unwrap_or(self.facts.window_in_turn);
        self.pane_drag = Some(Box::new(PaneDrag { pointer: touch.id, page: asked.page, pane: asked.pane, from: (row.0, list), label, gets_window, began_in, place, told: None }));
        // What the mouse was over is lit no more.
        let mut heard: Vec<(PageId, Event)> = Vec::new();
        self.stack.unhover(&mut heard);
        for (id, event) in heard {
            self.hand_events(id, &[event]);
        }
        self.show_dragged_pane_landing(place);
    }

    /// The pointer of `touch` moved, lifted or was cancelled while it drags a
    /// pane: the mark of where the pane lands follows it, and the lift lands
    /// the pane there.
    ///
    /// Returns false for a pointer that drags none: its sample is a page's.
    #[inline]
    pub(super) fn follow_pane_drag(&mut self, touch: &Touch) -> bool {
        if self.pane_drag.as_ref().is_none_or(|drag| drag.pointer != touch.id) {
            return false;
        }
        self.move_pane_drag(touch);
        true
    }

    #[cold]
    #[inline(never)]
    fn move_pane_drag(&mut self, touch: &Touch) {
        let told: Option<ToldPlace> = self.pane_drag.as_mut().and_then(|drag| drag.told.take());
        let here: DragPlace = self.place_of_dragging_pointer(touch.at);
        let place: DragPlace = match told.map(|told| told.under) {
            Some(Some((window, at))) => DragPlace { window: Some(window), at },
            // The label stays in the window the drag began in.
            Some(None) => DragPlace { window: None, at: here.at },
            None => here,
        };
        match touch.phase {
            Phase::Down | Phase::Move => self.show_dragged_pane_landing(place),
            Phase::Cancel => _ = self.cancel_pane_drag(),
            Phase::Up => {
                self.show_dragged_pane_landing(place);
                let Some(drag) = self.pane_drag.take() else { return };
                if let Some(window) = place.window {
                    self.show_landing_in(window, &drag, None);
                    self.drop_dragged_pane(window, place.at, *drag);
                } else {
                    self.drop_dragged_pane_outside(*drag, told.and_then(|told| told.outside));
                }
            }
        }
    }

    /// Ends the drag of a pane with nothing moved: the label and the mark go.
    ///
    /// Returns whether one was dragged.
    pub(super) fn cancel_pane_drag(&mut self) -> bool {
        let Some(drag) = self.pane_drag.take() else { return false };
        if let Some(window) = drag.place.window {
            self.show_landing_in(window, &drag, None);
        }
        true
    }

    /// `cancel_pane_drag` when page `page` is the one it is of: it is freed.
    pub(super) fn forget_pane_drag_of(&mut self, page: PageId) {
        if self.pane_drag.as_ref().is_some_and(|drag| drag.page == page || drag.from.0 == page) {
            self.cancel_pane_drag();
        }
    }

    /// Where `at`, a point of the window whose turn it is as its pages get
    /// it, is: in a pane window of one of its pages, whose boxes lie beside
    /// the page, in the window itself, or outside.
    fn place_of_dragging_pointer(&self, at: PointEpx) -> DragPlace {
        if let Some(view) = self.pane_window_view_at(at) {
            return view;
        }
        let size = self.screen().view_epx;
        let is_inside: bool = RectEpx { x: Epx::ZERO, y: Epx::ZERO, w: size.w, h: size.h }.contains(at);
        // Dragged from a pane window: the point as that window has it.
        let corner: PointEpx = self.pane_drag.as_ref().and_then(|drag| self.corner_of_window(drag.began_in)).unwrap_or(PointEpx::ZERO);
        if is_inside && corner == PointEpx::ZERO {
            return DragPlace { window: Some(self.facts.window_in_turn), at };
        }
        DragPlace { window: None, at: PointEpx { x: at.x - corner.x, y: at.y - corner.y } }
    }

    /// The window that shows a pane window at `at`, a point beside the pages,
    /// and the point in it.
    fn pane_window_view_at(&self, at: PointEpx) -> Option<DragPlace> {
        let (window, corner) = self.pane_window_at(at)?;
        Some(DragPlace { window: Some(window), at: PointEpx { x: at.x - corner.x, y: at.y - corner.y } })
    }

    /// Shows where the dragged pane lands with the pointer at `place`, and
    /// takes the mark out of the window it was over before.
    fn show_dragged_pane_landing(&mut self, place: DragPlace) {
        // Out of its place for the calls, which take the program.
        let Some(mut drag) = self.pane_drag.take() else { return };
        let before: Option<WindowId> = std::mem::replace(&mut drag.place, place).window;
        if let Some(before) = before.filter(|before| Some(*before) != place.window) {
            self.show_landing_in(before, &drag, None);
        }
        if let Some(window) = place.window {
            self.show_landing_in(window, &drag, Some(place.at));
        }
        self.pane_drag = Some(drag);
    }

    /// Shows the mark of where `drag` lands that is let go at `at` of window
    /// `window`; `None`: the mark goes.
    fn show_landing_in(&mut self, window: WindowId, drag: &PaneDrag, at: Option<PointEpx>) {
        self.with_pages_of(window, |program, corner| {
            let at: Option<PointEpx> = at.map(|at| PointEpx { x: at.x + corner.x, y: at.y + corner.y }).filter(|at| !program.is_over_its_list(drag, *at));
            let pages: Vec<PageId> = program.pages_for_dragged(drag, at);
            program.show_landing_in_pages(&pages, at);
        });
    }

    /// The pages of the window whose turn it is that `drag` can be let go over
    /// at `at`: the row's own, and those a pane of it can
    /// (`pages_under_outside_pane`).
    fn pages_for_dragged(&self, drag: &PaneDrag, at: Option<PointEpx>) -> Vec<PageId> {
        let own = Some(drag.page).filter(|own| self.stack.is_ordered(*own));
        own.into_iter().chain(self.pages_under_outside_pane(drag.page, at)).collect()
    }

    /// The person let go of `drag` at `at` of window `window`: the first page
    /// there whose Dock takes a pane from outside hears it.
    fn drop_dragged_pane(&mut self, window: WindowId, at: PointEpx, drag: PaneDrag) {
        self.with_pages_of(window, |program, corner| {
            let at: PointEpx = PointEpx { x: at.x + corner.x, y: at.y + corner.y };
            if !program.is_over_its_list(&drag, at) {
                let pages: Vec<PageId> = program.pages_for_dragged(&drag, Some(at));
                program.drop_panes_in_pages(&pages, drag.page, vec![drag.pane], at);
            }
        });
    }

    /// The person let go of `drag` outside every window of the program: its
    /// own page, or the nearest one around it, whose Dock takes panes from
    /// outside, and gives one a window, opens it in a window of its own.
    ///
    /// Gotcha: nothing happens where the host shows one window alone.
    fn drop_dragged_pane_outside(&mut self, drag: PaneDrag, place: Option<DesktopPlace>) {
        if !drag.gets_window {
            return;
        }
        let pages: Vec<PageId> = self.page_and_those_around(drag.page).collect();
        for page in pages {
            let page_ui: &mut PageUi = self.stack.get_mut(page);
            let event: Option<Event> = page_ui.runtime.drop_outside_pane_in_window(&page_ui.page, page_ui.kept.rects(), place);
            if let Some(event) = event {
                self.windows.is_dragged_pane_opening = true;
                return self.hand_outside_panes(page, event, drag.page, vec![drag.pane]);
            }
        }
    }

    /// Page `page`, then the page whose box it is in, and so on outwards.
    fn page_and_those_around(&self, page: PageId) -> impl Iterator<Item = PageId> + '_ {
        std::iter::successors(Some(page), |page| self.parent_of.get(page.index()).copied().flatten().map(|(parent, _)| parent))
    }

    /// Whether `at`, in the window whose turn it is, is over what `drag` was
    /// dragged out of: a row let go there stays a row, so a person can change
    /// their mind. That is all of the list's page, or the list alone where that
    /// page has the Dock too.
    fn is_over_its_list(&self, drag: &PaneDrag, at: PointEpx) -> bool {
        let (page, list) = drag.from;
        if !self.stack.is_ordered(page) {
            return false;
        }
        let page_ui: &PageUi = self.stack.get(page);
        if page_ui.runtime.takes_panes_from_outside(&page_ui.page) { page_ui.kept.rects()[list.index()].contains(page_ui.to_page(at)) } else { page_ui.covers(at) }
    }

    /// Calls `call` with the turn given to the window whose pages window
    /// `window` shows, and with the corner a point of `window` is moved by for
    /// them: that of the pane window it shows, else zero.
    fn with_pages_of(&mut self, window: WindowId, call: impl FnOnce(&mut Program<A>, PointEpx)) {
        let (pages_of, corner): (WindowId, PointEpx) = self.pane_window_view(window).map_or((window, PointEpx::ZERO), |view| (view.of, view.place.origin()));
        self.in_window(pages_of, |program| call(program, corner));
    }

    /// The corner of the pane window that window `window` shows.
    fn corner_of_window(&self, window: WindowId) -> Option<PointEpx> {
        self.pane_window_view(window).map(|view| view.place.origin())
    }
}

impl<A> Program<A> {
    /// Whether what the person drags as a pane is outside every window of the
    /// program, and shows there as the window it gets when it is let go: the
    /// host draws it (`dragged_pane_lists`) and moves it with the pointer.
    ///
    /// Needed so a person sees what they hold over the desktop too, where no
    /// page is drawn. Nothing is opened for it yet: Esc leaves nothing behind.
    ///
    /// Returns false on a host whose windows do not follow the pointer
    /// (`set_can_windows_follow_pointer`): the label stays at the edge of the
    /// window the drag began in. False too where no Dock gives the pane a
    /// window.
    pub fn is_pane_dragged_as_window(&self) -> bool {
        self.pane_drag.as_deref().is_some_and(|drag| self.is_outside_as_window(drag))
    }

    /// Whether a page took the dragged pane that the person just let go of
    /// outside every window, and the next layout may ask for the pane's own
    /// window (`WindowsAsk::OpenPaneWindow`).
    ///
    /// Needed by the host that shows a dragged pane as a window: that one goes
    /// at once after Esc, and stays for a moment before the pane's own.
    ///
    /// Gotcha: it stays true where the page opens nothing for the pane. Wait
    /// for a moment, not for the end of it.
    pub fn is_dragged_pane_opening(&self) -> bool {
        self.windows.is_dragged_pane_opening
    }

    fn is_outside_as_window(&self, drag: &PaneDrag) -> bool {
        drag.place.window.is_none() && drag.gets_window && self.stack.can_windows_follow_pointer
    }

    /// What the window of a dragged pane draws, `size` large
    /// (`is_pane_dragged_as_window`): a title bar with the pane's icon and
    /// name, and an empty page.
    ///
    /// Returns `None` while no pane is dragged.
    #[cfg(feature = "gpu")]
    pub fn dragged_pane_lists(&self, size: SizeEpx) -> Option<DraggedPaneLists<'_>> {
        let drag: &PaneDrag = self.pane_drag.as_deref()?;
        Some(DraggedPaneLists { label: &drag.label, page: &self.stack.get(drag.page).page, size })
    }

    /// Hands `f` what the label of a dragged pane draws in window `window`,
    /// `room` large, over every page of it. Nothing while no pane is dragged,
    /// or it is over another window, or shows as a window itself.
    #[inline]
    #[cfg_attr(not(feature = "gpu"), allow(dead_code))]
    pub(super) fn list_drag_label<'a>(&'a self, window: WindowId, room: SizeEpx, f: &mut dyn FnMut(&[Draw], &'a gogo_ui::Page)) {
        let Some(drag) = self.pane_drag.as_deref() else { return };
        if drag.place.window.unwrap_or(drag.began_in) == window && !self.is_outside_as_window(drag) {
            let page: &'a gogo_ui::Page = &self.stack.get(drag.page).page;
            drag.label.draws(drag.place.at, RectEpx { x: Epx::ZERO, y: Epx::ZERO, w: room.w, h: room.h }, |draws| f(draws, page));
        }
    }

    /// A number that changes as the label of a dragged pane moves, comes or
    /// goes in the window whose turn it is (`picture_stamp_of_turn`).
    pub(super) fn drag_label_stamp(&self) -> u64 {
        self.pane_drag.as_deref().filter(|drag| !self.is_outside_as_window(drag)).map_or(0, |drag| (u64::from(drag.place.at.x.0.to_bits()) << 32 | u64::from(drag.place.at.y.0.to_bits())) ^ (drag.place.window.map_or(0, |window| u64::from(window.0) + 1)).rotate_left(17))
    }
}

/// What the window of a dragged pane draws (`Program::dragged_pane_lists`).
#[cfg(feature = "gpu")]
pub struct DraggedPaneLists<'a> {
    label: &'a DragPlate,
    page: &'a gogo_ui::Page,
    size: SizeEpx,
}

#[cfg(feature = "gpu")]
impl gogo_wgpu::DrawLists for DraggedPaneLists<'_> {
    fn for_each_list<'a>(&'a self, f: &mut dyn FnMut(&[Draw], &'a gogo_ui::Page)) {
        self.label.window_draws(self.size, |draws| f(draws, self.page));
    }
}
