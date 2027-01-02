//! What a client writes: a page, and what a page gets with every call.

use std::any::{Any, TypeId};
use std::borrow::Cow;
use std::cell::{Cell, RefCell};

use gogo_text::TextEngine;
use gogo_ui::{ChildPageName, CommandSurface, Event, EventKind, FontKey, HandlerName, Kind, NodeId, Signals, StaticPage, StrId, SurfaceCommands, SurfacesOf, WidgetSet};

use crate::pages::{PageId, PageUi};
use gogo_ui::prop::WindowAction;
use gogo_ui::reload::Reloader;
use crate::page_ui::Layout;
use crate::device_facts::DeviceRef;
use crate::windows::{WindowName, WindowOptions};
use crate::language::Language;
use crate::script_fonts::{ScriptFont, ScriptFonts};
use std::path::PathBuf;

use crate::picture::Picture;
use crate::platform::{PickedImage, Platform, PlatformAsks, SaveFailure, SavedImage};
use crate::files::{Files, FilesAsks};
use crate::new_version::{Updates, UpdatesState};
use crate::sound::{Sound, SoundAsks};
use crate::Waker;
use crate::load_groups::{Assets, LoadGroup};
#[cfg(feature = "gpu")]
use crate::pages::{OtherPages, TexturePlacement, UiAssets};
use gogo_ui::{ItemKey, MotionSettings, SizeEpx, WholeSizePx};

/// Page as build compiled it from its `.gogo` file: `PAGE` of page's
/// module in `ui`.
pub type BuiltPage = StaticPage;

/// Page's answer to back request.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Back {
    /// Page leaves, page before it shows.
    Leave,
    /// Page stays: it used the request itself, to close a panel or to ask
    /// "keep or discard".
    ///
    /// The default: a page whose code can't be asked stays (the cargo feature
    /// `live`, after a panic).
    #[default]
    Stay,
}

/// How much of the screen a page covers. Page says it with `const KIND`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PageKind {
    /// Page covers whole screen. Once it is in place, pages under it
    /// are not drawn.
    ///
    /// A fullscreen page whose file says `backdrop` is drawn on the
    /// program's backdrop page (`Nav::set_backdrop`): pages under it
    /// are not drawn from its first frame, backdrop page is.
    Fullscreen,
    /// Page lets page under it show: a dialog, a translucent sheet. Pages
    /// under it stay drawn.
    Overlay,
}

/// One thing user did on a page, under handler name from page's file.
///
/// Needed so page code matches on its own `Handler` enum: handler with no
/// arm stops build. With node id compares, a new button does nothing and
/// nothing says so.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PageEvent<'a, H> {
    pub handler: H,
    /// What happened, with its value: slider's new value, finger's place.
    pub kind: EventKind,
    /// Node it happened on. In a list: the row's own node;
    /// `PageUi::row_key` gives the item.
    pub node: NodeId,
    /// Set by `prevent_default`.
    default: DefaultAction<'a>,
}

impl<'a, H> PageEvent<'a, H> {
    /// An event code makes and hands to a page's `handle` itself: a
    /// test's, or a host's of its own.
    ///
    /// Needed because a page event has a field of TurboDot's own (what
    /// `prevent_default` keeps from happening). TurboDot does nothing after
    /// the handler of an event made here, so `prevent_default` on it
    /// changes nothing.
    pub fn new(handler: H, kind: EventKind, node: NodeId) -> PageEvent<'a, H> {
        PageEvent { handler, kind, node, default: DefaultAction(None) }
    }

    /// An event TurboDot hands to a handler, then reads `prevented` to know
    /// whether to do what it does after it.
    fn with_default(handler: H, kind: EventKind, node: NodeId, prevented: &'a Cell<bool>) -> PageEvent<'a, H> {
        PageEvent { handler, kind, node, default: DefaultAction(Some(prevented)) }
    }

    /// Keeps TurboDot from what it does after this handler returns: it
    /// opens the address of a pressed `Run` with `url=`, and does what a
    /// pressed `WindowButton` says (`action=`).
    ///
    /// Needed so a handler can ask first ("You are leaving the app"), or
    /// say there is no network, and open the address later itself
    /// (`host.platform.open_url`) or not at all. A handler that does not
    /// call it lets the address open.
    ///
    /// Does nothing on an event TurboDot does nothing after.
    pub fn prevent_default(&self) {
        if let Some(prevented) = self.default.0 {
            prevented.set(true);
        }
    }
}

/// Whether a handler kept TurboDot from what it does after it
/// (`PageEvent::prevent_default`).
///
/// Equal to any other: it is no part of what the user did, so two
/// events of one press compare equal.
#[derive(Clone, Copy, Debug)]
struct DefaultAction<'a>(Option<&'a Cell<bool>>);

impl PartialEq for DefaultAction<'_> {
    fn eq(&self, _other: &DefaultAction<'_>) -> bool {
        true
    }
}

/// What a page gets with every call.
///
/// Needed as one value so page functions take one parameter, and a page
/// of a program that shares nothing never names `app`.
pub struct Host<'a, A = ()> {
    /// Program-wide state, reached by every page.
    pub app: &'a mut A,
    /// The page being called: its nodes, texts, rows, rectangles.
    pub ui: &'a mut PageUi,
    /// Opens another page, asks for back.
    pub nav: &'a mut Nav<A>,
    /// Program's fonts: adds one no page's file names.
    pub fonts: Fonts<'a>,
    /// Asks the device for a photo (`Page::image_picked` hears the
    /// answer), for a folder or a file (`Page::folder_picked`,
    /// `Page::file_picked`), to save a picture (`Page::image_saved`), to
    /// share one, to open a link, and so on.
    pub platform: Platform<'a>,
    /// Plays music, and stops it.
    pub sound: Sound<'a>,
    /// Asks to hear when something in a folder changes
    /// (`Page::files_changed`).
    pub files: Files<'a>,
    /// The new version of the program that waits, and what a press on
    /// "Update" does.
    pub updates: Updates<'a>,
    /// Loads a load group of pictures, and frees it
    /// (`Page::group_loaded`).
    pub assets: Assets<'a>,
    /// Facts of the device: today's date, its language, its memory, its
    /// OS, whether its screen takes fingers. Read where used; each call
    /// asks the device. Program's screen and clock are read through it
    /// too (`screen`, `safe`, `now_secs`, `last_input_secs`,
    /// `rest_secs`).
    pub device: DeviceRef<'a>,
    /// Program's language: switches every page to another, says which
    /// one shows.
    pub language: Language<'a>,
    /// Every other live page, for a call into one (`with_page`,
    /// `with_child_page`) and for a signal to the page that hears it
    /// (`emit`).
    pub(crate) others: OtherLivePages<'a, A>,
}

/// Every live page but the ones whose function is running, as a running
/// page reaches them (`Host::with_page`).
///
/// Needed so a page calls into another page at once, with no allocation:
/// a page whose function is running has its struct taken out of
/// `objects`, so no call reaches it a second time.
pub(crate) struct OtherLivePages<'a, A> {
    /// Each live page's struct, by page's id. `None`: no such page, or
    /// its function is running.
    pub(crate) objects: &'a mut [Option<Box<dyn PageObject<A>>>],
    /// Slots of pages with an id under `split_at`.
    pub(crate) before: &'a mut [Option<PageUi>],
    /// Slots of pages with an id over `split_at`.
    pub(crate) after: &'a mut [Option<PageUi>],
    /// Id of the page the engine called: its slot is in neither slice.
    /// For a call of program's state (`AppHost`): count of slots, all
    /// of them in `before`.
    pub(crate) split_at: usize,
    /// Page whose function is running: page `host.ui` is of. For a
    /// call of program's state: `PageId::NONE`.
    pub(crate) own: PageId,
    /// By page's id: page it is a child page of, and that page's box.
    pub(crate) parent_of: &'a [Option<(PageId, NodeId)>],
    /// By page's id: true for a page its box keeps asleep
    /// (`Nav::show_child_page`): the box shows another page. May be
    /// shorter than the pages' count: a page past its end is not asleep.
    pub(crate) is_asleep: &'a [bool],
    /// By page's id: true for a page its box shows no more, or not yet no
    /// more: one under a page opened over it, or on its way out
    /// (`Program::is_passed`). May be shorter than the pages' count.
    pub(crate) is_passed: &'a [bool],
    /// Pages user went through, oldest first.
    pub(crate) back_stack: &'a [PageId],
    /// By page's id: signals of other pages, kept until page hears
    /// them. `None`: page's file wires no signal of another page.
    pub(crate) signals_to_hear: &'a mut [Option<SignalsToHear>],
    /// Program's backdrop page (`Nav::set_backdrop`).
    pub(crate) backdrop: Option<PageId>,
    /// Page on top of the backdrop, and its root: it gets the backdrop
    /// page's signals (`Program::backdrop_hearer`).
    pub(crate) backdrop_hearer: Option<(PageId, NodeId)>,
}

impl<A> OtherLivePages<'_, A> {
    /// Slot of page `id`. `None` for the page the engine called.
    fn slot(&mut self, id: PageId) -> Option<&mut Option<PageUi>> {
        let index: usize = id.index();
        if index < self.split_at {
            return self.before.get_mut(index);
        }
        self.after.get_mut(index.checked_sub(self.split_at + 1)?)
    }

    /// Live page whose struct is of type `page_type` and whose function
    /// is not running: one on the back stack, topmost first, else any
    /// other (`Program::page_of_type`).
    /// Whether the live page at `index` has a struct of `page_type`. False
    /// for a page whose function is running.
    pub(crate) fn is_of_type(&self, index: usize, page_type: TypeId) -> bool {
        self.objects.get(index).and_then(|object| object.as_ref()).is_some_and(|object| object.page_type() == page_type)
    }

    pub(crate) fn page_of_type(&self, page_type: TypeId) -> Option<PageId> {
        let is_that_type = |index: usize| self.is_of_type(index, page_type);
        self.back_stack.iter().rev().copied().find(|id| is_that_type(id.index())).or_else(|| (0..self.objects.len()).find(|index| is_that_type(*index)).map(PageId::from_index))
    }

    /// Child page shown in box `node` of page `parent`: not one the
    /// box keeps asleep, nor one another page was opened over.
    fn child_at(&self, parent: PageId, node: NodeId) -> Option<PageId> {
        let is_set = |list: &[bool], index: usize| list.get(index).copied().unwrap_or(false);
        self.parent_of.iter().enumerate().position(|(index, slot)| *slot == Some((parent, node)) && !is_set(self.is_asleep, index) && !is_set(self.is_passed, index)).map(PageId::from_index)
    }
}

/// Signals other pages raised for a page, as page's own handlers, kept
/// until page hears them (`PageObject::hear_signals`): its child pages'
/// (`ChildPage … on:<signal>=`), and the backdrop page's while page is
/// on top of the backdrop (`backdrop page=… on:<signal>=`).
///
/// Needed apart from page's struct: a page may raise a signal while
/// the hearing page's function runs (that page called into it), and
/// that struct is then out of reach.
pub(crate) struct SignalsToHear {
    /// `Vec<(NodeId, H)>` of hearing page's `Handler` type `H`: node and
    /// handler of each signal, in the order raised. Keeps its room
    /// between signals, so a signal allocates nothing once it has grown.
    pub(crate) kept: Box<dyn Any>,
    /// A second list of that type, empty between calls: the signals
    /// page is hearing now are here, so a signal raised meanwhile has
    /// `kept` to wait in.
    pub(crate) hearing: Box<dyn Any>,
    /// Adds to `kept` the handler page's file wires `signal` of the
    /// child page in box `node` to. Returns false when it wires none.
    pub(crate) keep_child_page_signal: fn(&mut dyn Any, NodeId, &dyn Any) -> bool,
    /// Adds to `kept` the handler page's `backdrop` line wires `signal`
    /// of the backdrop page to, on node `root`, the page's root. Returns
    /// false when it wires none.
    pub(crate) keep_backdrop_signal: fn(&mut dyn Any, NodeId, &dyn Any) -> bool,
    /// True while `kept` holds a signal.
    pub(crate) has_kept: bool,
}

impl<'a, A: 'static> Host<'a, A> {
    /// What a thread of this page's own wakes the window with, once it has
    /// something to show (`Waker`).
    pub fn waker(&self) -> Waker {
        self.device.facts.waker.clone()
    }

    /// Calls `call` now with the live page whose struct is a `P`.
    /// Allocates nothing.
    ///
    /// Needed for one page to say something to another, or to read it: a
    /// page to a layer that shows a toast, a pause page to the world
    /// under it.
    ///
    /// Of several live pages of that type, the one on the back stack is
    /// called, topmost first. The backdrop page alone: `with_backdrop`.
    ///
    /// WARNING: a page whose function is running is not reached: the
    /// page that calls, and a page that called into it. In
    /// `Page::before_draw` no other page is reached: the pages are being
    /// drawn. `call` then does not run.
    ///
    /// Returns false when `call` did not run: no such page is alive, or
    /// its function is running.
    pub fn with_page<P: 'static>(&mut self, call: impl FnOnce(&mut P, &mut Host<'_, A>)) -> bool {
        let Some(id) = self.others.page_of_type(TypeId::of::<P>()) else { return false };
        self.call_other_page(id, call)
    }

    /// Calls `call` now with every live page whose struct is a `P`, in any
    /// window, shown or not.
    ///
    /// Needed where a program has one such page a window: `with_page` reaches
    /// one of them.
    ///
    /// WARNING: as `with_page`: a page whose function is running is not
    /// reached, and none in `Page::before_draw`.
    ///
    /// Returns how many it called.
    pub fn with_every_page<P: 'static>(&mut self, mut call: impl FnMut(&mut P, &mut Host<'_, A>)) -> usize {
        let mut called: usize = 0;
        for index in 0..self.others.objects.len() {
            if self.others.is_of_type(index, TypeId::of::<P>()) && self.call_other_page(PageId::from_index(index), &mut call) {
                called += 1;
            }
        }
        called
    }

    /// Calls `call` now with the page whose panes the person just let go
    /// over a Dock of this page (`on:pane_from_outside=`), and with those
    /// panes as that page knows them, in the order of their tabs: a row of
    /// a `repeat` by its key, a pane its file writes by itself by its node
    /// (`gogo_ui::dock::OutsidePane`).
    ///
    /// Needed in the handler of that event: only the page the panes are of
    /// knows what they show. It takes a row out of its own list, and hides
    /// a pane its file writes. This page then makes its panes for them and
    /// puts them where the mark was (`PageUi::land_panes_from_outside`).
    ///
    /// WARNING: as `with_page`: a page whose function is running is not
    /// reached.
    ///
    /// Returns false when `call` did not run: no pane from outside waits
    /// (this is not that handler), or that page's struct is no `P`.
    pub fn with_page_of_outside_panes<P: 'static>(&mut self, call: impl FnOnce(&mut P, &mut Host<'_, A>, &[gogo_ui::dock::OutsidePane])) -> bool {
        let Some((from, panes)) = self.nav.panes_from_outside.as_deref().cloned() else { return false };
        self.call_other_page(from, |page: &mut P, host: &mut Host<'_, A>| call(page, host, &panes))
    }

    /// What the person just let go over a Dock of this page, or outside every
    /// window (`on:pane_from_outside=`), as the page it is of knows it.
    ///
    /// Needed in the handler of that event for a row of this same page, which
    /// its own list let go of (`drag_as_pane`): `with_page_of_outside_panes`
    /// reaches another page only.
    ///
    /// Returns nothing in any other handler.
    pub fn panes_from_outside(&self) -> Vec<gogo_ui::dock::OutsidePane> {
        self.nav.panes_from_outside.as_deref().map(|(_, panes)| panes.clone()).unwrap_or_default()
    }

    /// Has the person go on dragging what they just dragged out of a list or a
    /// strip, as a pane: `label` follows the pointer, and each `Dock` under it
    /// whose line says `on:pane_from_outside=` shows where the pane lands. Let go there, that Dock's page hears the event and opens
    /// what `pane` names in this page: this page itself
    /// (`panes_from_outside`), or another one (`with_page_of_outside_panes`).
    /// Let go outside every window, this page or the nearest one around it
    /// with such a Dock hears it, when its line also says
    /// `can_drag_pane_to_new_window=true`: the pane gets a window of its own.
    /// On Windows that window goes along with the pointer before, with the
    /// label in its title bar. Esc ends the drag. Letting go does nothing where no Dock takes the
    /// pane, and over what it came from: the list, or all of the list's page
    /// where the Dock is another page's.
    ///
    /// Needed by a list of files or a project's tree: a person drags a row to
    /// where they want it open, and only this page knows what the row is.
    ///
    /// ```text
    /// Handler::RowDraggedOut(key, _) => {
    ///     let label = DragLabel { name: "main.rs", icon: Some(icons::RUST), hint: "Esc to cancel" };
    ///     host.drag_as_pane(key, label);
    /// }
    /// ```
    ///
    /// WARNING: call in the handler of `on:drag_out=`, while the pointer is
    /// down.
    ///
    /// Returns false, with nothing dragged, anywhere else.
    pub fn drag_as_pane(&mut self, pane: impl Into<gogo_ui::dock::OutsidePane>, label: gogo_ui::DragLabel<'_>) -> bool {
        if self.nav.is_dragged_out {
            self.nav.pane_drag = Some(Box::new(crate::program::AskedPaneDrag { page: self.device.page, pane: pane.into(), name: label.name.to_string(), icon: label.icon, hint: label.hint.to_string() }));
        }
        self.nav.is_dragged_out
    }

    /// Gives the keyboard to `node` of this page, as a tap on it does: a
    /// text field's caret lands at the end of its text, and every other
    /// page of its window lets go of the keyboard.
    ///
    /// Needed when a page shows a field to type in at once, with no tap:
    /// a find bar Ctrl+F opens, a box Ctrl+P opens. Keys go to the topmost
    /// page that holds the keyboard, and a page this one holds may hold it
    /// too.
    ///
    /// Gotcha: a box hidden or gone at the last layout does not take it.
    /// A page that has just shown the box gives it the keyboard after the
    /// next layout (`Page::after_layout`). A field of another page that
    /// lets go is not heard (its `on:change`), nor this page's own.
    pub fn focus(&mut self, node: impl gogo_ui::NodeName) {
        self.take_focus_from_other_pages();
        let _ = self.ui.focus(node);
    }

    /// Takes the keyboard from the control that has it, in whichever page of
    /// this page's window: no control hears the next key, and a shortcut goes to
    /// the page drawn on top (`Page::shortcut`).
    ///
    /// Needed when a person goes to a page with nothing to type in, such as a
    /// picture: the field they come from, in another page, would go on taking
    /// their keys.
    ///
    /// Gotcha: as with `focus`, a field that lets go is not heard (its
    /// `on:change`).
    pub fn unfocus(&mut self) {
        self.take_focus_from_other_pages();
        let _ = self.ui.input.focus_on(&self.ui.page, &mut self.ui.runtime, self.ui.kept.frame(), None);
    }

    /// Every other page of this page's window lets go of the keyboard.
    fn take_focus_from_other_pages(&mut self) {
        // The pages of this page's window: each window has a keyboard focus
        // of its own, which a field of another window leaves as it is.
        let facts: &crate::device_facts::ProgramFacts = self.device.facts;
        let own: PageId = self.device.page;
        let is_in_own_window = |index: usize| facts.has_one_window() || facts.window_id_of(PageId::from_index(index)) == facts.window_id_of(own);
        let first_after: usize = self.others.before.len() + 1;
        let before = self.others.before.iter_mut().enumerate();
        let after = self.others.after.iter_mut().enumerate().map(|(place, other)| (first_after + place, other));
        for (index, other) in before.chain(after) {
            let Some(other) = other else { continue };
            if other.input.focused().is_some() && is_in_own_window(index) {
                let _ = other.input.focus_on(&other.page, &mut other.runtime, other.kept.frame(), None);
            }
        }
        // The pages that called into this one are in no slot above.
        self.nav.is_keyboard_taken = true;
    }

    /// Whether the keyboard is in this page, or in a page it holds, however
    /// deep: a control of one of them hears the next key.
    ///
    /// Needed by a page that shows beside others and hears a shortcut that no
    /// page with the keyboard took (`Page::shortcut`): whether the person is in
    /// this one, or in none of them yet.
    ///
    /// Gotcha: a page that called into this one is not asked.
    pub fn has_keyboard(&self) -> bool {
        let own: PageId = self.device.page;
        let is_in_this_page = |index: usize| {
            let mut at: Option<PageId> = Some(PageId::from_index(index));
            while let Some(page) = at.filter(|page| *page != own) {
                at = self.others.parent_of.get(page.index()).copied().flatten().map(|(parent, _)| parent);
            }
            at.is_some()
        };
        let first_after: usize = self.others.before.len() + 1;
        let before = self.others.before.iter().enumerate();
        let after = self.others.after.iter().enumerate().map(|(place, other)| (first_after + place, other));
        self.ui.input.focused().is_some() || before.chain(after).any(|(index, other)| other.as_ref().is_some_and(|other| other.input.focused().is_some()) && is_in_this_page(index))
    }

    /// The letter of the text code wrote on the Document `node` that shows at
    /// `at`, a point of the window, as last laid out: its place in that text.
    ///
    /// Needed by a page that does something with the word under the mouse
    /// (`host.device.mouse_at()`) with nothing pressed.
    ///
    /// Returns `None` for a point beside the letters.
    pub fn letter_at(&self, node: impl gogo_ui::NodeName, at: gogo_ui::PointEpx) -> Option<gogo_ui::SourceByte> {
        let ui: &PageUi = self.ui;
        let measure = gogo_text::EpxMeasure { engine: self.fonts.text, px_per_epx: ui.laid_out_px_per_epx(), font: None, images: self.assets.images.sizes() };
        ui.runtime.letter_at(&ui.page, ui.kept.rects(), node, at, &measure)
    }

    /// Where a caret at `place` of the text of the Document `node`, which is
    /// typed in, shows in the page, as last laid out: as high as its row.
    ///
    /// Needed by a page that shows a box under a word of the text: the words
    /// that fit there.
    ///
    /// Returns `None` while that is scrolled out of view.
    pub fn place_box(&self, node: impl gogo_ui::NodeName, place: gogo_ui::SourceByte) -> Option<gogo_ui::RectEpx> {
        let ui: &PageUi = self.ui;
        let measure = gogo_text::EpxMeasure { engine: self.fonts.text, px_per_epx: ui.laid_out_px_per_epx(), font: None, images: self.assets.images.sizes() };
        ui.runtime.place_box(&ui.page, ui.kept.rects(), node, place, &measure)
    }

    /// Box `node` of this page, for a page that takes a child page out of it
    /// (`Nav::move_child_page_here`).
    pub fn child_page_box_id(&self, node: impl gogo_ui::NodeName) -> ChildPageBoxId {
        ChildPageBoxId { page: self.others.own, node: node.node() }
    }

    /// Calls `call` now with child page in box `node` of this page, when
    /// its struct is a `P`. Allocates nothing.
    ///
    /// Needed for a parent page to write into its child page, every
    /// frame when it wants: a board that hands its side panel the score.
    ///
    /// Returns false when `call` did not run: the box holds no child
    /// page, one that is not a `P`, or one whose function is running.
    pub fn with_child_page<P: 'static>(&mut self, node: impl gogo_ui::NodeName, call: impl FnOnce(&mut P, &mut Host<'_, A>)) -> bool {
        let Some(id) = self.others.child_at(self.others.own, node.node()) else { return false };
        self.call_other_page(id, call)
    }

    /// Calls `call` now with the page that shows this page in one of its
    /// boxes, when its struct is a `P`. Allocates nothing.
    ///
    /// Needed by a page in a box that a `repeat` makes (an open file in a
    /// pane, a page a tab): such a box wires no signal (`Host::emit`). And
    /// `with_page` reaches one page of a type, which may be another one
    /// than the page this one is in. A box the file writes by itself wires
    /// a signal, and this page then names no other.
    ///
    /// Returns false when `call` did not run: this page is in no page's
    /// box, its parent page is not a `P`, or that page's function is
    /// running.
    pub fn with_parent_page<P: 'static>(&mut self, call: impl FnOnce(&mut P, &mut Host<'_, A>)) -> bool {
        let Some((id, _)) = self.others.parent_of.get(self.others.own.index()).copied().flatten() else { return false };
        self.call_other_page(id, call)
    }

    /// Calls `call` now with the program's backdrop page
    /// (`Nav::set_backdrop`), when its struct is a `P`. Allocates
    /// nothing.
    ///
    /// Needed apart from `with_page`: a program may show the type of
    /// its backdrop page a second time (a child page with another
    /// picture), and `with_page` reaches one page of a type, by where
    /// the pages sit.
    ///
    /// Returns false when `call` did not run: the program has no
    /// backdrop page, one that is not a `P`, or one whose function is
    /// running.
    pub fn with_backdrop<P: 'static>(&mut self, call: impl FnOnce(&mut P, &mut Host<'_, A>)) -> bool {
        let Some(id) = self.others.backdrop else { return false };
        self.call_other_page(id, call)
    }

    /// Tells the page that shows this page that `signal` happened: one
    /// of this page's `Signal` enum (`ui::<file>::Signal`, from the
    /// `signal` lines of its `page` block). That page's `handle` gets the
    /// handler its file wires the signal to, once the running function
    /// returns and before pages are laid out. Allocates nothing. Any
    /// function of this page raises one, its `loaded` too: a child page
    /// tells its parent page there that it is made.
    ///
    /// Needed so a page says what the user did on it without naming the
    /// page that shows it: the same page sits in any page.
    ///
    /// Who gets it:
    /// - A child page's signal: its parent page, by the `ChildPage` line
    ///   of the box it is in (`on:start_pressed=StartPressed`).
    /// - The backdrop page's signal: the page on top of the backdrop, by
    ///   its `backdrop` line (`backdrop page="board_page.gogo",
    ///   on:tapped=BoardTapped`). Close it, and the page under it gets
    ///   the signal at once, even while the closed page is still sliding
    ///   away. A page under the page on top never gets it.
    ///
    /// A signal goes nowhere when this page is neither, or the page that
    /// would get it wires no handler to it.
    pub fn emit<S: 'static>(&mut self, signal: S) {
        let own: PageId = self.others.own;
        let (hearer, node, is_backdrop): (PageId, NodeId, bool) = match self.others.parent_of.get(own.index()).copied().flatten() {
            Some((parent, node)) => (parent, node, false),
            None if self.others.backdrop == Some(own) => {
                let Some((on_top, root)) = self.others.backdrop_hearer else { return };
                (on_top, root, true)
            }
            None => return,
        };
        let Some(signals) = self.others.signals_to_hear.get_mut(hearer.index()).and_then(|slot| slot.as_mut()) else { return };
        let keep: fn(&mut dyn Any, NodeId, &dyn Any) -> bool = if is_backdrop { signals.keep_backdrop_signal } else { signals.keep_child_page_signal };
        if keep(signals.kept.as_mut(), node, &signal) {
            signals.has_kept = true;
            self.nav.has_signals_to_hear = true;
        }
    }

    /// Calls `call` with page `id`, whose struct is a `P`, and what that
    /// page gets with every call (`call_live_page`).
    ///
    /// Returns false when `call` did not run.
    fn call_other_page<P: 'static>(&mut self, id: PageId, call: impl FnOnce(&mut P, &mut Host<'_, A>)) -> bool {
        #[cfg(feature = "live")]
        return crate::live::call_other_page(self, id, call);
        #[cfg(not(feature = "live"))]
        self.call_other_object(id, call_as(call))
    }

    /// `call_other_page` for a page whose type `call` finds out itself. `call`
    /// returns whether it is the one it is for.
    pub(crate) fn call_other_object(&mut self, id: PageId, call: impl FnOnce(&mut dyn PageObject<A>, &mut Host<'_, A>) -> bool) -> bool {
        let own: PageId = self.others.own;
        let was_keyboard_taken: bool = std::mem::take(&mut self.nav.is_keyboard_taken);
        let did_run: bool = call_live_page(&mut *self.app, &mut *self.nav, &mut self.fonts, &mut *self.platform.asks, &mut *self.sound.asks, &mut *self.files.asks, &mut *self.updates.state, &mut self.assets, self.device, &mut self.language, &mut self.others, id, Some(own), call);
        if self.nav.is_keyboard_taken && self.ui.input.focused().is_some() {
            let _ = self.ui.input.focus_on(&self.ui.page, &mut self.ui.runtime, self.ui.kept.frame(), None);
        }
        self.nav.is_keyboard_taken |= was_keyboard_taken;
        did_run
    }
}

/// `call` for a page of any type: it runs when the page's struct is a `P`.
///
/// Returns whether it ran.
#[inline]
pub(crate) fn call_as<A: 'static, P: 'static>(call: impl FnOnce(&mut P, &mut Host<'_, A>)) -> impl FnOnce(&mut dyn PageObject<A>, &mut Host<'_, A>) -> bool {
    move |object, host| match object.page_mut().downcast_mut::<P>() {
        Some(page) => {
            call(page, host);
            true
        }
        None => false,
    }
}

/// Calls `call` with live page `id`, and what that page gets with every
/// call, built from what the running function has: a page's
/// (`Host::with_page`), or program's state's (`AppHost::with_page`).
/// `caller_after`: page whose function runs on after the call; `None` for
/// program's state.
///
/// Page's `PageUi` is taken out of its slot for the call, and its
/// struct out of `objects`: `call` reaches neither a second time.
///
/// Returns what `call` did: false when the page is not of the type it is
/// for. False too when no such page is free to call.
#[allow(clippy::too_many_arguments)]
#[inline]
pub(crate) fn call_live_page<A: 'static>(
    app: &mut A,
    nav: &mut Nav<A>,
    fonts: &mut Fonts<'_>,
    asks: &mut PlatformAsks,
    sound_asks: &mut SoundAsks,
    files_asks: &mut FilesAsks,
    updates: &mut UpdatesState,
    assets: &mut Assets<'_>,
    device: DeviceRef<'_>,
    language: &mut Language<'_>,
    others: &mut OtherLivePages<'_, A>,
    id: PageId,
    caller_after: Option<PageId>,
    call: impl FnOnce(&mut dyn PageObject<A>, &mut Host<'_, A>) -> bool,
) -> bool {
    let Some(mut object) = others.objects.get_mut(id.index()).and_then(|slot| slot.take()) else { return false };
    let Some(mut ui) = others.slot(id).and_then(|slot| slot.take()) else {
        others.objects[id.index()] = Some(object);
        return false;
    };
    nav.caller = Some(id);
    let mut host: Host<'_, A> = Host {
        app: &mut *app,
        ui: &mut ui,
        nav: &mut *nav,
        fonts: Fonts { text: fonts.text, scripts: &mut *fonts.scripts },
        platform: Platform { asks: &mut *asks, caller: id },
        sound: Sound { asks: &mut *sound_asks },
        files: Files { asks: &mut *files_asks, caller: id },
        updates: Updates { state: &mut *updates },
        assets: Assets { images: assets.images, asks: &mut *assets.asks, asker: Some(id) },
        // The called page reads its own window, which may be another than the
        // calling page's.
        device: DeviceRef { facts: device.facts, page: id },
        language: Language { pick: &mut *language.pick },
        others: OtherLivePages {
            objects: &mut *others.objects,
            before: &mut *others.before,
            after: &mut *others.after,
            split_at: others.split_at,
            own: id,
            parent_of: others.parent_of,
            is_asleep: others.is_asleep,
            is_passed: others.is_passed,
            back_stack: others.back_stack,
            signals_to_hear: &mut *others.signals_to_hear,
            backdrop: others.backdrop,
            backdrop_hearer: others.backdrop_hearer,
        },
    };
    // A panic in live code goes on once the page is back in its place: the
    // program runs on.
    #[cfg(feature = "live")]
    let outcome: std::thread::Result<bool> = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| call(object.as_mut(), &mut host)));
    #[cfg(not(feature = "live"))]
    let did_run: bool = call(object.as_mut(), &mut host);
    nav.caller = caller_after;
    *others.slot(id).expect("slot the page was taken from") = Some(ui);
    others.objects[id.index()] = Some(object);
    #[cfg(feature = "live")]
    let did_run: bool = outcome.unwrap_or_else(|panic| std::panic::resume_unwind(panic));
    // What `call` wrote into that page is laid out in this frame, also
    // after pages were laid out (`Program::tell_pages_laid_out`).
    nav.did_page_call_another |= did_run;
    did_run
}

/// Program's fonts as a page reaches them: `host.fonts`.
///
/// Needed for a font no page's file names: one the user picks from a
/// list, one a game adds for a single screen. Page adds it where it
/// picks it, and a text that names its key shows in it in that frame.
///
/// One set for the whole program: a face one page adds, every page can
/// name. A face stays until the program ends.
pub struct Fonts<'a> {
    /// Program's text engine. Each call here borrows it and gives it
    /// back before it returns: layout and `PageGpu::draw_to_texture`
    /// borrow it too.
    pub(crate) text: &'a RefCell<TextEngine>,
    /// Scripts that have a font in that engine.
    pub(crate) scripts: &'a mut ScriptFonts,
}

impl Fonts<'_> {
    /// Key of the face `key` names: a font of a page's file (`font=`),
    /// or one added here. A style ending of `key` (bold, italic) is
    /// kept.
    ///
    /// Needed to write a font this code did not add on a node
    /// (`PageUi::set_font`), and to ask before reading a font's file
    /// again.
    ///
    /// Returns `None` when no face is under `key`.
    pub fn face_key(&self, key: &str) -> Option<FontKey> {
        self.text.borrow().face_key(key)
    }

    /// Adds a face under `key` from `bytes`, a TTF or OTF file. A key
    /// that names a face already keeps that face.
    ///
    /// Needed for a font that is in no page's file: text shows in it
    /// once a node is written the key this call returns
    /// (`PageUi::set_font`).
    ///
    /// WARNING: parses the file now. Add a font when it is first
    /// needed, not every font at start: 28 font files took about a
    /// second on a phone.
    ///
    /// Bytes are a `Vec<u8>` (a file read; it moves in) or a
    /// `&'static [u8]` (`include_bytes!`; it stays where it is). Neither
    /// is copied.
    ///
    /// Returns the face's key, or `None` when `bytes` hold no face.
    pub fn add_face(&mut self, key: &str, bytes: impl Into<Cow<'static, [u8]>>) -> Option<FontKey> {
        self.text.borrow_mut().add_face(key, bytes)
    }

    /// Adds a face under `key` from `family`, a font family of the
    /// device (one of `system_families`): its regular member when it
    /// has one. A key that names a face already keeps that face.
    ///
    /// Returns the face's key, or `None` for a family the device does
    /// not have, and for every family before `load_system_fonts` ran.
    pub fn add_system_face(&mut self, key: &str, family: &str) -> Option<FontKey> {
        self.text.borrow_mut().add_system_face(key, family)
    }

    /// Reads the device's fonts, once: a second call reads nothing.
    ///
    /// Needed for a list of the device's fonts (`system_families`), and
    /// for letters no page font has: they are then looked up in the
    /// device's fonts in place of drawing as boxes.
    ///
    /// WARNING: hundreds of milliseconds on a phone. Call it when such
    /// a list first opens, never at start.
    ///
    /// Returns count of families found.
    pub fn load_system_fonts(&mut self) -> usize {
        self.text.borrow_mut().load_system_fonts()
    }

    /// Loads the font the script of language `id` needs (`ar`, `ja`,
    /// `zh-Hant`), once per script. A language the page fonts cover
    /// loads nothing.
    ///
    /// Needed by a page that writes a language other than the one pages
    /// show: a list of languages names each in its own script (日本語,
    /// عربي). The language pages show needs no call: the engine loads its
    /// font at the switch (`Language::set`).
    ///
    /// Call before the texts that need the font are laid out, so their
    /// first layout has the letters: in page's `loaded`.
    ///
    /// `may_scan`: whether a script with no known font file may read
    /// every font of the device (hundreds of ms on a phone). On false
    /// such a script shows boxes.
    ///
    /// Returns what was loaded (`script_fonts::ScriptFont`).
    pub fn load_script_font(&mut self, id: &str, may_scan: bool) -> ScriptFont {
        self.scripts.load(&mut self.text.borrow_mut(), id, may_scan)
    }

    /// Names of the device's font families, sorted, each once: what
    /// `load_system_fonts` found. Empty before it ran.
    ///
    /// WARNING: allocates the list at every call. Ask when a font list
    /// is built, not every frame.
    pub fn system_families(&self) -> Vec<String> {
        self.text.borrow().system_families().to_vec()
    }
}

/// The GPU as a page gets it in `Page::before_draw`: device and queue
/// for page's own textures, and what draws nodes into a texture
/// (`PageUi::draw_to_texture`, `PageGpu::draw_to_texture`).
///
/// Needed as a type made for that one call: drawing nodes takes the
/// renderer the screen is drawn with, its letters and the program's
/// language, and a page names none of them. Who looks for "draw my
/// page into a texture" finds a function that takes this, and this
/// only in `before_draw`.
#[cfg(feature = "gpu")]
pub struct PageGpu<'a> {
    pub device: &'a wgpu::Device,
    pub queue: &'a wgpu::Queue,
    pub(crate) renderer: &'a mut gogo_wgpu::UiRenderer,
    pub(crate) assets: &'a UiAssets,
    /// Every live page but the one being called.
    pub(crate) others: OtherPages<'a>,
    /// Every page kept off screen (`Nav::keep_off_screen`).
    pub(crate) kept: &'a [KeptOffScreen],
}

/// The GPU as a page gets it in `Page::before_draw`. Without cargo
/// feature `gpu` nothing makes one: page code still compiles, and
/// `before_draw` is never called.
#[cfg(not(feature = "gpu"))]
pub struct PageGpu<'a>(std::marker::PhantomData<&'a ()>);

#[cfg(feature = "gpu")]
impl PageGpu<'_> {
    /// Draws `node` of `page`, a page kept off screen
    /// (`Nav::keep_off_screen`), and everything inside it to a new
    /// texture, as that page's last layout has them. The walk and the
    /// renderer are the screen's. `place.px_per_epx` is texture pixels
    /// per epx of that page: its layout is in whole epx.
    ///
    /// Needed for a picture made of nodes no screen shows, at a size the
    /// screen does not have: art of a collage at the size of the saved
    /// file.
    ///
    /// WARNING: each call makes a texture, a pass and a submit. For a
    /// change (a new size, a new text), not for every frame.
    ///
    /// Returns a tile with colors multiplied by alpha, transparent where
    /// nothing was drawn. `None` when `page` was freed with the page
    /// that kept it, or has had no frame yet: it was kept in this frame.
    #[inline]
    pub fn draw_to_texture(&mut self, page: OffScreenPage, node: impl gogo_ui::NodeName, place: TexturePlacement) -> Option<gogo_wgpu::Tex_Tile_Premul_Srgb_4xU8_RGBA> {
        self.draw_to_texture_by_id(page, node.node(), place)
    }

    /// What `draw_to_texture` does, by the id of the node.
    fn draw_to_texture_by_id(&mut self, page: OffScreenPage, node: NodeId, place: TexturePlacement) -> Option<gogo_wgpu::Tex_Tile_Premul_Srgb_4xU8_RGBA> {
        let page_ui: &PageUi = off_screen_ui_among(self.kept, &self.others, page)?;
        Some(page_ui.draw_to_texture_with_by_id(self.renderer, self.device, self.queue, self.assets, node, place))
    }

    /// `page`, a page kept off screen, as its last layout has it, to
    /// read: where its nodes sit, what its texts say.
    ///
    /// Needed to draw one node of it whole: the node's rectangle gives
    /// `TexturePlacement` its origin and its size.
    ///
    /// Returns `None` where `draw_to_texture` does.
    pub fn off_screen_ui(&self, page: OffScreenPage) -> Option<&PageUi> {
        off_screen_ui_among(self.kept, &self.others, page)
    }
}

/// Page kept off screen under `page`, when it is among `others` and was
/// laid out.
///
/// Needed apart from `PageGpu`: what it returns is borrowed from the
/// pages alone, so the `PageGpu`'s renderer stays free for the draw.
#[cfg(feature = "gpu")]
fn off_screen_ui_among<'a>(kept: &[KeptOffScreen], others: &OtherPages<'a>, page: OffScreenPage) -> Option<&'a PageUi> {
    let kept: &KeptOffScreen = kept.iter().find(|kept| kept.handle == page)?;
    others.get(kept.page).filter(|page_ui| page_ui.kept.is_laid_out())
}

/// A page kept off screen, as `Nav::keep_off_screen` named it for the
/// page that keeps it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct OffScreenPage(pub(crate) u32);

/// One page kept off screen.
#[derive(Clone, Copy, Debug)]
pub(crate) struct KeptOffScreen {
    pub(crate) handle: OffScreenPage,
    pub(crate) page: PageId,
    /// Page that keeps it: kept page lives and is laid out with it.
    pub(crate) keeper: PageId,
    /// Size it is laid out for.
    pub(crate) size: SizeEpx,
}

impl KeptOffScreen {
    /// Size the page is laid out for in pixels: one per epx.
    pub(crate) fn size_px(&self) -> WholeSizePx {
        WholeSizePx { w: self.size.w.round().0 as u32, h: self.size.h.round().0 as u32 }.at_least_one()
    }
}

/// One screen of a program: `.gogo` file plus struct that writes into it
/// and answers its events.
///
/// `A`: program-wide state (`Host::app`). Program whose pages share
/// nothing leaves it out: `impl Page for HomePage`.
///
/// Cached page: write [`CachedPage`] in place of this trait.
/// Which way a page moves: the two pairs of slots of a
/// `page_transition`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PageDirection {
    /// As when a page opens: `forward_exit`, `forward_enter`.
    Forward,
    /// As when the person goes back: `back_exit`, `back_enter`.
    Back,
}

impl PageDirection {
    /// The exit slot and the enter slot of this way.
    pub(crate) fn slots(self) -> (gogo_ui::page::PageSlot, gogo_ui::page::PageSlot) {
        match self {
            PageDirection::Forward => (gogo_ui::page::PageSlot::ForwardExit, gogo_ui::page::PageSlot::ForwardEnter),
            PageDirection::Back => (gogo_ui::page::PageSlot::BackExit, gogo_ui::page::PageSlot::BackEnter),
        }
    }
}

pub trait Page<A = ()>: Sized + 'static {
    /// Page's compiled file: `&ui::<file>::PAGE`.
    const PAGE: &'static BuiltPage;
    /// Handler names of page's file: `ui::<file>::Handler`.
    ///
    /// For a file with a `Surface draw=gpu`, page implements
    /// `ui::<file>::SurfaceChanges` too, which says when what its code draws
    /// there changed (`SurfacesOf`). Left out, page does not compile.
    type Handler: HandlerName + SurfacesOf<Self, A> + 'static;
    /// `PageKind::Overlay` for page that lets page under it show.
    ///
    /// Needed because engine stops drawing pages under a fullscreen
    /// page: under a see-through page that leaves a hole. Debug build
    /// checks this line against page's picture (`Program::frame`).
    const KIND: PageKind = PageKind::Fullscreen;
    /// False for page that lets a touch on none of its nodes go on: to
    /// page drawn under it, else to the host (`Program::touch_finger`
    /// returns false).
    ///
    /// Needed for page over a painting or a world that another page or
    /// the host draws: the fingers no button took go on to it. Any other
    /// page keeps a tap beside its buttons to itself.
    const TAKES_EVERY_TOUCH: bool = true;
    /// True for page that should open with no slow frame: while page is
    /// alive and not drawn, and nothing moves, engine shapes its texts,
    /// draws their letters and loads its pictures, a piece at a time.
    ///
    /// Needed for page made ahead of its first showing
    /// (`Nav::preload_if_cache_enabled`, a child page set in a box that
    /// is `visibility=space_only`): made ahead, page is laid out, but
    /// its text and pictures are first asked for when it is drawn.
    ///
    /// What page's code writes when it shows (`show`) is not on page
    /// while it waits: that text is shaped in the open's frame.
    ///
    /// Costs memory of page's pictures and letters while nobody sees
    /// them. Runs in a loop that waits for the user (a phone's and a
    /// PC's), before `App::idle_work`'s pieces
    /// (`Program::warm_piece`). A page that is not marked is never
    /// warmed.
    ///
    /// WARNING: makes no page ahead. Page made at its open is drawn
    /// at once: nothing of it is warmed.
    const HINT_PRELOAD: bool = false;
    /// Writes program's data into page: texts, rows, selection.
    ///
    /// Called each time page comes into view: on open, and when page above
    /// it left. Page with nothing to write leaves it out.
    fn show(&mut self, host: &mut Host<'_, A>) {
        let _ = host;
    }

    /// Called when a page opens over this one, see-through or not. This
    /// page hears `show` when that page has left. A page that
    /// `Nav::replace` puts over it in place of another is no new call:
    /// this page is still covered.
    ///
    /// Field that holds the caret lets go of it first, as on a tap beside
    /// it: page hears its `change` before this call when its text changed
    /// since field took the caret. Page comes back with no caret.
    ///
    /// Needed for what belongs to this page alone and must not show
    /// under a page over it: a main screen's bars, its ad banner.
    ///
    /// Its child pages hear it too, as they hear `show`.
    fn covered(&mut self, host: &mut Host<'_, A>) {
        let _ = host;
    }

    /// The page's generated `Widgets` (`ui::<file>::Widgets`), which the
    /// page keeps as a field: `Some(&mut self.widgets)`. Leave it out when
    /// the page's file places no widget with code.
    ///
    /// Needed so the engine hands each event on an instance of a widget
    /// with code to that widget's code first, then its signals to
    /// `handle` as variants of the page's `Handler`, in the same call; and
    /// calls the widgets' `loaded`, `frame` and `after_layout` before the
    /// page's own.
    ///
    /// WARNING: a page whose file places a widget with code and that
    /// returns `None` here stops the program when it is made: its widgets
    /// would look right and do nothing.
    fn widgets(&mut self) -> Option<&mut dyn WidgetSet<Self::Handler>> {
        None
    }

    /// False while page takes no user action: no event reaches its
    /// widgets' code or `handle`.
    ///
    /// Needed for page busy over several frames (a save being drawn): a
    /// widget's code hears an event before `handle` could drop it, so a
    /// "cancel" would still hide its prompt.
    ///
    /// Touch is still page's (`TAKES_EVERY_TOUCH`), and file's own looks
    /// still show (a held button). Back key is no event: `back` decides.
    fn takes_input(&self) -> bool {
        true
    }

    /// Says what one user action means.
    fn handle(&mut self, host: &mut Host<'_, A>, event: PageEvent<Self::Handler>);

    /// Page's heavy work. Called once, when page is made.
    ///
    /// Needed because `show` runs on every return to page: costly writes
    /// (long list) go here.
    fn loaded(&mut self, host: &mut Host<'_, A>) {
        let _ = host;
    }

    /// Called once a frame while page is drawn, before pages are laid
    /// out. `dt_sec`: seconds since last frame.
    ///
    /// Needed for what changes with time and not with a touch: a toast
    /// that goes away, a progress bar.
    ///
    /// A layout read here (`PageUi::layout`) is of the frame before, and
    /// there is none in page's first frame: `after_layout` gets this
    /// frame's.
    ///
    /// Page animations move after this call: one that ends in this frame
    /// is in `Runtime::take_finished` next frame. The end of an
    /// arrangement's flip is heard in its own frame, with
    /// `on:arrangement_settled=` in page's file.
    ///
    /// Page that needs the next frame too says so in `needs_frames`.
    fn frame(&mut self, host: &mut Host<'_, A>, dt_sec: f32) {
        let _ = (host, dt_sec);
    }

    /// Asked at a frame's end, after every page's `frame`, once nothing
    /// else keeps frames coming: does page need more frames with nobody
    /// touching the screen? A program whose state and pages all answer
    /// false, with nothing moving, draws no frame until next touch.
    /// Asked of each page whose `frame` runs.
    ///
    /// Needed apart from `frame` because pages after this one run later
    /// in the frame: work one of them starts for this page (through
    /// `Host::with_page`, a signal) would be missed by an answer given
    /// in `frame`, and its result would show only at next touch.
    ///
    /// WARNING: may be called every frame. Reads page and `app`, does no
    /// work.
    ///
    /// Returns true to keep frames coming.
    fn needs_frames(&self, app: &A) -> bool {
        let _ = app;
        false
    }

    /// Called after page was laid out, while page is drawn. `layout`:
    /// where each of its nodes sits in this frame (`Layout::rect`).
    ///
    /// Needed for what page places from a rectangle of its own layout:
    /// a picture fitted into the room its file leaves it, a bar seated
    /// over a node. In `frame` that rectangle is of the frame before,
    /// and page's first `frame` has none.
    ///
    /// Not called in a frame that did not lay page out: nothing of it
    /// changed. Page laid out while it was not drawn (cached, under a
    /// fullscreen page) is called in first frame it is drawn again.
    /// Called too in a frame that laid out a child page of page that page
    /// asked to hear of (`PageUi::hear_layouts_of`), or that explains a
    /// box (`PageUi::explain_size_of`): its `size_story` is new.
    ///
    /// What page writes here is laid out once more before the draw, and
    /// that layout makes no second call. A child page of this
    /// page is laid out again too, in that node's new rectangle, before
    /// its own call; so is the backdrop page, when this page's file
    /// names the box it shows in (`backdrop in=`) and that box moved.
    ///
    /// WARNING: page that writes here at every call is laid out twice
    /// in every frame that lays it out. Write only what changed.
    fn after_layout(&mut self, host: &mut Host<'_, A>, layout: &Layout<'_>) {
        let _ = (host, layout);
    }

    /// Called once page is on screen, in place, with no page on its
    /// way: when its `forward_enter` ended (at once for page with
    /// none), and when page above it is off screen.
    ///
    /// Needed for what must wait for page to be in place: a native
    /// view (an ad banner) shown at open is on screen a moment before
    /// the page it belongs to.
    fn arrived(&mut self, host: &mut Host<'_, A>) {
        let _ = host;
    }

    /// Called once page is off screen: its `back_exit` ended, or page
    /// has none. Cached page is cached after this call, any other
    /// page is freed.
    ///
    /// Page with no `back_exit` hears it before page under it hears
    /// `show`. Field that holds the caret lets go of it when page starts
    /// to leave: page hears its `change` before `left` when its text
    /// changed since field took the caret.
    ///
    /// Needed as page's last call with `host`: what page took for
    /// itself in program's state goes back here. `Drop` has no `host`.
    fn left(&mut self, host: &mut Host<'_, A>) {
        let _ = host;
    }

    /// Called in the middle of a replay of page's transition
    /// (`Nav::replay_page_transition`): page has played its exit and is
    /// about to play its enter. No part of it shows.
    ///
    /// Needed by a page that changes what it shows as a whole, a photo
    /// to the next one: changed here, the old picture leaves and the
    /// new one comes.
    ///
    /// Called at once where the exit plays nothing: an empty slot, a
    /// page with no `page_transition`, page transitions off.
    fn out_for_replay(&mut self, host: &mut Host<'_, A>) {
        let _ = host;
    }

    /// Called when program's language changed (`Language::set`,
    /// `Program::set_language`), on every live page, also one that is
    /// not drawn.
    ///
    /// Needed for texts page's code wrote: texts of page's file
    /// (`text=/key`) switch by themselves, a text code put together ("2
    /// more") stays in the old language until code writes it again.
    ///
    /// Page's nodes have the new language when this runs, and
    /// `host.language.shown()` names it. A page made later has it from
    /// its `loaded`.
    fn language_changed(&mut self, host: &mut Host<'_, A>) {
        let _ = host;
    }

    /// Called when the screen changed: window's size, device turned,
    /// pixels per epx, screen's safe edges. On every live page, also
    /// one that is not drawn, before pages are laid out against new
    /// screen. Program's state hears it first (`App::screen_changed`).
    ///
    /// Needed for what page's code sized by the screen: a texture as
    /// big as the window, a threshold in pixels. What page's file
    /// sizes follows by itself.
    fn screen_changed(&mut self, host: &mut Host<'_, A>) {
        let _ = host;
    }

    /// Called when the window this page is in closes, on each of its live
    /// pages, before any of them hears `left`. Not for the program's first
    /// window, which closes with the program (`quitting`).
    ///
    /// Needed by a page whose window holds what must outlive it: this is
    /// the last call in which another window's page can take a page out of
    /// this one (`Nav::move_child_page_here`), as a window of tabs gives its
    /// tabs back.
    fn window_closing(&mut self, host: &mut Host<'_, A>) {
        let _ = host;
    }

    /// Called when the person lets go of a window the pointer held
    /// (`WindowOptions::held_at`) with the pointer over the window this
    /// page is in: on each page drawn there. `window`: the window let go,
    /// by the name a page opened it with. `at`: where the pointer is in
    /// this page's window.
    ///
    /// Needed by a page that takes what a window holds when the window is
    /// dropped on it, as a strip of tabs takes the tabs of a window
    /// dropped on it. The page asks for what follows: the pages it takes
    /// (`Nav::move_child_page_here`), the window to close
    /// (`Nav::close_window`).
    ///
    /// Gotcha: called wherever in the window the pointer is. A page that
    /// takes a drop on one part of it compares `at` with that part's
    /// rectangle. Windows only: no other system moves a held window.
    fn window_dropped_here(&mut self, host: &mut Host<'_, A>, window: &WindowName, at: gogo_ui::PointEpx) {
        let _ = (host, window, at);
    }

    /// Called while the system moves a window the pointer holds
    /// (`WindowOptions::held_at`): on each page drawn in the window the
    /// pointer is over, with `at` where the pointer is there; and with
    /// `None` once the pointer is over this window no more, or the window
    /// was let go. `window`: the held window, by the name a page opened it
    /// with.
    ///
    /// Needed by a page that takes a window dropped on it
    /// (`window_dropped_here`): it shows where the drop lands, as a line
    /// between two tabs (`PageUi::show_drop_line`), and takes that mark
    /// away at `None`.
    ///
    /// Gotcha: as `window_dropped_here`, called wherever in the window the
    /// pointer is. Windows only.
    ///
    /// Returns whether a drop at `at` lands here: the loop then makes the
    /// held window see-through, so the mark shows under it.
    fn window_held_here(&mut self, host: &mut Host<'_, A>, window: &WindowName, at: Option<gogo_ui::PointEpx>) -> bool {
        let _ = (host, window, at);
        false
    }

    /// Called when program goes to background (a phone), on every live
    /// page, BEFORE program's state (`App::paused`).
    ///
    /// Needed for what must not wait for a lift: no lift comes for a
    /// finger that is down now, and one still counted turns next
    /// finger's drag into a pinch. What page ends here (a stroke under
    /// that finger) or hands to state (`host.app`) is in state when
    /// state saves, right after.
    ///
    /// WARNING: OS may end program after this call, with no other.
    fn paused(&mut self, host: &mut Host<'_, A>) {
        let _ = host;
    }

    /// Called when program is in front again, after `paused`.
    fn resumed(&mut self, host: &mut Host<'_, A>) {
        let _ = host;
    }

    /// Asked when the person closes the window (a PC: its X, Alt+F4), on
    /// every live page, until one says no.
    ///
    /// Needed by a page whose work would be lost with the window: it shows
    /// its question and returns false, and the window stays. The page
    /// closes it with `Platform::close_window`, which asks nobody again.
    ///
    /// Not asked when the system itself ends: its end waits for no question.
    ///
    /// Returns true unless page writes it.
    fn may_close(&mut self, host: &mut Host<'_, A>) -> bool {
        let _ = host;
        true
    }

    /// Called when window is closing (a PC), on every live page, before
    /// program's state (`App::quitting`): last call page gets.
    fn quitting(&mut self, host: &mut Host<'_, A>) {
        let _ = host;
    }

    /// Called when window lost keyboard's focus (a PC), on every live
    /// page, before program's state (`App::focus_lost`).
    ///
    /// Needed for what a key held down keeps going: its release goes
    /// to another window.
    fn focus_lost(&mut self, host: &mut Host<'_, A>) {
        let _ = host;
    }

    /// Called when OS says memory is short while program is in front,
    /// on every live page: page frees what it can make again.
    ///
    /// Cached pages are freed by engine once every page heard this:
    /// a cached page frees here only what `Drop` would not.
    fn memory_low(&mut self, host: &mut Host<'_, A>) {
        let _ = host;
    }

    /// A key held with Ctrl or Alt (Ctrl+F, Alt+Left), or a function key
    /// (F12), offered before the control that has the keyboard: first to the
    /// page that has it, then to each page that holds that page, out to the
    /// first one; with the keyboard on no page, from the topmost page drawn,
    /// and from each layer (a toast) to the next under it.
    ///
    /// Needed so a page has shortcuts of its own while one of its controls
    /// or a page it holds has the keyboard: a press in a text gives the
    /// text the keyboard, and Ctrl+F there is the page's.
    ///
    /// A key that the page asked to hear first (`PageUi::hear_first`) comes
    /// here too, with nothing held, and to this page alone. So does every key,
    /// after `PageUi::hear_every_key_first`.
    ///
    /// Returns whether the page took the key: no other page hears it, and
    /// no control. Unless a page writes it, none does.
    fn shortcut(&mut self, host: &mut Host<'_, A>, key: gogo_ui::input::Key, mods: gogo_ui::input::Mods) -> bool {
        let _ = (host, key, mods);
        false
    }

    /// Answers back request: Android back key, Esc on PC, page's own
    /// `Nav::back`. A child page is asked while it, or a page it holds,
    /// has the keyboard, before the page on screen. A page opened in a box
    /// (`open_pages_inside=true`) is asked as the page on screen is, and
    /// leaves its box; the page the box is on is asked once none is open.
    ///
    /// Not asked when a Popup took the request: `back_closed_popup` is
    /// called in its place.
    ///
    /// Returns `Back::Leave` unless page writes it.
    fn back(&mut self, host: &mut Host<'_, A>) -> Back {
        let _ = host;
        Back::Leave
    }

    /// Called when a back request closed a Popup, in place of `back`: a
    /// Popup of this page, or of a child page of it.
    ///
    /// Needed for what a page does at every back request, whoever
    /// answers it: a hint "back works here" that goes away at first
    /// back. Every back request reaches page on screen once: here, or
    /// as `back`.
    ///
    /// Page cannot stop the close. Which Popup closed is not said: a
    /// Check that showed it raised its `on:change=` before this call
    /// (`handle`). Child page is not called: page on screen
    /// is.
    ///
    /// WARNING: page's own `Nav::back` goes the same road. With a Popup
    /// open it closes the Popup, this is called, and page stays.
    fn back_closed_popup(&mut self, host: &mut Host<'_, A>) {
        let _ = host;
    }

    /// The photo the user picked in the device's gallery or took with
    /// its camera, after this page asked (`host.platform.select_image()`,
    /// `host.platform.capture_camera()`). `None`: the user picked none, or
    /// the device could not give it.
    ///
    /// Needed so the page that asks is the page that hears the answer.
    /// The OS may end the program while its gallery is open: the page
    /// that comes back (`Restorable`) hears the answer here too, in the
    /// same way.
    ///
    /// WARNING: a page that asks and leaves this out stops a debug build
    /// when the answer comes: the answer would be lost.
    fn image_picked(&mut self, host: &mut Host<'_, A>, image: Option<PickedImage>) {
        let _ = (host, image);
        debug_assert!(false, "page `{}` asked for a photo (`host.platform`) and has no `Page::image_picked`: the answer is lost", std::any::type_name::<Self>());
    }

    /// How a save went, after this page asked
    /// (`host.platform.save_image(..)`): where the file is, or why it was
    /// not saved.
    ///
    /// Needed so the page that saves is the page that hears how it went.
    /// The OS may end the program while its picker of a place is open:
    /// the page that comes back (`Restorable`) hears the answer here too.
    ///
    /// WARNING: a page that asks and leaves this out stops a debug build
    /// when the answer comes: the answer would be lost.
    fn image_saved(&mut self, host: &mut Host<'_, A>, saved: Result<SavedImage, SaveFailure>) {
        let _ = (host, saved);
        debug_assert!(false, "page `{}` asked to save a picture (`host.platform`) and has no `Page::image_saved`: the answer is lost", std::any::type_name::<Self>());
    }

    /// Something changed in a folder this page asked to hear of
    /// (`host.files.watch(..)`). `changed`: each file and folder that was
    /// written, made, renamed (both its names) or deleted, once, in the
    /// order of their names, by the watched folder's path as the page
    /// gave it.
    ///
    /// The list names what to look at again on the disk, not what was
    /// done to it: a file in it may be gone by now. The watched folder
    /// itself in the list stands for all it holds. It comes once when the
    /// watch has begun, for what changed until then, and when the OS lost
    /// count, which it may when thousands of files change at once.
    ///
    /// Called on every live page that asked, shown or not.
    ///
    /// WARNING: a page that asks and leaves this out stops a debug build
    /// when something changes.
    fn files_changed(&mut self, host: &mut Host<'_, A>, changed: &[PathBuf]) {
        let _ = (host, changed);
        debug_assert!(false, "page `{}` asked to hear of a folder (`host.files`) and has no `Page::files_changed`", std::any::type_name::<Self>());
    }

    /// The folder the user picked in the device's dialog, after this
    /// page asked (`host.platform.pick_folder(..)`). `None`: the user
    /// closed the dialog without picking, or the device has no such
    /// dialog.
    ///
    /// Needed so the page that asks is the page that hears the answer,
    /// in a later frame: the window never waits on the dialog.
    ///
    /// WARNING: a page that asks and leaves this out stops a debug build
    /// when the answer comes: the answer would be lost.
    fn folder_picked(&mut self, host: &mut Host<'_, A>, folder: Option<PathBuf>) {
        let _ = (host, folder);
        debug_assert!(false, "page `{}` asked for a folder (`host.platform`) and has no `Page::folder_picked`: the answer is lost", std::any::type_name::<Self>());
    }

    /// The file the user picked in the device's dialog, after this page
    /// asked (`host.platform.pick_file(..)`). `None`: as
    /// `folder_picked`.
    ///
    /// Needed as `folder_picked`.
    ///
    /// WARNING: as `folder_picked`.
    fn file_picked(&mut self, host: &mut Host<'_, A>, file: Option<PathBuf>) {
        let _ = (host, file);
        debug_assert!(false, "page `{}` asked for a file (`host.platform`) and has no `Page::file_picked`: the answer is lost", std::any::type_name::<Self>());
    }

    /// The text on the device's clipboard, after this page asked for it
    /// (`host.platform.paste_text()`). `None`: there is no text on it (it
    /// is empty, or holds a picture).
    ///
    /// Needed as `folder_picked`.
    ///
    /// WARNING: as `folder_picked`.
    fn text_pasted(&mut self, host: &mut Host<'_, A>, text: Option<String>) {
        let _ = (host, text);
        debug_assert!(false, "page `{}` asked for the clipboard's text (`host.platform`) and has no `Page::text_pasted`: the answer is lost", std::any::type_name::<Self>());
    }

    /// The person pasted a picture (Ctrl+V) into a field of this page: a
    /// screenshot, one copied in a browser. A field takes text alone, so it
    /// comes here; with a text on the clipboard too, the field takes the text.
    ///
    /// WARNING: this runs in the frame of the key. To make the picture smaller
    /// or a file of it (`Picture::shrunk_to`, `Picture::png`), hand it to a
    /// thread.
    fn picture_pasted(&mut self, _host: &mut Host<'_, A>, _picture: Picture) {}

    /// The person gave this page `files`: dropped them on it, from Explorer or
    /// Finder, or copied them there and pasted them (Ctrl+V) into a field of
    /// it. A folder is one of them.
    ///
    /// WARNING: this runs in the frame of the drop. Read them on a thread.
    ///
    /// Returns whether the page takes them. `false`: a field gets the text that
    /// was copied with them, if any; macOS copies a file's name so.
    fn files_given(&mut self, _host: &mut Host<'_, A>, _files: &[PathBuf]) -> bool {
        false
    }

    /// Each picture of `group` is ready to show, after this page asked
    /// for the group (`host.assets.load_group(..)`): at the start of the
    /// frame after its last upload, before `frame`.
    ///
    /// Needed so a loading page opens what it loaded for once it is
    /// there, with no frame that checks: `host.assets.group_progress`
    /// is for a loading bar meanwhile.
    fn group_loaded(&mut self, host: &mut Host<'_, A>, group: LoadGroup) {
        let _ = (host, group);
    }

    /// Page's own GPU work, each frame before the pages are drawn: draws
    /// into its own textures (strokes of a painting, a game's world),
    /// hands a `Surface draw=picture` its texture
    /// (`PageUi::set_picture_texture`), draws nodes into a texture
    /// (`PageUi::draw_to_texture`, `PageGpu::draw_to_texture`).
    ///
    /// Needed before the draw: a texture the pages show must hold its
    /// picture when the pass that draws them starts.
    ///
    /// Called after the pages were laid out. What page writes here is
    /// laid out again before the draw; `after_layout` hears of that
    /// layout at next frame.
    ///
    /// Called only while page is drawn: not for page under a fullscreen
    /// page, not for cached page, not for page kept off screen. Never
    /// called without a GPU (a test that runs `Program` alone).
    fn before_draw(&mut self, host: &mut Host<'_, A>, gpu: &mut PageGpu<'_>) {
        let _ = (host, gpu);
    }

    /// Writes the draw commands of `surface`, a `Surface draw=commands`
    /// of page's file, into `out`: in the Surface's own space, (0, 0)
    /// its top left corner, `out.width()` x `out.height()` its size.
    ///
    /// Called when the Surface shows for the first time, when its size
    /// changed, and after `PageUi::surface_changed`. The commands are
    /// kept and drawn every frame until then: a frame in which nothing
    /// changed costs page's code nothing.
    ///
    /// Needs no GPU: called in a test that runs `Program` alone too.
    ///
    /// Needed with `&self` and `app` alone, without `host`: `out` holds
    /// the page while it is written.
    fn draw_surface(&self, app: &A, surface: CommandSurface, out: &mut SurfaceCommands<'_>) {
        let _ = (app, surface, out);
    }

    /// Makes the GPU draw calls of `surface`, a `Surface draw=gpu` of
    /// page's file, in the pass `target.pass()` hands out: over what
    /// the pages drew before the Surface, under what comes after it.
    /// For 3D, for a shader of page's own.
    ///
    /// Page asks for the pass only when it has something to draw. A
    /// Surface that is turned, faded or darkened is drawn into a
    /// texture of its own first, and that texture and its pass are made
    /// at the first `target.pass()`: a page that returns without it
    /// costs nothing.
    ///
    /// The viewport is on the Surface's rectangle and the scissor on the
    /// part of it that shows (`place`), so page draws as if the Surface
    /// were its whole screen. Page leaves the pass in any state it likes.
    ///
    /// Reads only: what the calls need (buffers written, textures drawn)
    /// was made in `before_draw`. Never called without a GPU.
    ///
    /// Called in a frame that paints the Surface anew: where page said that it
    /// changed (`ui::<file>::SurfaceChanges`), and where something over or
    /// under it did. So page draws the same again after it said that nothing
    /// changed.
    #[cfg(feature = "gpu")]
    fn draw_surface_gpu(&self, app: &A, surface: gogo_ui::GpuSurface, target: &mut gogo_wgpu::SurfaceTarget<'_, '_>, place: &gogo_wgpu::SurfacePlace) {
        let _ = (app, surface, target, place);
    }
}

/// Page cached on back, shows again same view next open.
///
/// Needed for page costly to make: nodes stay built, scroll place stays.
/// Written in place of [`Page`]: same functions plus `reopened`.
///
/// Cached while `Nav::set_page_cache_enabled` says so (default: on) and
/// page's own `stays_cached` does, until `Program::free_cached_pages`.
pub trait CachedPage<A = ()>: Sized + 'static {
    /// As `Page::PAGE`.
    const PAGE: &'static BuiltPage;
    /// As `Page::Handler`.
    type Handler: HandlerName + SurfacesOf<Self, A> + 'static;
    /// As `Page::KIND`.
    const KIND: PageKind = PageKind::Fullscreen;
    /// False for page that lets a touch on none of its nodes go on: to
    /// page drawn under it, else to the host (`Program::touch_finger`
    /// returns false).
    ///
    /// Needed for page over a painting or a world that another page or
    /// the host draws: the fingers no button took go on to it. Any other
    /// page keeps a tap beside its buttons to itself.
    const TAKES_EVERY_TOUCH: bool = true;
    /// As `Page::HINT_PRELOAD`.
    const HINT_PRELOAD: bool = false;

    /// As `Page::show`.
    fn show(&mut self, host: &mut Host<'_, A>) {
        let _ = host;
    }

    /// As `Page::covered`.
    fn covered(&mut self, host: &mut Host<'_, A>) {
        let _ = host;
    }

    /// As `Page::widgets`.
    fn widgets(&mut self) -> Option<&mut dyn WidgetSet<Self::Handler>> {
        None
    }

    /// As `Page::takes_input`.
    fn takes_input(&self) -> bool {
        true
    }

    /// As `Page::handle`.
    fn handle(&mut self, host: &mut Host<'_, A>, event: PageEvent<Self::Handler>);

    /// Takes over opener's value when cached page opens again. `fresh`:
    /// value opener made (`Nav::go(EditPage::new(3))`). `show` runs after.
    ///
    /// Needed because opener's value drops after this call: without it,
    /// page shows what its last open got. Page opened with nothing writes
    /// empty body.
    fn reopened(&mut self, fresh: Self);

    /// False frees page once it has left, in place of caching it. Next
    /// open makes it again.
    ///
    /// Needed for page too big to keep on every device: it reads
    /// device's memory in `app` and is freed after each leave on a small
    /// phone, cached on a big one, while small pages stay cached
    /// everywhere. `Nav::set_page_cache_enabled` switches every page.
    ///
    /// Engine asks once, right after `left`. Page opened again before
    /// its `back_exit` ended never left: not asked.
    fn stays_cached(&self, app: &A) -> bool {
        let _ = app;
        true
    }

    /// As `Page::loaded`.
    fn loaded(&mut self, host: &mut Host<'_, A>) {
        let _ = host;
    }

    /// Called once a frame while page is drawn, before pages are laid
    /// out. `dt_sec`: seconds since last frame.
    ///
    /// Needed for what changes with time and not with a touch: a toast
    /// that goes away, a progress bar.
    ///
    /// A layout read here (`PageUi::layout`) is of the frame before, and
    /// there is none in page's first frame: `after_layout` gets this
    /// frame's.
    ///
    /// Page animations move after this call: one that ends in this frame
    /// is in `Runtime::take_finished` next frame. The end of an
    /// arrangement's flip is heard in its own frame, with
    /// `on:arrangement_settled=` in page's file.
    ///
    /// Page that needs the next frame too says so in `needs_frames`.
    fn frame(&mut self, host: &mut Host<'_, A>, dt_sec: f32) {
        let _ = (host, dt_sec);
    }

    /// Asked at a frame's end, after every page's `frame`, once nothing
    /// else keeps frames coming: does page need more frames with nobody
    /// touching the screen? A program whose state and pages all answer
    /// false, with nothing moving, draws no frame until next touch.
    /// Asked of each page whose `frame` runs.
    ///
    /// Needed apart from `frame` because pages after this one run later
    /// in the frame: work one of them starts for this page (through
    /// `Host::with_page`, a signal) would be missed by an answer given
    /// in `frame`, and its result would show only at next touch.
    ///
    /// WARNING: may be called every frame. Reads page and `app`, does no
    /// work.
    ///
    /// Returns true to keep frames coming.
    fn needs_frames(&self, app: &A) -> bool {
        let _ = app;
        false
    }

    /// As `Page::after_layout`.
    fn after_layout(&mut self, host: &mut Host<'_, A>, layout: &Layout<'_>) {
        let _ = (host, layout);
    }

    /// As `Page::arrived`.
    fn arrived(&mut self, host: &mut Host<'_, A>) {
        let _ = host;
    }

    /// As `Page::left`.
    fn left(&mut self, host: &mut Host<'_, A>) {
        let _ = host;
    }

    /// As `Page::out_for_replay`.
    fn out_for_replay(&mut self, host: &mut Host<'_, A>) {
        let _ = host;
    }

    /// As `Page::language_changed`. A cached page waiting for its next
    /// open hears it too.
    fn language_changed(&mut self, host: &mut Host<'_, A>) {
        let _ = host;
    }

    /// As `Page::screen_changed`. A cached page waiting for its next
    /// open hears it too, as it hears the five calls after this one.
    fn screen_changed(&mut self, host: &mut Host<'_, A>) {
        let _ = host;
    }

    /// As `Page::window_closing`.
    fn window_closing(&mut self, host: &mut Host<'_, A>) {
        let _ = host;
    }

    /// As `Page::window_dropped_here`.
    fn window_dropped_here(&mut self, host: &mut Host<'_, A>, window: &WindowName, at: gogo_ui::PointEpx) {
        let _ = (host, window, at);
    }

    /// As `Page::window_held_here`.
    fn window_held_here(&mut self, host: &mut Host<'_, A>, window: &WindowName, at: Option<gogo_ui::PointEpx>) -> bool {
        let _ = (host, window, at);
        false
    }

    /// As `Page::paused`.
    fn paused(&mut self, host: &mut Host<'_, A>) {
        let _ = host;
    }

    /// As `Page::resumed`.
    fn resumed(&mut self, host: &mut Host<'_, A>) {
        let _ = host;
    }

    /// As `Page::may_close`.
    fn may_close(&mut self, host: &mut Host<'_, A>) -> bool {
        let _ = host;
        true
    }

    /// As `Page::quitting`.
    fn quitting(&mut self, host: &mut Host<'_, A>) {
        let _ = host;
    }

    /// As `Page::focus_lost`.
    fn focus_lost(&mut self, host: &mut Host<'_, A>) {
        let _ = host;
    }

    /// As `Page::memory_low`.
    fn memory_low(&mut self, host: &mut Host<'_, A>) {
        let _ = host;
    }

    /// As `Page::shortcut`.
    fn shortcut(&mut self, host: &mut Host<'_, A>, key: gogo_ui::input::Key, mods: gogo_ui::input::Mods) -> bool {
        let _ = (host, key, mods);
        false
    }

    /// As `Page::back`.
    fn back(&mut self, host: &mut Host<'_, A>) -> Back {
        let _ = host;
        Back::Leave
    }

    /// As `Page::back_closed_popup`.
    fn back_closed_popup(&mut self, host: &mut Host<'_, A>) {
        let _ = host;
    }

    /// As `Page::image_picked`.
    fn image_picked(&mut self, host: &mut Host<'_, A>, image: Option<PickedImage>) {
        let _ = (host, image);
        debug_assert!(false, "page `{}` asked for a photo (`host.platform`) and has no `CachedPage::image_picked`: the answer is lost", std::any::type_name::<Self>());
    }

    /// As `Page::image_saved`.
    fn image_saved(&mut self, host: &mut Host<'_, A>, saved: Result<SavedImage, SaveFailure>) {
        let _ = (host, saved);
        debug_assert!(false, "page `{}` asked to save a picture (`host.platform`) and has no `CachedPage::image_saved`: the answer is lost", std::any::type_name::<Self>());
    }

    /// As `Page::files_changed`.
    fn files_changed(&mut self, host: &mut Host<'_, A>, changed: &[PathBuf]) {
        let _ = (host, changed);
        debug_assert!(false, "page `{}` asked to hear of a folder (`host.files`) and has no `CachedPage::files_changed`", std::any::type_name::<Self>());
    }

    /// As `Page::folder_picked`.
    fn folder_picked(&mut self, host: &mut Host<'_, A>, folder: Option<PathBuf>) {
        let _ = (host, folder);
        debug_assert!(false, "page `{}` asked for a folder (`host.platform`) and has no `CachedPage::folder_picked`: the answer is lost", std::any::type_name::<Self>());
    }

    /// As `Page::file_picked`.
    fn file_picked(&mut self, host: &mut Host<'_, A>, file: Option<PathBuf>) {
        let _ = (host, file);
        debug_assert!(false, "page `{}` asked for a file (`host.platform`) and has no `CachedPage::file_picked`: the answer is lost", std::any::type_name::<Self>());
    }

    /// As `Page::text_pasted`.
    fn text_pasted(&mut self, host: &mut Host<'_, A>, text: Option<String>) {
        let _ = (host, text);
        debug_assert!(false, "page `{}` asked for the clipboard's text (`host.platform`) and has no `CachedPage::text_pasted`: the answer is lost", std::any::type_name::<Self>());
    }

    /// As `Page::picture_pasted`.
    fn picture_pasted(&mut self, _host: &mut Host<'_, A>, _picture: Picture) {}

    /// As `Page::files_given`.
    fn files_given(&mut self, _host: &mut Host<'_, A>, _files: &[PathBuf]) -> bool {
        false
    }

    /// As `Page::group_loaded`.
    fn group_loaded(&mut self, host: &mut Host<'_, A>, group: LoadGroup) {
        let _ = (host, group);
    }

    /// As `Page::before_draw`.
    fn before_draw(&mut self, host: &mut Host<'_, A>, gpu: &mut PageGpu<'_>) {
        let _ = (host, gpu);
    }

    /// As `Page::draw_surface`.
    fn draw_surface(&self, app: &A, surface: CommandSurface, out: &mut SurfaceCommands<'_>) {
        let _ = (app, surface, out);
    }

    /// As `Page::draw_surface_gpu`.
    #[cfg(feature = "gpu")]
    fn draw_surface_gpu(&self, app: &A, surface: gogo_ui::GpuSurface, target: &mut gogo_wgpu::SurfaceTarget<'_, '_>, place: &gogo_wgpu::SurfacePlace) {
        let _ = (app, surface, target, place);
    }
}

/// Makes a page object around the client's struct in a `Box`, whose address it
/// takes and which it frees (`PageObject::page_around`).
///
/// # Safety
///
/// The address is of a `Box` of the page's own type.
#[cfg(feature = "live")]
pub(crate) type PageAround<A> = unsafe fn(*mut u8) -> Box<dyn PageObject<A>>;

/// Page behind one set of calls, whatever its struct.
///
/// Needed because a program's pages are structs of different types, kept
/// in one list.
pub(crate) trait PageObject<A> {
    /// The page's picture, as the program shows it from then on: its
    /// built file's, through `reload`, which keeps it in step with the
    /// file while hot reload is on; or one compiled while the program
    /// runs, whose pictures and fonts join `assets`
    /// (`FileOnlyPage::with_files`). Called once, when the page is made.
    fn open_page(&mut self, reload: &mut Reloader, assets: &mut crate::pages::UiAssets) -> gogo_ui::Page;
    /// Type of client's struct.
    fn page_type(&self) -> TypeId;
    /// Name of client's struct's type (`std::any::type_name`), for a
    /// message about the page.
    ///
    /// Debug builds, whose checks print it, and `live` ones, whose changes
    /// name a type (`live::convert`).
    #[cfg(any(debug_assertions, feature = "live"))]
    fn page_type_name(&self) -> &'static str;
    /// Makes a page object of this type around another struct of the client's.
    /// `None` for a page of TurboDot's own, whose struct never changes.
    ///
    /// Needed as a function's address, taken before a change: after it, no
    /// call may go to an object whose struct has its old fields.
    #[cfg(feature = "live")]
    fn page_around(&self) -> Option<PageAround<A>> {
        None
    }
    /// The page's compiled file, as the page's code names it now
    /// (`Page::PAGE`). `None` for a page whose file is picked while the
    /// program runs.
    #[cfg(feature = "live")]
    fn built_page(&self) -> Option<&'static BuiltPage> {
        None
    }
    /// True when page cached on back (`CachedPage`).
    fn is_cached_page(&self) -> bool;
    /// `CachedPage::stays_cached`. False for page that is never cached.
    fn stays_cached(&self, app: &A) -> bool;
    /// How much of the screen page covers, with page's picture `ui`: a
    /// page whose kind follows its picture reads it there
    /// (`FileOnlyPage`).
    fn kind(&self, ui: &PageUi) -> PageKind;
    /// True for page whose code says that it is an overlay: known with no
    /// picture of it. False for page whose kind follows its picture.
    fn is_overlay(&self) -> bool {
        false
    }
    /// True for page that takes a touch on none of its nodes.
    fn takes_every_touch(&self) -> bool;
    /// True for page engine warms while it is not drawn
    /// (`Page::HINT_PRELOAD`).
    #[cfg_attr(not(feature = "gpu"), allow(dead_code))]
    fn hints_preload(&self) -> bool;
    /// Whether the page takes the state of the page it replaces in a box
    /// when both have the same boxes (`FileOnlyPage::keeping_state`).
    fn keeps_state(&self) -> bool {
        false
    }
    /// Whether its boxes' `on:show` entrances play when it shows, and its
    /// `page_transition` when it comes into a box
    /// (`FileOnlyPage::without_entrances`).
    fn plays_entrances(&self) -> bool {
        true
    }
    #[cfg_attr(not(feature = "gpu"), allow(dead_code))]
    fn before_draw(&mut self, host: &mut Host<'_, A>, gpu: &mut PageGpu<'_>);
    fn draw_surface(&self, app: &A, surface: CommandSurface, out: &mut SurfaceCommands<'_>);
    #[cfg(feature = "gpu")]
    fn draw_surface_gpu(&self, app: &A, surface: gogo_ui::GpuSurface, target: &mut gogo_wgpu::SurfaceTarget<'_, '_>, place: &gogo_wgpu::SurfacePlace);
    /// Whether `draw_surface_gpu` draws something else in `surface` than in the
    /// last frame (`SurfacesOf`).
    #[cfg(feature = "gpu")]
    fn has_surface_changed(&mut self, app: &A, surface: gogo_ui::GpuSurface) -> bool;
    fn show(&mut self, host: &mut Host<'_, A>);
    fn covered(&mut self, host: &mut Host<'_, A>);
    /// Reads page's handler names from `ui` (`HandlerTable`). Called when
    /// page is made and when a saved file replaced its strings.
    fn read_handler_names(&mut self, ui: &PageUi);
    /// Frees the table of the page's handlers, until `read_handler_names`.
    ///
    /// Needed before new code goes in: the project's `Handler` may be of
    /// another size in it, and the table's memory was measured by the old one.
    #[cfg(feature = "live")]
    fn forget_handler_names(&mut self) {}
    /// Hands `event` to page under handler name from page's file. Event
    /// with no handler name is not for code, and no event is while page
    /// takes no input (`Page::takes_input`).
    fn handle(&mut self, host: &mut Host<'_, A>, event: &Event);
    fn loaded(&mut self, host: &mut Host<'_, A>);
    /// `Widget::loaded` of the page's widgets with code whose outermost node
    /// `is_new` says yes to (`WidgetSet::load_new`).
    #[cfg(feature = "live")]
    fn load_new_widgets(&mut self, _host: &mut Host<'_, A>, _is_new: &dyn Fn(NodeId) -> bool) {}
    fn frame(&mut self, host: &mut Host<'_, A>, dt_sec: f32);
    /// `Page::needs_frames` of page, or `WidgetSet::needs_frames` of its
    /// widgets. `&mut self`: page hands its widgets out that way
    /// (`Page::widgets`).
    fn needs_frames(&mut self, app: &A) -> bool;
    fn after_layout(&mut self, host: &mut Host<'_, A>);
    fn arrived(&mut self, host: &mut Host<'_, A>);
    fn left(&mut self, host: &mut Host<'_, A>);
    fn out_for_replay(&mut self, host: &mut Host<'_, A>);
    fn language_changed(&mut self, host: &mut Host<'_, A>);
    fn screen_changed(&mut self, host: &mut Host<'_, A>);
    fn window_closing(&mut self, host: &mut Host<'_, A>);
    fn window_dropped_here(&mut self, host: &mut Host<'_, A>, window: &WindowName, at: gogo_ui::PointEpx);
    fn window_held_here(&mut self, host: &mut Host<'_, A>, window: &WindowName, at: Option<gogo_ui::PointEpx>) -> bool;
    fn paused(&mut self, host: &mut Host<'_, A>);
    fn resumed(&mut self, host: &mut Host<'_, A>);
    fn may_close(&mut self, host: &mut Host<'_, A>) -> bool;
    fn quitting(&mut self, host: &mut Host<'_, A>);
    fn focus_lost(&mut self, host: &mut Host<'_, A>);
    fn memory_low(&mut self, host: &mut Host<'_, A>);
    fn shortcut(&mut self, host: &mut Host<'_, A>, key: gogo_ui::input::Key, mods: gogo_ui::input::Mods) -> bool;
    fn back(&mut self, host: &mut Host<'_, A>) -> Back;
    fn back_closed_popup(&mut self, host: &mut Host<'_, A>);
    fn image_picked(&mut self, host: &mut Host<'_, A>, image: Option<PickedImage>);
    fn image_saved(&mut self, host: &mut Host<'_, A>, saved: Result<SavedImage, SaveFailure>);
    fn files_changed(&mut self, host: &mut Host<'_, A>, changed: &[PathBuf]);
    fn folder_picked(&mut self, host: &mut Host<'_, A>, folder: Option<PathBuf>);
    fn file_picked(&mut self, host: &mut Host<'_, A>, file: Option<PathBuf>);
    fn text_pasted(&mut self, host: &mut Host<'_, A>, text: Option<String>);
    fn picture_pasted(&mut self, host: &mut Host<'_, A>, picture: Picture);
    fn files_given(&mut self, host: &mut Host<'_, A>, files: &[PathBuf]) -> bool;
    fn group_loaded(&mut self, host: &mut Host<'_, A>, group: LoadGroup);
    /// `CachedPage::reopened` with `fresh`: struct of this page's own
    /// type.
    fn reopened(&mut self, fresh: Box<dyn Any>);
    /// Client's struct, for `reopened`.
    fn into_page(self: Box<Self>) -> Box<dyn Any>;
    /// Client's struct, for a test to read.
    fn page(&self) -> &dyn Any;
    /// Client's struct, to write into (`Host::with_page`).
    fn page_mut(&mut self) -> &mut dyn Any;
    /// Where signals of other pages are kept until page hears them: its
    /// child pages', the backdrop page's. `None`: page's file wires no
    /// signal of another page.
    fn new_signals_to_hear(&self) -> Option<SignalsToHear>;
    /// Hands page each signal `kept` holds, as the handler page's file
    /// wires it to, and empties `kept` (`SignalsToHear::kept`). None
    /// reaches a page that takes no input (`Page::takes_input`).
    fn hear_signals(&mut self, host: &mut Host<'_, A>, kept: &mut dyn Any);
}

/// `SignalsToHear` of a page whose handlers are `H`, when its file
/// wires a signal of a child page or of the backdrop page.
fn new_signals_to_hear_of<H: HandlerName + 'static>() -> Option<SignalsToHear> {
    if !H::HEARS_CHILD_PAGES && !H::HEARS_BACKDROP {
        return None;
    }
    let kept: Vec<(NodeId, H)> = Vec::new();
    let hearing: Vec<(NodeId, H)> = Vec::new();
    Some(SignalsToHear { kept: Box::new(kept), hearing: Box::new(hearing), keep_child_page_signal: keep_child_page_signal::<H>, keep_backdrop_signal: keep_backdrop_signal::<H>, has_kept: false })
}

/// Adds to `kept` (a `Vec<(NodeId, H)>`) the handler `H` wires `signal`
/// of the child page in box `node` to.
///
/// Returns false when `H` wires none: the signal goes nowhere.
fn keep_child_page_signal<H: HandlerName + 'static>(kept: &mut dyn Any, node: NodeId, signal: &dyn Any) -> bool {
    let Some(handler) = H::from_child_page_signal(node, signal) else { return false };
    let kept: &mut Vec<(NodeId, H)> = kept.downcast_mut().expect("the list this page's signals are kept in");
    kept.push((node, handler));
    true
}

/// Adds to `kept` (a `Vec<(NodeId, H)>`) the handler `H` wires `signal`
/// of the backdrop page to, on `root`, the hearing page's root.
///
/// Returns false when `H` wires none: the signal goes nowhere.
fn keep_backdrop_signal<H: HandlerName + 'static>(kept: &mut dyn Any, root: NodeId, signal: &dyn Any) -> bool {
    let Some(handler) = H::from_backdrop_signal(signal) else { return false };
    let kept: &mut Vec<(NodeId, H)> = kept.downcast_mut().expect("the list this page's signals are kept in");
    kept.push((root, handler));
    true
}

/// Hands `page` each signal of other pages that `kept` holds, then
/// empties `kept`.
///
/// A signal comes as `EventKind::Activate`: a child page's on the box it
/// is in, the backdrop page's on the page's root.
fn hear_signals_of<H: HandlerName + 'static>(kept: &mut dyn Any, takes_input: bool, mut handle: impl FnMut(PageEvent<'_, H>)) {
    let kept: &mut Vec<(NodeId, H)> = kept.downcast_mut().expect("the list this page's signals are kept in");
    // A signal has nothing TurboDot does after its handler.
    let prevented: Cell<bool> = Cell::new(false);
    for (node, handler) in kept.drain(..) {
        if takes_input {
            handle(PageEvent::with_default(handler, EventKind::Activate, node, &prevented));
        }
    }
}

/// Page's handlers by id of their names in page's strings.
///
/// Needed so finding an event's handler compares no handler name as
/// text: one table read an event. By text, 30 handler names cost 15 to
/// 22 ns an event (measured, release build).
///
/// Read when page is made, again when a saved file replaces page's
/// strings (hot reload). A string made later is the name of a node of a
/// row made at run time (`cards/2/title`): it has no place in the table
/// and is read as text.
pub(crate) struct HandlerTable<H> {
    /// What each of page's strings is as a node's name, by string index.
    by_string_index: Vec<NameUse<H>>,
}

/// What one string is as a node's name.
#[derive(Clone, Copy)]
enum NameUse<H> {
    Handler(H),
    /// A handler whose variant carries the event's value
    /// (`Handler::OpacityChanged(f64)`): made at each event.
    TakesValue,
    /// A handler written in a repeat's row, whose variant carries the row
    /// first (`Handler::CellPicked(usize)`): made at each event, with the
    /// row the event's node is in.
    TakesRow,
    /// A handler of a `Tabs`, or written in a `Tab`, whose variant
    /// carries the tab first (`Handler::TabClosed(Tab)`): made at each
    /// event, with the tab the event's node is in.
    TakesTab,
    /// A handler of a `Tree`, or written in a `TreeItem`, whose variant
    /// carries the row's key first (`Handler::FilePressed(ItemKey)`):
    /// made at each event, with the key of the row the event's node is
    /// in.
    TakesKey,
    /// A handler written in a Document's `template`, whose variant carries the
    /// block of code or the item it is about first
    /// (`Handler::CopyCode(CodeBlock)`, `Handler::TryAgain(BulletItem)`): made
    /// at each event, with what the event's node is about.
    TakesTextPlace,
    NoHandler,
    /// Name of a node inside a widget (`volume/thumb`): event's handler
    /// is named by a node above it.
    InsideWidget,
}

impl<H: HandlerName> HandlerTable<H> {
    pub(crate) fn new() -> HandlerTable<H> {
        HandlerTable { by_string_index: Vec::new() }
    }

    /// Reads handler names from strings of `ui`.
    fn read(&mut self, ui: &PageUi) {
        self.by_string_index.clear();
        self.by_string_index.extend(ui.page.strings.iter().map(|string| match H::from_name(string) {
            Some(handler) => NameUse::Handler(handler),
            None if H::TAKES_VALUE.contains(&&**string) => NameUse::TakesValue,
            None if H::TAKES_ROW.contains(&&**string) => NameUse::TakesRow,
            None if H::TAKES_TAB.contains(&&**string) => NameUse::TakesTab,
            None if H::TAKES_KEY.contains(&&**string) => NameUse::TakesKey,
            None if H::TAKES_TEXT_PLACE.contains(&&**string) => NameUse::TakesTextPlace,
            None if string.contains('/') => NameUse::InsideWidget,
            None => NameUse::NoHandler,
        }));
    }

    /// Handler `event` is for, in page's own enum.
    ///
    /// Needed with the text of a name the table does not hold: a row's
    /// node is named when its row is made (`fonts/rows/3/row`), after
    /// the table was read. Taken for a handler-less name, it stopped
    /// the walk to the widget's own name, and a tap on a row of a list
    /// inside a widget reached no handler.
    fn handler_of(&self, ui: &PageUi, event: &Event) -> Option<H> {
        let name: StrId = ui.page.handler_name_id_with(event, |name| match self.by_string_index.get(name.index()) {
            Some(name_use) => matches!(name_use, NameUse::InsideWidget),
            None => ui.page.str(name).contains('/'),
        })?;
        match self.by_string_index.get(name.index()) {
            Some(NameUse::Handler(handler)) => Some(handler.clone()),
            Some(NameUse::TakesRow) => ui.runtime.row_of(&ui.page, event.node).and_then(|row| H::from_row_event(ui.page.str(name), &event.kind, row)),
            Some(NameUse::TakesTab) => ui.runtime.tab_of(&ui.page, event.node).and_then(|(place, key)| H::from_tab_event(ui.page.str(name), &event.kind, place, key)),
            Some(NameUse::TakesKey) => ui.runtime.item_key(&ui.page, event.node).cloned().and_then(|key| H::from_key_event(ui.page.str(name), &event.kind, key)),
            Some(NameUse::TakesTextPlace) => ui.runtime.text_place_of(&ui.page, event.node).and_then(|place| H::from_text_event(ui.page.str(name), &event.kind, place)),
            Some(NameUse::TakesValue) | None => H::from_event(ui.page.str(name), &event.kind),
            Some(NameUse::NoHandler) | Some(NameUse::InsideWidget) => None,
        }
    }
}

/// Opens the address of the link `event` pressed, with what the device
/// opens it with (`Platform::open_url`), after the handlers it reached,
/// unless one of them called `PageEvent::prevent_default`: a `Run`'s
/// `url=`, or a link code wrote with an address
/// (`RichText::set_link_url`).
///
/// Needed so a link opens with no handler in code (a press on a
/// `[words](name)` whose `Run` has `url=`, a link in Markdown), and a
/// handler of the same press can keep it closed.
///
/// Gotcha: only a web page's address or a mail's opens
/// (`is_web_or_mail`). Any other does nothing here, as the OS would run a
/// program it names; a handler opens it if it should.
fn open_run_url<A>(host: &mut Host<'_, A>, event: &Event, prevented: &Cell<bool>) {
    if prevented.get() {
        return;
    }
    let url: Option<&str> = match event.kind {
        EventKind::Activate if host.ui.page.nodes[event.node.index()].kind == Kind::Run => host.ui.runtime.url_of(&host.ui.page, event.node),
        EventKind::RunActivate(link) => host.ui.runtime.link_url(&host.ui.page, event.node, link),
        _ => return,
    };
    let Some(url) = url else { return };
    if !crate::platform::is_web_or_mail(url) {
        // `log` comes with the `gpu` feature.
        #[cfg(feature = "gpu")]
        log::info!("TURBODOT_PLATFORM a pressed link not opened: not a web page or a mail");
        return;
    }
    host.platform.open_url(url);
}

/// Does to the window what the `WindowButton` that `event` pressed says
/// (`action=`), after the handlers the press reached, unless one of them
/// called `PageEvent::prevent_default`.
///
/// Needed so a page's title bar minimizes, maximizes and closes its window
/// with no handler in code, and a handler of the same press (the button's
/// `on:activate=`) can run first, or keep the window as it is.
fn do_window_action<A>(host: &mut Host<'_, A>, event: &Event, prevented: &Cell<bool>) {
    if event.kind != EventKind::Activate || prevented.get() {
        return;
    }
    // A button of the title bar a Dock draws on a pane window acts on that
    // window, which is another than the page's.
    if host.ui.page.window_action(event.node).is_some() && host.ui.runtime.press_pane_window_button(&host.ui.page, event.node) {
        return;
    }
    match host.ui.page.window_action(event.node) {
        Some(WindowAction::Minimize) => host.platform.minimize_window(),
        Some(WindowAction::Maximize) => host.platform.maximize_or_restore_window(),
        Some(WindowAction::Close) => host.platform.ask_to_close_window(),
        None => {}
    }
}

pub(crate) struct Plain<P, H>(pub P, pub HandlerTable<H>);

/// `PageAround` of a `Plain` page.
#[cfg(feature = "live")]
pub(crate) unsafe fn plain_around<A: 'static, P: Page<A>>(page: *mut u8) -> Box<dyn PageObject<A>> {
    // SAFETY: the caller's word.
    let page: Box<P> = unsafe { Box::from_raw(page.cast()) };
    Box::new(Plain(*page, HandlerTable::new()))
}

impl<A: 'static, P: Page<A>> PageObject<A> for Plain<P, P::Handler> {
    fn open_page(&mut self, reload: &mut Reloader, _assets: &mut crate::pages::UiAssets) -> gogo_ui::Page {
        reload.open(P::PAGE)
    }
    fn page_type(&self) -> TypeId {
        TypeId::of::<P>()
    }
    #[cfg(any(debug_assertions, feature = "live"))]
    fn page_type_name(&self) -> &'static str {
        std::any::type_name::<P>()
    }
    #[cfg(feature = "live")]
    fn page_around(&self) -> Option<PageAround<A>> {
        Some(plain_around::<A, P>)
    }
    #[cfg(feature = "live")]
    fn built_page(&self) -> Option<&'static BuiltPage> {
        Some(P::PAGE)
    }
    fn is_cached_page(&self) -> bool {
        false
    }
    fn stays_cached(&self, _app: &A) -> bool {
        false
    }
    fn kind(&self, _ui: &PageUi) -> PageKind {
        P::KIND
    }
    fn is_overlay(&self) -> bool {
        P::KIND == PageKind::Overlay
    }
    fn takes_every_touch(&self) -> bool {
        P::TAKES_EVERY_TOUCH
    }
    fn hints_preload(&self) -> bool {
        P::HINT_PRELOAD
    }
    fn before_draw(&mut self, host: &mut Host<'_, A>, gpu: &mut PageGpu<'_>) {
        self.0.before_draw(host, gpu);
    }
    fn draw_surface(&self, app: &A, surface: CommandSurface, out: &mut SurfaceCommands<'_>) {
        self.0.draw_surface(app, surface, out);
    }
    #[cfg(feature = "gpu")]
    fn draw_surface_gpu(&self, app: &A, surface: gogo_ui::GpuSurface, target: &mut gogo_wgpu::SurfaceTarget<'_, '_>, place: &gogo_wgpu::SurfacePlace) {
        self.0.draw_surface_gpu(app, surface, target, place);
    }
    #[cfg(feature = "gpu")]
    fn has_surface_changed(&mut self, app: &A, surface: gogo_ui::GpuSurface) -> bool {
        P::Handler::has_changed(&mut self.0, app, surface)
    }
    fn show(&mut self, host: &mut Host<'_, A>) {
        self.0.show(host);
    }
    fn covered(&mut self, host: &mut Host<'_, A>) {
        self.0.covered(host);
    }
    fn read_handler_names(&mut self, ui: &PageUi) {
        self.1.read(ui);
    }
    #[cfg(feature = "live")]
    fn forget_handler_names(&mut self) {
        self.1 = HandlerTable::new();
    }
    fn handle(&mut self, host: &mut Host<'_, A>, event: &Event) {
        if !self.0.takes_input() {
            return;
        }
        let mut heard: Signals<P::Handler> = Signals::new();
        // The handlers first, then what TurboDot does after them.
        let prevented: Cell<bool> = Cell::new(false);
        if route_to_widgets(self.0.widgets(), host, event, &mut heard) {
            for handler in heard.drain() {
                self.0.handle(host, PageEvent::with_default(handler, event.kind, event.node, &prevented));
            }
        } else if let Some(handler) = self.1.handler_of(host.ui, event) {
            self.0.handle(host, PageEvent::with_default(handler, event.kind, event.node, &prevented));
        }
        open_run_url(host, event, &prevented);
        do_window_action(host, event, &prevented);
    }
    fn loaded(&mut self, host: &mut Host<'_, A>) {
        load_widgets::<P::Handler>(self.0.widgets(), host, std::any::type_name::<P>());
        self.0.loaded(host);
    }
    #[cfg(feature = "live")]
    fn load_new_widgets(&mut self, host: &mut Host<'_, A>, is_new: &dyn Fn(NodeId) -> bool) {
        if let Some(widgets) = self.0.widgets() {
            let ui: &mut PageUi = &mut *host.ui;
            widgets.load_new(&mut ui.page, &mut ui.runtime, is_new);
        }
    }
    fn frame(&mut self, host: &mut Host<'_, A>, dt_sec: f32) {
        frame_widgets(self.0.widgets(), host, dt_sec);
        self.0.frame(host, dt_sec);
    }
    fn needs_frames(&mut self, app: &A) -> bool {
        self.0.needs_frames(app) || self.0.widgets().is_some_and(|widgets| widgets.needs_frames())
    }
    fn after_layout(&mut self, host: &mut Host<'_, A>) {
        after_layout_widgets(self.0.widgets(), host);
        // Program makes this call for a page it has just laid out.
        debug_assert!(host.ui.kept.is_laid_out(), "`after_layout` of a page with no layout");
        let layout: Layout<'_> = host.ui.layout_of_last_frame();
        self.0.after_layout(host, &layout);
    }
    fn arrived(&mut self, host: &mut Host<'_, A>) {
        self.0.arrived(host);
    }
    fn left(&mut self, host: &mut Host<'_, A>) {
        self.0.left(host);
    }
    fn out_for_replay(&mut self, host: &mut Host<'_, A>) {
        self.0.out_for_replay(host);
    }
    fn language_changed(&mut self, host: &mut Host<'_, A>) {
        self.0.language_changed(host);
    }
    fn screen_changed(&mut self, host: &mut Host<'_, A>) {
        self.0.screen_changed(host);
    }
    fn window_closing(&mut self, host: &mut Host<'_, A>) {
        self.0.window_closing(host);
    }
    fn window_dropped_here(&mut self, host: &mut Host<'_, A>, window: &WindowName, at: gogo_ui::PointEpx) {
        self.0.window_dropped_here(host, window, at);
    }
    fn window_held_here(&mut self, host: &mut Host<'_, A>, window: &WindowName, at: Option<gogo_ui::PointEpx>) -> bool {
        self.0.window_held_here(host, window, at)
    }
    fn paused(&mut self, host: &mut Host<'_, A>) {
        self.0.paused(host);
    }
    fn resumed(&mut self, host: &mut Host<'_, A>) {
        self.0.resumed(host);
    }
    fn may_close(&mut self, host: &mut Host<'_, A>) -> bool {
        self.0.may_close(host)
    }
    fn quitting(&mut self, host: &mut Host<'_, A>) {
        self.0.quitting(host);
    }
    fn focus_lost(&mut self, host: &mut Host<'_, A>) {
        self.0.focus_lost(host);
    }
    fn memory_low(&mut self, host: &mut Host<'_, A>) {
        self.0.memory_low(host);
    }
    fn shortcut(&mut self, host: &mut Host<'_, A>, key: gogo_ui::input::Key, mods: gogo_ui::input::Mods) -> bool {
        self.0.shortcut(host, key, mods)
    }
    fn back(&mut self, host: &mut Host<'_, A>) -> Back {
        self.0.back(host)
    }
    fn back_closed_popup(&mut self, host: &mut Host<'_, A>) {
        self.0.back_closed_popup(host);
    }
    fn image_picked(&mut self, host: &mut Host<'_, A>, image: Option<PickedImage>) {
        self.0.image_picked(host, image);
    }
    fn image_saved(&mut self, host: &mut Host<'_, A>, saved: Result<SavedImage, SaveFailure>) {
        self.0.image_saved(host, saved);
    }
    fn files_changed(&mut self, host: &mut Host<'_, A>, changed: &[PathBuf]) {
        self.0.files_changed(host, changed);
    }
    fn folder_picked(&mut self, host: &mut Host<'_, A>, folder: Option<PathBuf>) {
        self.0.folder_picked(host, folder);
    }
    fn file_picked(&mut self, host: &mut Host<'_, A>, file: Option<PathBuf>) {
        self.0.file_picked(host, file);
    }
    fn text_pasted(&mut self, host: &mut Host<'_, A>, text: Option<String>) {
        self.0.text_pasted(host, text);
    }
    fn picture_pasted(&mut self, host: &mut Host<'_, A>, picture: Picture) {
        self.0.picture_pasted(host, picture);
    }
    fn files_given(&mut self, host: &mut Host<'_, A>, files: &[PathBuf]) -> bool {
        self.0.files_given(host, files)
    }
    fn group_loaded(&mut self, host: &mut Host<'_, A>, group: LoadGroup) {
        self.0.group_loaded(host, group);
    }
    fn reopened(&mut self, _fresh: Box<dyn Any>) {}
    fn into_page(self: Box<Self>) -> Box<dyn Any> {
        Box::new(self.0)
    }
    fn page(&self) -> &dyn Any {
        &self.0
    }
    fn page_mut(&mut self) -> &mut dyn Any {
        &mut self.0
    }
    fn new_signals_to_hear(&self) -> Option<SignalsToHear> {
        new_signals_to_hear_of::<P::Handler>()
    }
    fn hear_signals(&mut self, host: &mut Host<'_, A>, kept: &mut dyn Any) {
        let takes_input: bool = self.0.takes_input();
        hear_signals_of(kept, takes_input, |event| self.0.handle(host, event));
    }
}

pub(crate) struct Cached<P, H>(pub P, pub HandlerTable<H>);

/// `PageAround` of a `Cached` page.
#[cfg(feature = "live")]
unsafe fn cached_around<A: 'static, P: CachedPage<A>>(page: *mut u8) -> Box<dyn PageObject<A>> {
    // SAFETY: the caller's word.
    let page: Box<P> = unsafe { Box::from_raw(page.cast()) };
    Box::new(Cached(*page, HandlerTable::new()))
}

impl<A: 'static, P: CachedPage<A>> PageObject<A> for Cached<P, P::Handler> {
    fn open_page(&mut self, reload: &mut Reloader, _assets: &mut crate::pages::UiAssets) -> gogo_ui::Page {
        reload.open(P::PAGE)
    }
    fn page_type(&self) -> TypeId {
        TypeId::of::<P>()
    }
    #[cfg(any(debug_assertions, feature = "live"))]
    fn page_type_name(&self) -> &'static str {
        std::any::type_name::<P>()
    }
    #[cfg(feature = "live")]
    fn page_around(&self) -> Option<PageAround<A>> {
        Some(cached_around::<A, P>)
    }
    #[cfg(feature = "live")]
    fn built_page(&self) -> Option<&'static BuiltPage> {
        Some(P::PAGE)
    }
    fn is_cached_page(&self) -> bool {
        true
    }
    fn stays_cached(&self, app: &A) -> bool {
        self.0.stays_cached(app)
    }
    fn kind(&self, _ui: &PageUi) -> PageKind {
        P::KIND
    }
    fn is_overlay(&self) -> bool {
        P::KIND == PageKind::Overlay
    }
    fn takes_every_touch(&self) -> bool {
        P::TAKES_EVERY_TOUCH
    }
    fn hints_preload(&self) -> bool {
        P::HINT_PRELOAD
    }
    fn before_draw(&mut self, host: &mut Host<'_, A>, gpu: &mut PageGpu<'_>) {
        self.0.before_draw(host, gpu);
    }
    fn draw_surface(&self, app: &A, surface: CommandSurface, out: &mut SurfaceCommands<'_>) {
        self.0.draw_surface(app, surface, out);
    }
    #[cfg(feature = "gpu")]
    fn draw_surface_gpu(&self, app: &A, surface: gogo_ui::GpuSurface, target: &mut gogo_wgpu::SurfaceTarget<'_, '_>, place: &gogo_wgpu::SurfacePlace) {
        self.0.draw_surface_gpu(app, surface, target, place);
    }
    #[cfg(feature = "gpu")]
    fn has_surface_changed(&mut self, app: &A, surface: gogo_ui::GpuSurface) -> bool {
        P::Handler::has_changed(&mut self.0, app, surface)
    }
    fn show(&mut self, host: &mut Host<'_, A>) {
        self.0.show(host);
    }
    fn covered(&mut self, host: &mut Host<'_, A>) {
        self.0.covered(host);
    }
    fn read_handler_names(&mut self, ui: &PageUi) {
        self.1.read(ui);
    }
    #[cfg(feature = "live")]
    fn forget_handler_names(&mut self) {
        self.1 = HandlerTable::new();
    }
    fn handle(&mut self, host: &mut Host<'_, A>, event: &Event) {
        if !self.0.takes_input() {
            return;
        }
        let mut heard: Signals<P::Handler> = Signals::new();
        // The handlers first, then what TurboDot does after them.
        let prevented: Cell<bool> = Cell::new(false);
        if route_to_widgets(self.0.widgets(), host, event, &mut heard) {
            for handler in heard.drain() {
                self.0.handle(host, PageEvent::with_default(handler, event.kind, event.node, &prevented));
            }
        } else if let Some(handler) = self.1.handler_of(host.ui, event) {
            self.0.handle(host, PageEvent::with_default(handler, event.kind, event.node, &prevented));
        }
        open_run_url(host, event, &prevented);
        do_window_action(host, event, &prevented);
    }
    fn loaded(&mut self, host: &mut Host<'_, A>) {
        load_widgets::<P::Handler>(self.0.widgets(), host, std::any::type_name::<P>());
        self.0.loaded(host);
    }
    #[cfg(feature = "live")]
    fn load_new_widgets(&mut self, host: &mut Host<'_, A>, is_new: &dyn Fn(NodeId) -> bool) {
        if let Some(widgets) = self.0.widgets() {
            let ui: &mut PageUi = &mut *host.ui;
            widgets.load_new(&mut ui.page, &mut ui.runtime, is_new);
        }
    }
    fn frame(&mut self, host: &mut Host<'_, A>, dt_sec: f32) {
        frame_widgets(self.0.widgets(), host, dt_sec);
        self.0.frame(host, dt_sec);
    }
    fn needs_frames(&mut self, app: &A) -> bool {
        self.0.needs_frames(app) || self.0.widgets().is_some_and(|widgets| widgets.needs_frames())
    }
    fn after_layout(&mut self, host: &mut Host<'_, A>) {
        after_layout_widgets(self.0.widgets(), host);
        // Program makes this call for a page it has just laid out.
        debug_assert!(host.ui.kept.is_laid_out(), "`after_layout` of a page with no layout");
        let layout: Layout<'_> = host.ui.layout_of_last_frame();
        self.0.after_layout(host, &layout);
    }
    fn arrived(&mut self, host: &mut Host<'_, A>) {
        self.0.arrived(host);
    }
    fn left(&mut self, host: &mut Host<'_, A>) {
        self.0.left(host);
    }
    fn out_for_replay(&mut self, host: &mut Host<'_, A>) {
        self.0.out_for_replay(host);
    }
    fn language_changed(&mut self, host: &mut Host<'_, A>) {
        self.0.language_changed(host);
    }
    fn screen_changed(&mut self, host: &mut Host<'_, A>) {
        self.0.screen_changed(host);
    }
    fn window_closing(&mut self, host: &mut Host<'_, A>) {
        self.0.window_closing(host);
    }
    fn window_dropped_here(&mut self, host: &mut Host<'_, A>, window: &WindowName, at: gogo_ui::PointEpx) {
        self.0.window_dropped_here(host, window, at);
    }
    fn window_held_here(&mut self, host: &mut Host<'_, A>, window: &WindowName, at: Option<gogo_ui::PointEpx>) -> bool {
        self.0.window_held_here(host, window, at)
    }
    fn paused(&mut self, host: &mut Host<'_, A>) {
        self.0.paused(host);
    }
    fn resumed(&mut self, host: &mut Host<'_, A>) {
        self.0.resumed(host);
    }
    fn may_close(&mut self, host: &mut Host<'_, A>) -> bool {
        self.0.may_close(host)
    }
    fn quitting(&mut self, host: &mut Host<'_, A>) {
        self.0.quitting(host);
    }
    fn focus_lost(&mut self, host: &mut Host<'_, A>) {
        self.0.focus_lost(host);
    }
    fn memory_low(&mut self, host: &mut Host<'_, A>) {
        self.0.memory_low(host);
    }
    fn shortcut(&mut self, host: &mut Host<'_, A>, key: gogo_ui::input::Key, mods: gogo_ui::input::Mods) -> bool {
        self.0.shortcut(host, key, mods)
    }
    fn back(&mut self, host: &mut Host<'_, A>) -> Back {
        self.0.back(host)
    }
    fn back_closed_popup(&mut self, host: &mut Host<'_, A>) {
        self.0.back_closed_popup(host);
    }
    fn image_picked(&mut self, host: &mut Host<'_, A>, image: Option<PickedImage>) {
        self.0.image_picked(host, image);
    }
    fn image_saved(&mut self, host: &mut Host<'_, A>, saved: Result<SavedImage, SaveFailure>) {
        self.0.image_saved(host, saved);
    }
    fn files_changed(&mut self, host: &mut Host<'_, A>, changed: &[PathBuf]) {
        self.0.files_changed(host, changed);
    }
    fn folder_picked(&mut self, host: &mut Host<'_, A>, folder: Option<PathBuf>) {
        self.0.folder_picked(host, folder);
    }
    fn file_picked(&mut self, host: &mut Host<'_, A>, file: Option<PathBuf>) {
        self.0.file_picked(host, file);
    }
    fn text_pasted(&mut self, host: &mut Host<'_, A>, text: Option<String>) {
        self.0.text_pasted(host, text);
    }
    fn picture_pasted(&mut self, host: &mut Host<'_, A>, picture: Picture) {
        self.0.picture_pasted(host, picture);
    }
    fn files_given(&mut self, host: &mut Host<'_, A>, files: &[PathBuf]) -> bool {
        self.0.files_given(host, files)
    }
    fn group_loaded(&mut self, host: &mut Host<'_, A>, group: LoadGroup) {
        self.0.group_loaded(host, group);
    }
    fn reopened(&mut self, fresh: Box<dyn Any>) {
        if let Ok(fresh) = fresh.downcast::<P>() {
            self.0.reopened(*fresh);
        }
    }
    fn into_page(self: Box<Self>) -> Box<dyn Any> {
        Box::new(self.0)
    }
    fn page(&self) -> &dyn Any {
        &self.0
    }
    fn page_mut(&mut self) -> &mut dyn Any {
        &mut self.0
    }
    fn new_signals_to_hear(&self) -> Option<SignalsToHear> {
        new_signals_to_hear_of::<P::Handler>()
    }
    fn hear_signals(&mut self, host: &mut Host<'_, A>, kept: &mut dyn Any) {
        let takes_input: bool = self.0.takes_input();
        hear_signals_of(kept, takes_input, |event| self.0.handle(host, event));
    }
}

/// Hands `event` to the page's widgets with code (`Page::widgets`), and
/// their signals, as the page's `Handler`, to `heard`.
///
/// Returns false when the page has none, or no widget with code holds
/// the event's node: the page's handler table answers it.
fn route_to_widgets<A, H>(widgets: Option<&mut dyn WidgetSet<H>>, host: &mut Host<'_, A>, event: &Event, heard: &mut Signals<H>) -> bool {
    let Some(widgets) = widgets else { return false };
    let ui: &mut PageUi = &mut *host.ui;
    widgets.route(&mut ui.page, &mut ui.runtime, event, &mut |handler| heard.push(handler))
}

/// The widgets' `loaded` (`WidgetSet::load`), before the page's own.
///
/// WARNING: stops the program when the page's file places a widget with
/// code and the page hands over no `Widgets`: its widgets would look
/// right and do nothing.
fn load_widgets<H: HandlerName>(widgets: Option<&mut dyn WidgetSet<H>>, host: &mut Host<'_, impl Sized>, page_type: &str) {
    match widgets {
        Some(widgets) => {
            let ui: &mut PageUi = &mut *host.ui;
            widgets.load(&mut ui.page, &mut ui.runtime);
        }
        None => assert!(!H::HAS_WIDGET_CODE, "page `{page_type}` places widgets with code, and its `Page::widgets` returns none: return `Some(&mut self.widgets)`, a field of the page's generated `Widgets`"),
    }
}

/// The widgets' `frame` (`WidgetSet::frame`), before the page's own.
fn frame_widgets<A, H>(widgets: Option<&mut dyn WidgetSet<H>>, host: &mut Host<'_, A>, dt_sec: f32) {
    let Some(widgets) = widgets else { return };
    let ui: &mut PageUi = &mut *host.ui;
    widgets.frame(&mut ui.page, &mut ui.runtime, dt_sec);
}

/// The widgets' `after_layout` (`WidgetSet::after_layout`), before the
/// page's own: each node has its rectangle of this frame.
fn after_layout_widgets<A, H>(widgets: Option<&mut dyn WidgetSet<H>>, host: &mut Host<'_, A>) {
    let Some(widgets) = widgets else { return };
    let ui: &mut PageUi = &mut *host.ui;
    widgets.after_layout(&mut ui.page, &mut ui.runtime, ui.kept.rects());
}

/// Marks `IntoPage` of a `Page`.
#[doc(hidden)]
pub struct AsPage;
/// Marks `IntoPage` of a `CachedPage`.
#[doc(hidden)]
pub struct AsCachedPage;

/// What `Nav::go` takes: `Page` or `CachedPage`.
///
/// Needed so opener writes same `go` for both. `Kind` tells compiler which
/// of the two; caller never names it.
pub trait IntoPage<A, Kind> {
    /// Handler names of page's file (`Page::Handler`): the type that
    /// stands for the file, which a `ChildPage` box's name carries
    /// (`gogo_ui::ChildPageBox`).
    type Handler;
    #[doc(hidden)]
    fn into_page_object(self) -> PageBox<A>;
}

/// A `ChildPage` box of a live page (`Host::child_page_box_id`): which page,
/// and which of its boxes.
///
/// Needed so a page in another window can take a page out of that box
/// (`Nav::move_child_page_here`): a node's name says the box only to the
/// page it is on.
///
/// WARNING: good for as long as its page is alive. Once that page is closed,
/// a move from the box moves nothing.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ChildPageBoxId {
    pub(crate) page: PageId,
    pub(crate) node: NodeId,
}

/// Page on its way into a program.
#[doc(hidden)]
pub struct PageBox<A>(pub(crate) Box<dyn PageObject<A>>);

impl<A: 'static, P: Page<A>> IntoPage<A, AsPage> for P {
    type Handler = P::Handler;
    fn into_page_object(self) -> PageBox<A> {
        PageBox(Box::new(Plain::<P, P::Handler>(self, HandlerTable::new())))
    }
}

impl<A: 'static, P: CachedPage<A>> IntoPage<A, AsCachedPage> for P {
    type Handler = P::Handler;
    fn into_page_object(self) -> PageBox<A> {
        PageBox(Box::new(Cached::<P, P::Handler>(self, HandlerTable::new())))
    }
}

/// Marks `IntoPage` of a `FileOnlyPage`.
#[doc(hidden)]
pub struct AsFileOnlyPage;

/// A page made from a page file alone, with no code of its own:
/// `host.nav.go(FileOnlyPage::new(&ui::help_page::PAGE))`.
///
/// Needed by a tool that opens any page of an app by its name, picked
/// from a list while the app runs, as a gallery of pages does: a `Page`
/// names its file in its type (`Page::PAGE`), so a file picked at run
/// time has no type to write.
///
/// It shows its root when it loads, even when its file opens the root
/// hidden (a dialog's file does, and its code shows it): with no code,
/// nothing else would. It takes every touch. It is fullscreen when its
/// file says `backdrop` or its root covers the window with an opaque
/// background, else an overlay: its kind follows its picture, where a
/// `Page` says it with `const KIND`.
///
/// Gotchas: its handler names reach no code, and a widget with code in
/// its file looks right and does nothing.
pub struct FileOnlyPage {
    file: FileOnly,
    /// The arrangement of its file it starts in (`in_arrangement`);
    /// `None`: its base.
    arrangement: Option<String>,
    /// The theme variant it starts with (`with_theme_variant`); `None`:
    /// the theme's defaults.
    variant: Option<String>,
    /// The accent of its own (`with_accent`), its file's for `Some(None)`;
    /// `None`: the program's.
    accent: Option<Option<gogo_ui::Color_Straight_Srgb_4xU8_RGBA>>,
    /// It takes the state of the page it replaces (`keeping_state`).
    keeps_state: bool,
    /// Its entrances play when it shows (`without_entrances`).
    plays_entrances: bool,
    /// How many made-up rows each repeat of its file shows
    /// (`with_sample_rows`); `None`: none, as with no code.
    sample_rows: Option<usize>,
    /// The boxes marked in its first frame (`with_marks`).
    marks: Vec<(NodeId, crate::MarkLook)>,
    /// The box whose size each layout explains (`explaining`).
    explained: Option<NodeId>,
}

/// Where a `FileOnlyPage`'s picture comes from.
enum FileOnly {
    Built(&'static BuiltPage),
    /// Taken out when the page is made (`PageObject::open_page`).
    WithFiles(Option<Box<crate::page_with_files::PageWithFiles>>),
}

impl FileOnlyPage {
    /// The page of file `built`, the `PAGE` of the file's module in `ui`.
    pub fn new(built: &'static BuiltPage) -> FileOnlyPage {
        FileOnlyPage { file: FileOnly::Built(built), arrangement: None, variant: None, accent: None, keeps_state: false, plays_entrances: true, sample_rows: None, marks: Vec::new(), explained: None }
    }

    /// The page of a file compiled while the program runs, with the
    /// pictures and fonts it names: the preview of a `.gogo` file someone
    /// writes, as a tool for pages shows it. Its pictures and fonts join
    /// the program's when the page is made.
    ///
    /// Needed for a file the program was not built with: it has no `PAGE`
    /// to name, and its pictures and fonts are not the program's.
    ///
    /// ```ignore
    /// // On a thread: the compile and the reads.
    /// let compiled = gogo::compile_with(&text, &loader, CompileOptions { source_name: "menu.gogo", ..CompileOptions::default() });
    /// let page = PageWithFiles::read(compiled, &[crate_folder]);
    /// // Then, in the page that shows it:
    /// host.nav.set_child_page(NAMES.preview, FileOnlyPage::with_files(page));
    /// ```
    pub fn with_files(page: crate::page_with_files::PageWithFiles) -> FileOnlyPage {
        FileOnlyPage { file: FileOnly::WithFiles(Some(Box::new(page))), arrangement: None, variant: None, accent: None, keeps_state: false, plays_entrances: true, sample_rows: None, marks: Vec::new(), explained: None }
    }

    /// A page with no code for a picture that is open already.
    ///
    /// Needed by a program that lost the struct of the page that opened it
    /// (`live::convert`).
    ///
    /// WARNING: put it in that page's place. A page made of it panics.
    #[cfg(feature = "live")]
    pub(crate) fn with_its_file_open() -> FileOnlyPage {
        FileOnlyPage { file: FileOnly::WithFiles(None), arrangement: None, variant: None, accent: None, keeps_state: false, plays_entrances: true, sample_rows: None, marks: Vec::new(), explained: None }
    }

    /// The page, in the arrangement `name` its file declares from its
    /// first frame on, with no motion. A name the file does not declare
    /// leaves it in its base.
    ///
    /// Needed by a tool that shows a page in an arrangement and makes the
    /// page again when its file is saved: the new page keeps the pose.
    pub fn in_arrangement(mut self, name: &str) -> FileOnlyPage {
        self.arrangement = Some(name.to_string());
        self
    }

    /// The page, with the theme variant `name` from its first frame on
    /// (`Runtime::set_theme_variant`): its `theme <name> { … }` lines win
    /// over the defaults.
    ///
    /// Needed by a tool that shows a page in a variant and makes the page
    /// again when its file is saved.
    pub fn with_theme_variant(mut self, name: &str) -> FileOnlyPage {
        self.variant = Some(name.to_string());
        self
    }

    /// The page, in the accent `color` from its first frame on
    /// (`PageUi::set_accent`); with `None`, in the one its file says. The
    /// program's (`Nav::set_accent`) passes it by.
    ///
    /// Needed by a tool that shows a page of another app: the accent the person
    /// picked for the tool would be in that page too.
    pub fn with_accent(mut self, color: impl Into<Option<gogo_ui::Color_Straight_Srgb_4xU8_RGBA>>) -> FileOnlyPage {
        self.accent = Some(color.into());
        self
    }

    /// The page, taking the state of the page it replaces in its box
    /// (`Nav::set_child_page`) when both have the same boxes, as a hot
    /// reload keeps it: a slider's value, a typed text, a switch, a
    /// scroll, the arrangement. A page of other boxes starts as new.
    ///
    /// Needed by a tool that makes a page again at each save of its file:
    /// what the person did in it stays.
    pub fn keeping_state(mut self) -> FileOnlyPage {
        self.keeps_state = true;
        self
    }

    /// The page, with no `on:show` entrance played when it shows, and in a
    /// box (`Nav::set_child_page`) with no `forward_enter` of its
    /// `page_transition`: every box is in place at once.
    ///
    /// Needed by a tool that makes a page again at each save of its file
    /// and lets the person switch the entrances off.
    pub fn without_entrances(mut self) -> FileOnlyPage {
        self.plays_entrances = false;
        self
    }

    /// The page, with each box of `marks` marked from its first frame on
    /// (`PageUi::set_marks`).
    ///
    /// Needed by a tool that makes a page again as its file is typed in:
    /// a new page has no marks, and those set once it shows blink at each
    /// letter.
    pub fn with_marks(mut self, marks: Vec<(NodeId, crate::MarkLook)>) -> FileOnlyPage {
        self.marks = marks;
        self
    }

    /// The page, with the story of why `node` has its size told by each of its
    /// layouts, from the first on (`PageUi::explain_size_of`).
    ///
    /// Needed by a page that makes the box of this one as tall as what it
    /// holds: asked for once the page shows, the story comes a frame late, and
    /// the box jumps.
    pub fn explaining(mut self, node: NodeId) -> FileOnlyPage {
        self.explained = Some(node);
        self
    }

    /// The page, with `n` rows of made-up items in each `repeat` of its
    /// file from its first frame on (`Runtime::show_sample_rows`): text
    /// fields read "Title 1", "Title 2" …
    ///
    /// Needed by a tool that previews a file: with no code, a repeat has
    /// no rows, and the page shows nothing of what a row looks like.
    ///
    /// Gotcha: a repeat whose row no made-up item fits (one field read as
    /// text and as a number) shows no rows, and says nothing.
    pub fn with_sample_rows(mut self, n: usize) -> FileOnlyPage {
        self.sample_rows = Some(n);
        self
    }
}

impl<A: 'static> IntoPage<A, AsFileOnlyPage> for FileOnlyPage {
    /// No file's type: the file is picked at run time.
    type Handler = ();
    fn into_page_object(self) -> PageBox<A> {
        PageBox(Box::new(self))
    }
}

impl<A: 'static> PageObject<A> for FileOnlyPage {
    fn open_page(&mut self, reload: &mut Reloader, assets: &mut crate::pages::UiAssets) -> gogo_ui::Page {
        match &mut self.file {
            FileOnly::Built(built) => reload.open(built),
            FileOnly::WithFiles(page) => page.take().expect("a page is made once from its compiled file").into_page(assets),
        }
    }
    fn page_type(&self) -> TypeId {
        TypeId::of::<FileOnlyPage>()
    }
    #[cfg(any(debug_assertions, feature = "live"))]
    fn page_type_name(&self) -> &'static str {
        std::any::type_name::<FileOnlyPage>()
    }
    fn is_cached_page(&self) -> bool {
        false
    }
    fn stays_cached(&self, _app: &A) -> bool {
        false
    }
    fn kind(&self, ui: &PageUi) -> PageKind {
        if ui.page.has_backdrop || ui.covers_viewport() { PageKind::Fullscreen } else { PageKind::Overlay }
    }
    fn takes_every_touch(&self) -> bool {
        true
    }
    fn hints_preload(&self) -> bool {
        false
    }
    fn keeps_state(&self) -> bool {
        self.keeps_state
    }
    fn plays_entrances(&self) -> bool {
        self.plays_entrances
    }
    fn before_draw(&mut self, _host: &mut Host<'_, A>, _gpu: &mut PageGpu<'_>) {}
    fn draw_surface(&self, _app: &A, _surface: CommandSurface, _out: &mut SurfaceCommands<'_>) {}
    #[cfg(feature = "gpu")]
    fn draw_surface_gpu(&self, _app: &A, _surface: gogo_ui::GpuSurface, _target: &mut gogo_wgpu::SurfaceTarget<'_, '_>, _place: &gogo_wgpu::SurfacePlace) {}
    /// Never: it has no code that draws.
    #[cfg(feature = "gpu")]
    fn has_surface_changed(&mut self, _app: &A, _surface: gogo_ui::GpuSurface) -> bool {
        false
    }
    fn show(&mut self, _host: &mut Host<'_, A>) {}
    fn covered(&mut self, _host: &mut Host<'_, A>) {}
    fn read_handler_names(&mut self, _ui: &PageUi) {}
    fn handle(&mut self, _host: &mut Host<'_, A>, _event: &Event) {}
    fn loaded(&mut self, host: &mut Host<'_, A>) {
        let ui: &mut PageUi = &mut *host.ui;
        ui.runtime.set_visible(&mut ui.page, NodeId::new(0), true);
        // An error: no made-up item fits a row; that repeat shows none.
        if let Some(n) = self.sample_rows {
            let _ = ui.runtime.show_sample_rows(&mut ui.page, n);
        }
        if let Some(variant) = &self.variant {
            ui.runtime.set_theme_variant(&ui.page, variant);
        }
        if let Some(accent) = self.accent {
            ui.set_accent(accent);
        }
        let declared: Option<usize> = self.arrangement.as_deref().and_then(|name| ui.page.arrangements.iter().position(|id| ui.page.str(*id) == name));
        if let Some(at) = declared {
            ui.runtime.go_instant_id(gogo_ui::ArrangementId::from_index(at));
        }
        ui.set_marks(&self.marks);
        // `None` leaves what the page before this one explained (`keeping_state`).
        if self.explained.is_some() {
            ui.explain_size_of(self.explained);
        }
    }
    fn frame(&mut self, _host: &mut Host<'_, A>, _dt_sec: f32) {}
    fn needs_frames(&mut self, _app: &A) -> bool {
        false
    }
    fn after_layout(&mut self, _host: &mut Host<'_, A>) {}
    fn arrived(&mut self, _host: &mut Host<'_, A>) {}
    fn left(&mut self, _host: &mut Host<'_, A>) {}
    fn out_for_replay(&mut self, _host: &mut Host<'_, A>) {}
    fn language_changed(&mut self, _host: &mut Host<'_, A>) {}
    fn screen_changed(&mut self, _host: &mut Host<'_, A>) {}
    fn window_closing(&mut self, _host: &mut Host<'_, A>) {}
    fn window_dropped_here(&mut self, _host: &mut Host<'_, A>, _window: &WindowName, _at: gogo_ui::PointEpx) {}
    fn window_held_here(&mut self, _host: &mut Host<'_, A>, _window: &WindowName, _at: Option<gogo_ui::PointEpx>) -> bool {
        false
    }
    fn paused(&mut self, _host: &mut Host<'_, A>) {}
    fn resumed(&mut self, _host: &mut Host<'_, A>) {}
    fn may_close(&mut self, _host: &mut Host<'_, A>) -> bool {
        true
    }
    fn quitting(&mut self, _host: &mut Host<'_, A>) {}
    fn focus_lost(&mut self, _host: &mut Host<'_, A>) {}
    fn memory_low(&mut self, _host: &mut Host<'_, A>) {}
    fn shortcut(&mut self, _host: &mut Host<'_, A>, _key: gogo_ui::input::Key, _mods: gogo_ui::input::Mods) -> bool {
        false
    }
    fn back(&mut self, _host: &mut Host<'_, A>) -> Back {
        Back::Leave
    }
    fn back_closed_popup(&mut self, _host: &mut Host<'_, A>) {}
    fn image_picked(&mut self, _host: &mut Host<'_, A>, _image: Option<PickedImage>) {}
    fn image_saved(&mut self, _host: &mut Host<'_, A>, _saved: Result<SavedImage, SaveFailure>) {}
    fn files_changed(&mut self, _host: &mut Host<'_, A>, _changed: &[PathBuf]) {}
    fn folder_picked(&mut self, _host: &mut Host<'_, A>, _folder: Option<PathBuf>) {}
    fn file_picked(&mut self, _host: &mut Host<'_, A>, _file: Option<PathBuf>) {}
    fn text_pasted(&mut self, _host: &mut Host<'_, A>, _text: Option<String>) {}
    fn picture_pasted(&mut self, _host: &mut Host<'_, A>, _picture: Picture) {}
    fn files_given(&mut self, _host: &mut Host<'_, A>, _files: &[PathBuf]) -> bool {
        false
    }
    fn group_loaded(&mut self, _host: &mut Host<'_, A>, _group: LoadGroup) {}
    fn reopened(&mut self, _fresh: Box<dyn Any>) {}
    fn into_page(self: Box<Self>) -> Box<dyn Any> {
        self
    }
    fn page(&self) -> &dyn Any {
        self
    }
    fn page_mut(&mut self) -> &mut dyn Any {
        self
    }
    fn new_signals_to_hear(&self) -> Option<SignalsToHear> {
        None
    }
    fn hear_signals(&mut self, _host: &mut Host<'_, A>, _kept: &mut dyn Any) {}
}

/// Makes the page a box shows under a key that it keeps no page for
/// (`Nav::show_child_page`).
pub(crate) type MakePage<A> = Box<dyn FnOnce() -> Box<dyn PageObject<A>>>;

/// What a page asked for during a call. Program carries it out when call
/// returns.
pub(crate) enum Request<A> {
    /// Page to open over page on screen, or in the box `asker` is in
    /// (`open_pages_inside=true`). `asker`: page that asks.
    Go { page: Box<dyn PageObject<A>>, asker: Option<PageId> },
    /// Page to open in place of page on screen, or of the page the box
    /// `asker` is in shows.
    Replace { page: Box<dyn PageObject<A>>, asker: Option<PageId> },
    /// One step back in the window `asker` is in.
    Back { asker: Option<PageId> },
    /// Page to open in box `node` of page `parent`, over the page it shows.
    OpenInside { parent: PageId, node: NodeId, page: Box<dyn PageObject<A>> },
    /// Box `node` of page `parent` to go back to its own page.
    BackToFirst { parent: PageId, node: NodeId },
    /// Page `asker` to play its `page_transition` again where it
    /// stands, or the page on top in its box `node`.
    ReplayPageTransition { asker: PageId, node: Option<NodeId>, direction: PageDirection },
    Preload(Box<dyn PageObject<A>>),
    /// Page to add as a layer above every page.
    Layer { page: Box<dyn PageObject<A>>, asker: Option<PageId> },
    /// Page to make the program's backdrop page.
    Backdrop { page: Box<dyn PageObject<A>>, asker: Option<PageId> },
    /// Page to make a child page of page `parent`, in its box `node`.
    SetChildPage { parent: PageId, node: NodeId, page: Box<dyn PageObject<A>> },
    /// Child page to take out of box `node` of page `parent`.
    RemoveChildPage { parent: PageId, node: NodeId },
    /// Page to show in box `node` of page `parent`: the one the box
    /// keeps under `key`, else one `make` makes.
    ShowChildPage { parent: PageId, node: NodeId, key: ItemKey, make: MakePage<A> },
    /// Page to free that box `node` of page `parent` keeps under `key`.
    CloseChildPage { parent: PageId, node: NodeId, key: ItemKey },
    /// Page that box `from` keeps under `key` to move into box `node` of
    /// page `parent`.
    MoveChildPageHere { parent: PageId, node: NodeId, from: ChildPageBoxId, key: ItemKey, as_key: ItemKey },
    /// Page for page `keeper` to keep off screen, laid out for `size`.
    KeepOffScreen { keeper: PageId, handle: OffScreenPage, page: Box<dyn PageObject<A>>, size: SizeEpx },
    /// Ads on or off for the whole program.
    #[cfg(feature = "ads")]
    AdsEnabled(bool),
    /// Theme variant for every page (`Nav::set_theme_variant`).
    ThemeVariant(String),
    /// Accent for every page (`Nav::set_accent`).
    Accent(Option<gogo_ui::Color_Straight_Srgb_4xU8_RGBA>),
    /// Which motion the program plays (`Nav::set_motion_settings`).
    MotionSettings(MotionSettings),
    /// What a tool turns on top of the blocks' numbers
    /// (`Nav::set_page_transition_tuning`).
    PageTransitionTuning(crate::PageTransitionTuning),
    /// How windows are painted while somebody looks for a mistake
    /// (`Nav::set_debug_painting`).
    DebugPainting(crate::DebugPainting),
    /// Window `name` to open with the page `make` gives, or to come to the
    /// front when it is open (`Nav::show_window`).
    ShowWindow { asker: Option<PageId>, name: WindowName, options: WindowOptions, make: MakePage<A> },
    /// Window `name` to close (`Nav::close_window`).
    CloseWindow { name: WindowName },
    /// Window `name` to move with the pointer that is down in it
    /// (`Nav::move_window_with_pointer`).
    MoveWindowWithPointer { name: WindowName },
    /// The window that shows the pane `pane` of page `page` to come to the
    /// front (`Nav::bring_pane_window_to_front`).
    BringPaneWindowToFront { page: PageId, pane: NodeId },
}

impl<A> Request<A> {
    /// The page whose window the request is carried out in. `None`: the
    /// window whose turn it is.
    ///
    /// Needed because a page may ask while another window has the turn: a
    /// page told that files changed, a page another window's page called.
    pub(crate) fn asker(&self) -> Option<PageId> {
        match self {
            Request::Go { asker, .. } | Request::Replace { asker, .. } | Request::Back { asker } | Request::Layer { asker, .. } | Request::Backdrop { asker, .. } | Request::ShowWindow { asker, .. } => *asker,
            Request::OpenInside { parent, .. } | Request::BackToFirst { parent, .. } | Request::SetChildPage { parent, .. } | Request::RemoveChildPage { parent, .. } | Request::ShowChildPage { parent, .. } | Request::CloseChildPage { parent, .. } | Request::MoveChildPageHere { parent, .. } => Some(*parent),
            Request::ReplayPageTransition { asker, .. } | Request::BringPaneWindowToFront { page: asker, .. } => Some(*asker),
            Request::KeepOffScreen { keeper, .. } => Some(*keeper),
            _ => None,
        }
    }
}

/// Opens another page, asks for back.
pub struct Nav<A = ()> {
    pub(crate) requests: Vec<Request<A>>,
    pub(crate) is_page_cache_enabled: bool,
    /// Page whose function is running now. `None` between calls.
    pub(crate) caller: Option<PageId>,
    /// Handle the next page kept off screen gets.
    next_off_screen_page: u32,
    /// True from a page's call into another page (`Host::with_page`)
    /// until program has laid out what that call wrote.
    pub(crate) did_page_call_another: bool,
    /// True once the running function, or one it called in another page, gave
    /// a node the keyboard (`Host::focus`). Read by `Host::call_other_page`
    /// alone.
    ///
    /// Needed so a page that calls into another page lets go of the keyboard
    /// when that page takes it: a page whose function runs is in no slot
    /// `Host::focus` can reach.
    is_keyboard_taken: bool,
    /// True while a signal of a page waits for the page that gets it
    /// (`Host::emit`).
    pub(crate) has_signals_to_hear: bool,
    /// Theme variant every page shows (`Program::set_theme_variant`),
    /// `""` for the files' defaults.
    pub(crate) theme_variant: String,
    /// Accent every page shows (`Program::set_accent`), `None` for the
    /// files' own.
    pub(crate) accent: Option<gogo_ui::Color_Straight_Srgb_4xU8_RGBA>,
    /// Which motion the program plays (`Program::set_motion_settings`).
    pub(crate) motion_settings: MotionSettings,
    /// What a tool turns on top of the `page_transition` blocks' numbers
    /// (`Program::set_page_transition_tuning`).
    pub(crate) page_transition_tuning: crate::PageTransitionTuning,
    /// How windows are painted while somebody looks for a mistake
    /// (`Program::set_debug_painting`).
    pub(crate) debug_painting: crate::DebugPainting,
    /// While a page's handler hears `on:pane_from_outside=`: the page the
    /// panes are of, and the keys of their rows there
    /// (`Host::with_page_of_outside_panes`). `None` at every other time.
    /// In a box: one pointer wide while nothing waits.
    pub(crate) panes_from_outside: Option<Box<(PageId, Vec<gogo_ui::dock::OutsidePane>)>>,
    /// While a page's handler hears `on:drag_out=`: a pointer is down that can
    /// drag a pane (`Host::drag_as_pane`).
    pub(crate) is_dragged_out: bool,
    /// What that handler asked for, until it returned.
    pub(crate) pane_drag: Option<Box<crate::program::AskedPaneDrag>>,
}

impl<A: 'static> Nav<A> {
    /// True when a page's function left something for program to do
    /// before pages are laid out: a request, a call into another page,
    /// a signal for another page.
    pub(crate) fn has_asked(&self) -> bool {
        !self.requests.is_empty() || self.did_page_call_another || self.has_signals_to_hear
    }

    pub(crate) fn new() -> Nav<A> {
        Nav { requests: Vec::new(), is_page_cache_enabled: true, caller: None, next_off_screen_page: 0, did_page_call_another: false, is_keyboard_taken: false, has_signals_to_hear: false, theme_variant: String::new(), accent: None, motion_settings: MotionSettings::default(), page_transition_tuning: crate::PageTransitionTuning::default(), debug_painting: crate::DebugPainting::default(), panes_from_outside: None, is_dragged_out: false, pane_drag: None }
    }

    /// Opens `page` over page on screen. Back returns to page that asked.
    ///
    /// `page` is in place at once, unless its file's `page_transition`
    /// says how it comes: its `forward_enter` plays as it opens, its
    /// `back_exit` as it leaves, its `forward_exit` when a fullscreen
    /// page opens over it, its `back_enter` when that page leaves.
    ///
    /// Cached `CachedPage` shows again same view, and takes `page` over in
    /// its `reopened`.
    ///
    /// It covers the window, unless the page that asks is in a `ChildPage`
    /// box that says `open_pages_inside=true`, however deep: `page` then
    /// opens in that box, over what the box shows, and what is beside the
    /// box stays: a title bar with tabs, a bar at the bottom. Nothing in
    /// the asking page says which: the same page opens the same way in a
    /// window and on a phone. A `PageKind::Overlay` covers the window all
    /// the same: a question is asked over all of it.
    pub fn go<P: IntoPage<A, Kind>, Kind>(&mut self, page: P) {
        self.requests.push(Request::Go { page: page.into_page_object().0, asker: self.caller });
    }

    /// Opens `page` in place of page on screen: that page leaves,
    /// `page` comes in. Back from `page` returns to page under both.
    ///
    /// Needed for a dialog that leads to another: user then closes one
    /// dialog, not a pile of them.
    ///
    /// Page on screen is not asked (`Page::back` is not called): user
    /// made no back request. Its `left` is called when it is off screen.
    ///
    /// Asked by a page in a box that says `open_pages_inside=true`, it is
    /// the page that box shows that leaves, as with `go`.
    pub fn replace<P: IntoPage<A, Kind>, Kind>(&mut self, page: P) {
        self.requests.push(Request::Replace { page: page.into_page_object().0, asker: self.caller });
    }

    /// Adds `page` as a layer: always there, drawn above every page of
    /// the back stack and above layers added before it. For what any
    /// page may show over itself: a toast, a progress bar.
    ///
    /// Layer takes a touch on its own nodes only: a touch beside them
    /// goes to the page under it, whatever layer's `TAKES_EVERY_TOUCH`
    /// says. Back is not asked of it. It lives as long as the program.
    /// Another page reaches it with `Host::with_page`.
    ///
    /// A node of it that takes touches, shown over a field that holds the
    /// caret, takes that caret (a dialog's dark sheet): the field commits,
    /// as when a page opens over its page.
    pub fn add_layer<P: IntoPage<A, Kind>, Kind>(&mut self, page: P) {
        self.requests.push(Request::Layer { page: page.into_page_object().0, asker: self.caller });
    }

    /// Makes `page` the program's backdrop page: what is behind every
    /// page (a painting, a game's world). It is outside the back stack,
    /// and lives as long as the program.
    ///
    /// A page whose file says `backdrop` (`page { backdrop  View root
    /// { … } }`) is drawn on it: program draws backdrop page once,
    /// still, at the bottom, and no page between the two. Backdrop page
    /// is not drawn while no drawn page says `backdrop`. A touch reaches
    /// backdrop page through a page on it that says `TAKES_EVERY_TOUCH
    /// = false`, where that page's nodes do not take it.
    ///
    /// Back is not asked of it. Another page reaches it with `Host::with_page`. A
    /// second call frees the backdrop page before and takes `page`.
    pub fn set_backdrop<P: IntoPage<A, Kind>, Kind>(&mut self, page: P) {
        self.requests.push(Request::Backdrop { page: page.into_page_object().0, asker: self.caller });
    }

    /// Makes `page` a child page of the page that asks, in its box
    /// `node`. Child page is laid out in that box's rectangle. It is a
    /// page like any other: its own file, its own struct, its own
    /// handlers.
    ///
    /// Child page is drawn at its box's place in parent page's file:
    /// over the box and over what the file writes before it, under what
    /// the file writes after it. A touch follows the same order: a
    /// button written after the box takes a press on it, child page
    /// takes a press beside that button.
    ///
    /// Needed for a part several pages share (a tool strip), for a part
    /// one page shows several of, and for a part made later than its
    /// page, or not at every run (a dialog made once the program is
    /// idle, a splash of the first run).
    ///
    /// Child page lives until its parent page is freed, until another
    /// page is set in same box, or until `remove_child_page`. It shows and
    /// hides with its parent page and with its box: a box that is gone
    /// or hidden draws no child page, and that page takes no touch, gets
    /// no `frame` and is not asked `needs_frames`; it hears `covered`
    /// when its box stops being drawn and `show` when it is drawn again,
    /// and stays laid out, so it shows at once. It
    /// moves and fades with its box. A box above its box that clips or
    /// turns what it holds clips and turns child page too; its own box's
    /// clip and turn do not reach it.
    ///
    /// A `ChildPage` box whose line names its page's file
    /// (`ChildPage welcome page="welcome.gogo"`) takes only a page of
    /// that file: any other does not compile. A box that names none,
    /// and any other node, takes any page.
    ///
    /// WARNING: panics when no page's function is running: only a page
    /// has child pages.
    pub fn set_child_page<P: IntoPage<A, Kind>, Kind>(&mut self, node: impl ChildPageName<P::Handler>, page: P) {
        let parent: PageId = self.caller.expect("`Nav::set_child_page` is for a page's own function (`loaded`, `show`, `handle`): no page is running now");
        self.requests.push(Request::SetChildPage { parent, node: node.child_page_box(), page: page.into_page_object().0 });
    }

    /// Takes the child page out of box `node` of the page that asks, and
    /// frees it, with its own child pages. Child page's `left` is called
    /// first. Does nothing when the box holds no child page. A box that
    /// keeps several pages (`show_child_page`) lets go of them all.
    ///
    /// Needed for a part a page shows once and never again: a splash of
    /// the first run costs nothing after its tap, and nothing at a run
    /// that does not show it.
    ///
    /// WARNING: panics when no page's function is running: only a page
    /// has child pages.
    pub fn remove_child_page(&mut self, node: impl gogo_ui::NodeName) {
        let parent: PageId = self.caller.expect("`Nav::remove_child_page` is for a page's own function (`loaded`, `show`, `handle`): no page is running now");
        self.requests.push(Request::RemoveChildPage { parent, node: node.node() });
    }

    /// Shows, in box `node` of the page that asks, the page the box
    /// keeps under `key`; when it keeps none, `make` makes it. The page
    /// the box showed before stays kept, asleep: a box holds a page a
    /// key and shows one of them. For tabs: one box beside the `Tabs`,
    /// a page a tab.
    ///
    /// ```text
    /// Handler::TabPicked(Tab::Home) => host.nav.show_child_page(NAMES.content, "home", HomePage::default),
    /// Handler::TabPicked(Tab::Open(key)) => {
    ///     let project: ProjectId = self.project_of(&key);
    ///     host.nav.show_child_page(NAMES.content, key, move || ProjectPage::new(project));
    /// }
    /// ```
    ///
    /// Needed so a tab picked again is as it was left: its scroll place,
    /// a text half typed, its own child pages. Made again each pick
    /// (`set_child_page`), a page shows from its start.
    ///
    /// A page asleep costs no frame: it is not laid out, not drawn, and
    /// gets no `frame`, no `needs_frames`, no `after_layout`, no touch
    /// and no key. It still hears what every live page hears (`paused`,
    /// `quitting`, `focus_lost`, `memory_low`, `language_changed`). It
    /// hears `covered` as it goes asleep, after its field let go of the
    /// caret, and `show` when it is picked again: `show` is where it
    /// writes what the program's state got meanwhile. Work that must go
    /// on while its tab is hidden belongs in the program's state
    /// (`App::frame`), not in the page.
    ///
    /// When the OS says memory is short the program frees every page
    /// asleep, after its `left`. A page whose type is listed
    /// (`Program::restorable`) is saved first (`Restorable::save`) and
    /// made again from that at its next pick (`Restorable::restore`);
    /// any other is made again by `make`.
    ///
    /// `make` runs once this function has returned, and only when the
    /// box keeps no page under `key`. A page `set_child_page` put into
    /// the box is freed first.
    ///
    /// WARNING: panics when no page's function is running: only a page
    /// has child pages.
    pub fn show_child_page<P: IntoPage<A, Kind>, Kind>(&mut self, node: impl ChildPageName<P::Handler>, key: impl Into<ItemKey>, make: impl FnOnce() -> P + 'static) {
        let parent: PageId = self.caller.expect("`Nav::show_child_page` is for a page's own function (`loaded`, `show`, `handle`): no page is running now");
        self.requests.push(Request::ShowChildPage { parent, node: node.child_page_box(), key: key.into(), make: Box::new(move || make().into_page_object().0) });
    }

    /// Frees the page that box `node` of the page that asks keeps under
    /// `key`, shown or asleep, with its own child pages. The page's
    /// `left` is called first. Does nothing when the box keeps no page
    /// under `key`.
    ///
    /// Needed when a tab closes: its page, and what the program saved of
    /// it when memory was short, are gone. A box whose shown page was
    /// closed shows nothing until the next `show_child_page`.
    ///
    /// WARNING: panics when no page's function is running: only a page
    /// has child pages.
    pub fn close_child_page(&mut self, node: impl gogo_ui::NodeName, key: impl Into<ItemKey>) {
        let parent: PageId = self.caller.expect("`Nav::close_child_page` is for a page's own function (`loaded`, `show`, `handle`): no page is running now");
        self.requests.push(Request::CloseChildPage { parent, node: node.node(), key: key.into() });
    }

    /// Moves into box `node` of the page that asks the page that box `from`
    /// keeps under `key` (`show_child_page`), alive: its struct, its nodes,
    /// its scroll place, the pages opened over it and its own child pages.
    /// `from` is a box of any page, in this window or in another one. The box
    /// here keeps the page under `key` from then on, asleep:
    /// `show_child_page(node, key, ..)` shows it, and makes none.
    ///
    /// Needed for a tab that goes to another strip, or out into a window of
    /// its own: what it shows is not made again, so a terminal keeps its
    /// program and a text its caret's place.
    ///
    /// The page hears `covered` where it was, when it showed there, and
    /// `show` when the box here shows it. Its fields let go of the keyboard.
    /// The box it left shows nothing until its next `show_child_page`.
    ///
    /// Nothing moves when `from` keeps no page under `key`, when the box here
    /// keeps one under `key` already, or when the page would move into
    /// itself.
    ///
    /// WARNING: panics when no page's function is running: only a page
    /// has child pages.
    pub fn move_child_page_here(&mut self, node: impl gogo_ui::NodeName, from: ChildPageBoxId, key: impl Into<ItemKey>) {
        let key: ItemKey = key.into();
        self.move_child_page_here_as(node, from, key.clone(), key);
    }

    /// As `move_child_page_here`, and the box here keeps the page under
    /// `as_key`, not under the `key` it had in `from`.
    ///
    /// Needed where the two boxes call one thing by two keys: a file is
    /// `src/main.rs` in its own project's page, and its full path in the
    /// page of another project.
    ///
    /// WARNING: panics when no page's function is running.
    pub fn move_child_page_here_as(&mut self, node: impl gogo_ui::NodeName, from: ChildPageBoxId, key: impl Into<ItemKey>, as_key: impl Into<ItemKey>) {
        let parent: PageId = self.caller.expect("`Nav::move_child_page_here` is for a page's own function (`loaded`, `show`, `handle`): no page is running now");
        self.requests.push(Request::MoveChildPageHere { parent, node: node.node(), from, key: key.into(), as_key: as_key.into() });
    }

    /// Opens `page` in box `node` of the page that asks, over the page the
    /// box shows, which is under it: back goes there. As `go` from a page
    /// in a box that says `open_pages_inside=true`, for the page the box
    /// is on: a button of its title bar that opens a page under the bar.
    ///
    /// Each page `show_child_page` keeps has its own pages over it: with
    /// another key shown and this one again, `page` is there as it was
    /// left. In a box that shows nothing `page` is the box's own, as
    /// `set_child_page` sets one. A `PageKind::Overlay` opened so covers the
    /// box alone.
    ///
    /// WARNING: panics when no page's function is running: only a page
    /// has child pages.
    pub fn open_inside<P: IntoPage<A, Kind>, Kind>(&mut self, node: impl gogo_ui::NodeName, page: P) {
        let parent: PageId = self.caller.expect("`Nav::open_inside` is for a page's own function (`loaded`, `show`, `handle`): no page is running now");
        self.requests.push(Request::OpenInside { parent, node: node.node(), page: page.into_page_object().0 });
    }

    /// Box `node` of the page that asks shows its own page again: the pages
    /// opened over it leave, the topmost as back has it leave, the others
    /// unseen. None of them is asked. Does nothing when none is open.
    ///
    /// Needed for a press on the tab that is picked already, which goes to
    /// the start of that tab, as on a phone.
    ///
    /// WARNING: panics when no page's function is running: only a page
    /// has child pages.
    pub fn back_to_first(&mut self, node: impl gogo_ui::NodeName) {
        let parent: PageId = self.caller.expect("`Nav::back_to_first` is for a page's own function (`loaded`, `show`, `handle`): no page is running now");
        self.requests.push(Request::BackToFirst { parent, node: node.node() });
    }

    /// The page that asks plays its `page_transition` again where it
    /// stands: it leaves by its exit slot of `direction`, hears
    /// `Page::out_for_replay`, then comes in by its enter slot of
    /// `direction`. No page is opened or closed, and no page under it
    /// shows meanwhile.
    ///
    /// Needed by a page that changes what it shows as a whole, a photo
    /// to the next one (forward) or the one before (back), and by a
    /// "play it again" button.
    ///
    /// A transition that still plays ends first, as for a new open.
    /// With an empty exit slot only the enter plays; a page with no
    /// `page_transition` stands still and hears `out_for_replay` at
    /// once. No shared item flies.
    ///
    /// WARNING: panics when no page's function is running.
    pub fn replay_page_transition(&mut self, direction: PageDirection) {
        let asker: PageId = self.caller.expect("`Nav::replay_page_transition` is for a page's own function (`loaded`, `show`, `handle`): no page is running now");
        self.requests.push(Request::ReplayPageTransition { asker, node: None, direction });
    }

    /// As `replay_page_transition`, for the page on top in box `node` of
    /// the page that asks: a button of a title bar plays again the page
    /// under the bar. Does nothing for a box that shows no page.
    ///
    /// WARNING: panics when no page's function is running: only a page
    /// has child pages.
    pub fn replay_page_transition_inside(&mut self, node: impl gogo_ui::NodeName, direction: PageDirection) {
        let asker: PageId = self.caller.expect("`Nav::replay_page_transition_inside` is for a page's own function (`loaded`, `show`, `handle`): no page is running now");
        self.requests.push(Request::ReplayPageTransition { asker, node: Some(node.node()), direction });
    }

    /// Keeps `page` off screen for the page that asks. `page` is a page
    /// like any other (its own file, its own struct, `show`, `frame`,
    /// `after_layout`), laid out for `size` at one pixel
    /// per epx. No screen shows it and no finger reaches it: the asking
    /// page draws it, or one node of it, into a texture when it wants
    /// (`PageGpu::draw_to_texture`, in `Page::before_draw`).
    ///
    /// Needed for a picture made of nodes that no screen shows: art
    /// drawn into a collage at the size of the saved file, a panel a
    /// game shows on a wall of its world.
    ///
    /// Kept page lives until the asking page is freed. Its `frame` is
    /// called, and it is laid out, in the frames in which the asking
    /// page is drawn. Another page writes into it with `Host::with_page`. Its
    /// `before_draw` is not called, and a child page of it is not
    /// drawn with it.
    ///
    /// WARNING: panics when no page's function is running: only a page
    /// keeps a page.
    ///
    /// Returns the name the asking page draws it by. Page is made once
    /// the running function returns, and laid out at next frame: drawn
    /// before that, it draws nothing.
    pub fn keep_off_screen<P: IntoPage<A, Kind>, Kind>(&mut self, page: P, size: SizeEpx) -> OffScreenPage {
        let keeper: PageId = self.caller.expect("`Nav::keep_off_screen` is for a page's own function (`loaded`, `show`, `handle`): no page is running now");
        let handle: OffScreenPage = OffScreenPage(self.next_off_screen_page);
        self.next_off_screen_page += 1;
        self.requests.push(Request::KeepOffScreen { keeper, handle, page: page.into_page_object().0, size });
        handle
    }

    /// Asks for back, as back key does: page on screen answers first
    /// (`Page::back`), or the page opened last in a box of it, when one is.
    ///
    /// Needed for back button on a page: same road as the key, so both do
    /// same thing on every page.
    ///
    /// WARNING: a Popup that shows takes this request, as it takes the
    /// key's (`Page::back_closed_popup`). Page that must leave closes
    /// its Popups first.
    pub fn back(&mut self) {
        self.requests.push(Request::Back { asker: self.caller });
    }

    /// Shows the window named `name`: opens it with the page `make` gives,
    /// or brings it to the front when it is open. `make` then does not run.
    ///
    /// Needed for a page beside the window the person works in: settings
    /// whose changes show in that window at once, a tool's own window.
    ///
    /// The window's pages are in the same program: they have the same
    /// `host.app`, and `Host::with_page` reaches them. A page's calls mean
    /// its own window: `Nav::go` and `Nav::back` in the new window leave the
    /// first one's pages alone, `Platform::close_window` closes the new one.
    /// Back on the window's first page closes it.
    ///
    /// Where the program has one window alone (a phone, a PC whose GPU was
    /// refused), the page opens over the page that asks, as `Nav::go` opens
    /// one.
    ///
    /// `make` runs once this function has returned.
    pub fn show_window<P: IntoPage<A, Kind>, Kind>(&mut self, name: WindowName, options: WindowOptions, make: impl FnOnce() -> P + 'static) {
        self.requests.push(Request::ShowWindow { asker: self.caller, name, options, make: Box::new(move || make().into_page_object().0) });
    }

    /// Closes the window named `name`, as its own close button does, without
    /// asking its pages (`Page::may_close`). Each of its pages hears `left`.
    /// Does nothing when no such window is open.
    pub fn close_window(&mut self, name: &WindowName) {
        self.requests.push(Request::CloseWindow { name: name.clone() });
    }

    /// Moves the window named `name` with the pointer that holds a button
    /// down in it, until the button lifts: as a window does that opened
    /// under the pointer (`WindowOptions::held_at`). The press ends for the
    /// pages: no lift comes.
    ///
    /// Needed for a window the person drags by something in it that is no
    /// title bar, as a window of tabs by its one tab. Let go over another
    /// window, the pages there hear `Page::window_dropped_here`.
    ///
    /// Does nothing for the program's first window, when no such window is
    /// open, and on a system that moves no window with the pointer (all but
    /// Windows).
    pub fn move_window_with_pointer(&mut self, name: &WindowName) {
        self.requests.push(Request::MoveWindowWithPointer { name: name.clone() });
    }

    /// Brings the window to the front in which the pane `pane` of this
    /// page's Dock shows: a window of its own that the person dragged the
    /// pane into (`can_drag_pane_to_new_window=`). A window made small comes
    /// back to its size.
    ///
    /// Needed where a press elsewhere means that pane, as a press on the
    /// row of a file whose pane is in such a window: the window may lie
    /// behind others, and the person would see nothing happen.
    ///
    /// Does nothing for a pane that shows in its Dock, and where the program
    /// has one window alone.
    ///
    /// WARNING: panics when no page's function is running.
    pub fn bring_pane_window_to_front(&mut self, pane: impl gogo_ui::NodeName) {
        let page: PageId = self.caller.expect("`Nav::bring_pane_window_to_front` is for a page's own function (`loaded`, `show`, `handle`): no page is running now");
        self.requests.push(Request::BringPaneWindowToFront { page, pane: pane.node() });
    }

    /// Shows every page in the theme variant `variant`, as
    /// `Program::set_theme_variant` does, once the running function
    /// returns: `"dark"` shows what each file's `theme dark { … }` writes,
    /// `""` the files' defaults. Every page made later starts in it.
    ///
    /// Needed for an app's dark mode: one call from a settings page turns
    /// the pages alive and the ones opened later. A page that picked its
    /// own (`PageUi::set_theme_variant`) keeps it.
    pub fn set_theme_variant(&mut self, variant: &str) {
        self.requests.push(Request::ThemeVariant(variant.to_string()));
    }

    /// Shows every page in the accent `color`, as `Program::set_accent` does,
    /// once the running function returns: all that says `accent` in the pages'
    /// files, and gogo's own switches, sliders and marks. `None` goes back to
    /// the color each file says. Every page made later starts in it.
    ///
    /// Needed for an accent the person picks on a settings page: one call
    /// colors the pages alive and the ones opened later. A page that picked its
    /// own (`PageUi::set_accent`) keeps it.
    ///
    /// Gotcha: it stays while the program runs. Save the pick with the app's
    /// settings, and set it again at start.
    pub fn set_accent(&mut self, color: impl Into<Option<gogo_ui::Color_Straight_Srgb_4xU8_RGBA>>) {
        self.requests.push(Request::Accent(color.into()));
    }

    /// Says which motion the program plays, as
    /// `Program::set_motion_settings` does, once the running function
    /// returns: page transitions, every other anim, each on, off or as
    /// the device's OS asks.
    ///
    /// Needed for an app's own Settings page: a person who gets sick
    /// from motion turns it off there, and one who likes how pages turn
    /// keeps that and turns the rest off.
    ///
    /// ```ignore
    /// host.nav.set_motion_settings(MotionSettings { other_anims: MotionSetting::Off, ..host.nav.motion_settings() });
    /// ```
    pub fn set_motion_settings(&mut self, settings: MotionSettings) {
        self.requests.push(Request::MotionSettings(settings));
    }

    /// Which motion the program plays: the last settings carried out,
    /// not ones asked for in the running function. Both kinds are
    /// `MotionSetting::On` until the program says otherwise.
    pub fn motion_settings(&self) -> MotionSettings {
        self.motion_settings
    }

    /// Shows how the program's windows are painted (`DebugPainting`), as
    /// `Program::set_debug_painting` does, once the running function returns.
    ///
    /// Needed by a debug view of the program, turned on and off while it runs:
    ///
    /// ```ignore
    /// host.nav.set_debug_painting(DebugPainting { flash_repaints: true, ..host.nav.debug_painting() });
    /// ```
    pub fn set_debug_painting(&mut self, painting: crate::DebugPainting) {
        self.requests.push(Request::DebugPainting(painting));
    }

    /// How the program's windows are painted: the last one carried out, not
    /// one asked for in the running function.
    pub fn debug_painting(&self) -> crate::DebugPainting {
        self.debug_painting
    }

    /// Turns two numbers of every `page_transition` block the program
    /// plays, on top of what the blocks write, as
    /// `Program::set_page_transition_tuning` does, once the running
    /// function returns: how far apart the items start, and how wide the
    /// camera sees a box that turns. The next slot played shows it.
    ///
    /// Needed by a lab's sliders: a person who does not read the file
    /// tries a wider stagger or a flatter turn. A program's own look
    /// belongs in its file (`stagger_by=`, `field_of_view=`).
    pub fn set_page_transition_tuning(&mut self, tuning: crate::PageTransitionTuning) {
        self.requests.push(Request::PageTransitionTuning(tuning));
    }

    /// The tuning carried out last (`set_page_transition_tuning`): one as
    /// written and the blocks' own view until the program says
    /// otherwise.
    pub fn page_transition_tuning(&self) -> crate::PageTransitionTuning {
        self.page_transition_tuning
    }

    /// Theme variant every page shows, `""` for the files' defaults: the
    /// last one carried out, not one asked for in the running function.
    ///
    /// Needed by a page made later that shows the program's variant on a
    /// control of its own (a dark switch's side).
    pub fn theme_variant(&self) -> &str {
        &self.theme_variant
    }

    /// Accent every page shows, `None` for the files' own: the last one
    /// carried out, not one asked for in the running function.
    ///
    /// Needed by a settings page that shows which color is picked.
    pub fn accent(&self) -> Option<gogo_ui::Color_Straight_Srgb_4xU8_RGBA> {
        self.accent
    }

    /// Turns ads on or off for the whole program, as
    /// `Program::set_ads_enabled` does, once the running function
    /// returns.
    ///
    /// For a page whose button ends the ads (user bought the ad-free
    /// version). A page that shows no ad for a while hides its own
    /// `AdBanner` box.
    #[cfg(feature = "ads")]
    pub fn set_ads_enabled(&mut self, is_enabled: bool) {
        self.requests.push(Request::AdsEnabled(is_enabled));
    }

    /// Turns page cache on or off for this device. Program calls it once,
    /// at start: phone with little memory says false.
    ///
    /// Off: every page freed on back, `preload_if_cache_enabled` does
    /// nothing. Pages cached before stay until
    /// `Program::free_cached_pages`.
    pub fn set_page_cache_enabled(&mut self, is_enabled: bool) {
        self.is_page_cache_enabled = is_enabled;
    }

    /// True when page cached on back.
    pub fn is_page_cache_enabled(&self) -> bool {
        self.is_page_cache_enabled
    }

    /// Makes `page` ahead of first open and caches it: that open shows it
    /// at once.
    ///
    /// Page is made and laid out. Its text is shaped and its pictures
    /// are loaded ahead too when page says so
    /// (`CachedPage::HINT_PRELOAD`), else at that open.
    ///
    /// Does nothing while page cache is off, or when page of that type is
    /// alive already.
    pub fn preload_if_cache_enabled<P: CachedPage<A>>(&mut self, page: P) {
        self.requests.push(Request::Preload(Box::new(Cached::<P, P::Handler>(page, HandlerTable::new()))));
    }
}

#[cfg(test)]
mod tests {
    use gogo_ui::page::Action;

    use super::*;

    #[test]
    fn what_a_page_gets_is_the_same_bytes_for_each_state() {
        use crate::same_layout::assert_same_layout;
        assert_same_layout!(Host<A>, Host<'static, A>, { app, ui, nav, fonts, platform, sound, files, updates, assets, device, language, others });
        assert_same_layout!(OtherLivePages<A>, OtherLivePages<'static, A>, { objects, before, after, split_at, own, parent_of, is_asleep, is_passed, back_stack, signals_to_hear, backdrop, backdrop_hearer });
        assert_same_layout!(Nav<A>, Nav<A>, { requests, is_page_cache_enabled, caller, next_off_screen_page, did_page_call_another, is_keyboard_taken, has_signals_to_hear, theme_variant, accent, motion_settings, page_transition_tuning, debug_painting, panes_from_outside, is_dragged_out, pane_drag });
    }

    #[derive(Clone, Copy, Debug, PartialEq)]
    enum Handler {
        Save,
        CloseNote,
    }

    impl HandlerName for Handler {
        fn from_name(name: &str) -> Option<Handler> {
            match name {
                "save" => Some(Handler::Save),
                "closeNote" => Some(Handler::CloseNote),
                _ => None,
            }
        }
    }

    /// `save` is wired by its own name, `x` by `on:`, `other` names no
    /// handler.
    const BUTTONS: &str = "Button save text=\"Save\"\n        Button x text=\"Close\", on:activate=closeNote\n        Button other text=\"Other\"\n";

    /// Page with `BUTTONS` after `lines_before`.
    fn page_ui(lines_before: &str) -> PageUi {
        let text: String = format!("View root {{\n    Column col {{\n        {lines_before}{BUTTONS}    }}\n}}\n");
        let compiled = gogo_ui::compile(&text, &|_| None);
        assert!(!gogo_ui::has_errors(&compiled.diags), "{:?}", compiled.diags);
        PageUi::new(compiled.page)
    }

    /// Tap's event on node `name`, with node's `on:` action when `is_wired`.
    fn tap_on(ui: &PageUi, name: &str, is_wired: bool) -> Event {
        let action: Option<Action> = if is_wired { ui.page.handlers.iter().map(|handler| handler.action).find(|action| matches!(action, Action::Named(_))) } else { None };
        assert_eq!(action.is_some(), is_wired);
        Event { node: ui.page.find(name).expect("the node"), kind: EventKind::Activate, action }
    }

    fn handlers_of(table: &HandlerTable<Handler>, ui: &PageUi) -> [Option<Handler>; 3] {
        [table.handler_of(ui, &tap_on(ui, "save", false)), table.handler_of(ui, &tap_on(ui, "x", true)), table.handler_of(ui, &tap_on(ui, "other", false))]
    }

    /// A page's `Handler` with a handler written in a repeat's row, as the
    /// build writes it.
    #[derive(Clone, Copy, Debug, PartialEq)]
    enum RowHandler {
        CellPicked(usize),
    }

    impl HandlerName for RowHandler {
        const TAKES_ROW: &'static [&'static str] = &["cellPicked"];

        fn from_name(_name: &str) -> Option<RowHandler> {
            None
        }

        fn from_row_event(name: &str, _kind: &EventKind, row: usize) -> Option<RowHandler> {
            match name {
                "cellPicked" => Some(RowHandler::CellPicked(row)),
                _ => None,
            }
        }
    }

    /// A tap on a node in a repeat's row finds its handler with the row
    /// first: the table makes it at each event, from the row the event's
    /// node is in.
    ///
    /// Needed so a page reads which row was tapped from its handler, not
    /// by looking the event's node up among its rows.
    #[test]
    fn an_event_in_a_row_finds_its_handler_with_its_row() {
        let compiled = gogo_ui::compile("View root {\n    Column col {\n        repeat cells {\n            Button cell text=\"x\", on:activate=cellPicked\n        }\n    }\n}\n", &|_| None);
        assert!(!gogo_ui::has_errors(&compiled.diags), "{:?}", compiled.diags);
        let mut ui: PageUi = PageUi::new(compiled.page);
        let cells: NodeId = ui.page.find("cells").expect("the repeat");
        ui.runtime.set_count(&mut ui.page, cells, 3);
        let rows: Vec<NodeId> = ui.runtime.row_slots(cells).to_vec();
        assert_eq!(rows.len(), 3);
        let mut table: HandlerTable<RowHandler> = HandlerTable::new();
        table.read(&ui);
        for (place, row) in rows.iter().enumerate() {
            let event: Event = Event::on(&ui.page, *row, EventKind::Activate);
            assert_eq!(table.handler_of(&ui, &event), Some(RowHandler::CellPicked(place)), "row {place}");
        }
    }

    #[test]
    fn an_event_finds_its_handler_by_number() {
        let ui: PageUi = page_ui("");
        let mut table: HandlerTable<Handler> = HandlerTable::new();
        table.read(&ui);
        assert_eq!(handlers_of(&table, &ui), [Some(Handler::Save), Some(Handler::CloseNote), None]);
    }

    /// Hot reload: saved file with a new line before the buttons moves
    /// handler names to other string ids.
    #[test]
    fn a_saved_file_with_new_strings_has_its_handler_names_read_again() {
        let before: PageUi = page_ui("");
        let saved: PageUi = page_ui("Label title text=\"A new line\"\n        ");
        assert_ne!(before.page.handler_name_id(&tap_on(&before, "save", false)), saved.page.handler_name_id(&tap_on(&saved, "save", false)), "the save moved the name's id");
        let mut table: HandlerTable<Handler> = HandlerTable::new();
        table.read(&before);
        assert_ne!(handlers_of(&table, &saved), [Some(Handler::Save), Some(Handler::CloseNote), None], "the table of the file before the save is wrong for the saved one");
        table.read(&saved);
        assert_eq!(handlers_of(&table, &saved), [Some(Handler::Save), Some(Handler::CloseNote), None]);
    }
    /// The action the node `name` carries for `event` (`on:<event>=`), as
    /// the input finds it when the event happens.
    fn action_on(ui: &PageUi, name: &str, event: &str) -> Option<Action> {
        let node = &ui.page.nodes[ui.page.find(name).expect("the node").index()];
        ui.page.handlers[node.handlers.0 as usize..(node.handlers.0 + node.handlers.1) as usize].iter().find(|handler| ui.page.str(handler.event) == event).map(|handler| handler.action)
    }

    /// An event on a node inside a widget with no action names no handler
    /// of the page: the walk stops at the widget's root, which carries the
    /// placement's name. A page hears a widget through the signals its
    /// placement wires.
    #[test]
    fn an_event_inside_a_widget_with_no_action_names_no_handler() {
        const WIDGET: &str = "widget Handle {\n    Layers width=90, height=30 {\n        slot track width=fill, height=fill { Rectangle width=fill, height=fill, color=#333333FF }\n    }\n}\nView root {\n    Column col {\n        Handle save\n    }\n}\n";
        let compiled = gogo_ui::compile(WIDGET, &|_| None);
        assert!(!gogo_ui::has_errors(&compiled.diags), "{:?}", compiled.diags);
        let ui: PageUi = PageUi::new(compiled.page);
        let inside: usize = ui.page.nodes.iter().position(|node| ui.page.str(node.name).contains('/')).expect("a named node inside the widget");
        let mut table: HandlerTable<Handler> = HandlerTable::new();
        table.read(&ui);
        let event: Event = Event { node: NodeId::from_index(inside), kind: EventKind::Activate, action: None };
        assert_eq!(table.handler_of(&ui, &event), None, "node `{}`", ui.page.str(ui.page.nodes[inside].name));
        assert_eq!(ui.page.handler_name(&event), None);
        let root: Event = Event { node: ui.page.find("save").expect("the instance's root"), kind: EventKind::Activate, action: None };
        assert_eq!(ui.page.handler_name(&root), None, "the instance's name is no handler");
    }

    /// Every name an event inside a widget is for is a name the build
    /// writes a `Handler` variant for: a button that raises the widget's
    /// signal, and the change, the press and the release of a widget with
    /// a `behavior` line, each wired by its placement.
    ///
    /// Needed because the two are written in two crates: with a name
    /// missing from the build's list, a page's `handle` is never called
    /// for that event.
    #[test]
    fn a_name_an_event_inside_a_widget_is_for_is_one_the_build_writes() {
        const PAGE: &str = "widget Prompt {\n    signal kept\n    Column {\n        Button keep text=\"Keep\", on:activate=emit(kept)\n    }\n}\nwidget Fader $value=0, $min=0, $max=100 {\n    behavior slider by $value in $min..$max\n    signal value_changed(f64), drag_started, drag_ended\n    Layers on:change=emit(value_changed), on:press=emit(drag_started), on:release=emit(drag_ended) {\n        slot track width=fill, height=24 {\n            slot thumb automatic=position by $value in $min..$max { Circle 12x12 }\n        }\n    }\n}\nView root {\n    Column col {\n        Prompt ask on:kept=save\n        Fader gain value=25, on:value_changed=gainChanged, on:drag_started=gainGrabbed, on:drag_ended=gainLetGo\n    }\n}\n";
        let compiled = gogo_ui::compile(PAGE, &|_| None);
        assert!(!gogo_ui::has_errors(&compiled.diags), "{:?}", compiled.diags);
        let ui: PageUi = PageUi::new(compiled.page);
        let written: Vec<String> = gogo_ui::emit::handler_names(&ui.page);
        let fader: NodeId = ui.page.behaviors[0].root;
        let events: [(Event, &str); 4] = [
            (Event { node: ui.page.find("ask/keep").expect("the button"), kind: EventKind::Activate, action: action_on(&ui, "ask/keep", "activate") }, "save"),
            (Event { node: fader, kind: EventKind::Change(gogo_ui::Value::VNum(30.0)), action: action_on(&ui, "gain", "change") }, "gainChanged"),
            (Event { node: fader, kind: EventKind::Press, action: action_on(&ui, "gain", "press") }, "gainGrabbed"),
            (Event { node: fader, kind: EventKind::Release, action: action_on(&ui, "gain", "release") }, "gainLetGo"),
        ];
        for (event, name) in events {
            assert_eq!(ui.page.handler_name(&event), Some(name));
            assert!(written.iter().any(|written_name| written_name == name), "`{name}` is not among the build's handler names {written:?}");
        }
        let mut table: HandlerTable<Handler> = HandlerTable::new();
        table.read(&ui);
        assert_eq!(table.handler_of(&ui, &events[0].0), Some(Handler::Save));
    }
}
