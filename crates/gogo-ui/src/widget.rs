//! A widget's code: the Rust struct that drives one placed instance of a
//! widget, and the generated sets that hand it its events.
//!
//! Needed so a widget with logic (a slider row, a switch, a color picker)
//! is written once, and every link from a tap to a page's handler is
//! written in the `.gogo` files (todo-storvald.md/SV69 in FanRust, the app
//! this came from).
//!
//! How the parts fit:
//! - The widget's file names its struct (`code crate::ui::code::Lamp`),
//!   declares its signals with their values' types (`signal
//!   value_changed(f64), drag_started`), and names its code's handlers
//!   on its nodes (`on:activate=NextPage`). A node raises a signal
//!   straight out with `on:press=emit(drag_started)`.
//! - The build writes, per widget with code, `<Widget>Signal` and
//!   `<Widget>Handler` from those lines, and its `WidgetShape` (its
//!   names, the widgets with code inside it, their routing); per page a
//!   `Widgets` struct, one field per instance with code, and the routing
//!   that turns each signal into the page's handler the placement names
//!   (`on:value_changed=OpacityChanged`).
//! - The app writes `impl Widget` for the struct: `new`, `handle`, and
//!   what it does on load, per frame and after layout.
//!
//! A widget's signal means the user did something: a page's own call into
//! a widget's struct raises none.

use crate::input::{Event, EventKind};
use crate::layout::RectEpx;
use crate::page::{NodeId, Page};
use crate::repeat::RepeatName;
use crate::runtime::Runtime;

/// The part of a widget's code the build writes (`build_pages`, from the
/// widget's file).
///
/// Needed so the widget's author writes only what the widget does: the
/// names it is built over, its signals, its handlers and the widgets
/// inside it come from the file.
pub trait WidgetShape {
    /// The instance's node ids (`<Widget>Names`).
    type Names: Copy;
    /// What the widget tells the line that places it (`<Widget>Signal`,
    /// from its `signal` line).
    type Signal: Clone + std::fmt::Debug + PartialEq;
    /// The handlers its file names (`<Widget>Handler`): its nodes' `on:`
    /// lines, and the signals of the widgets inside it, as the lines that
    /// place them wire them.
    type Handler: Clone + std::fmt::Debug + PartialEq;

    /// Hands `event` to the widget with code inside this one that holds
    /// its node: that widget's signals go to `handlers` as this widget's
    /// handlers, or to `signals` as this widget's own, as the lines that
    /// place it wire them.
    ///
    /// Returns false when no widget inside holds the node: the event is
    /// this widget's own.
    fn route_inside(&mut self, page: &mut Page, rt: &mut Runtime, event: &Event, handlers: &mut dyn FnMut(Self::Handler), signals: &mut dyn FnMut(Self::Signal)) -> bool;

    /// The handler `event`, on one of the widget's own nodes, is for (the
    /// node's `on:<event>=<Name>`), or `None`. A node in a row of the
    /// widget's own repeat gives the row first (`rt.row_of`).
    fn handler_of(page: &Page, rt: &Runtime, event: &Event) -> Option<Self::Handler>;

    /// The signal `event`, on one of the widget's own nodes, raises
    /// straight out (`on:<event>=emit(<signal>)`), or `None`.
    fn signal_of(page: &Page, event: &Event) -> Option<Self::Signal>;

    /// `Widget::load_all` of every widget with code inside this one.
    fn load_inside(&mut self, page: &mut Page, rt: &mut Runtime);

    /// `Widget::frame_all` of every widget with code inside this one.
    fn frame_inside(&mut self, page: &mut Page, rt: &mut Runtime, dt_sec: f32);

    /// `Widget::needs_frames_all` of every widget with code inside this
    /// one: true when one of them needs more frames.
    fn needs_frames_inside(&self) -> bool;

    /// `Widget::after_layout_all` of every widget with code inside this one.
    fn after_layout_inside(&mut self, page: &mut Page, rt: &mut Runtime, rects: &[RectEpx]);
}

/// The struct that drives one placed instance of a widget: what the app
/// writes for a widget with code.
///
/// The page that places the widget owns the struct (a field of its
/// generated `Widgets`), so the page's code calls it directly, with no
/// lookup.
pub trait Widget: WidgetShape + Sized {
    /// The struct over one instance, before the page shows.
    fn new(names: &Self::Names) -> Self;

    /// One of the handlers the widget's file names. Signals go out
    /// through `cx.emit`.
    fn handle(&mut self, cx: &mut WidgetCx<'_, Self::Signal>, event: WidgetEvent<Self::Handler>);

    /// Writes what the widget keeps into its nodes, once the page is
    /// made. The widgets inside it have loaded first.
    fn loaded(&mut self, page: &mut Page, rt: &mut Runtime) {
        let _ = (page, rt);
    }

    /// Once a frame, before the page is laid out.
    fn frame(&mut self, page: &mut Page, rt: &mut Runtime, dt_sec: f32) {
        let _ = (page, rt, dt_sec);
    }

    /// Asked at a frame's end, once nothing else keeps frames coming:
    /// does the widget need more frames with nobody touching the screen?
    ///
    /// Needed apart from `frame` because the page's own `frame` and its
    /// handlers run after the widget's `frame`: work they start in the
    /// widget (a bounce, a countdown) would show only at the next touch.
    ///
    /// WARNING: may be called every frame. Reads the widget, does no work.
    ///
    /// Returns true to keep frames coming.
    fn needs_frames(&self) -> bool {
        false
    }

    /// After the page was laid out: each node has its rectangle of this
    /// frame in `rects`.
    fn after_layout(&mut self, page: &mut Page, rt: &mut Runtime, rects: &[RectEpx]) {
        let _ = (page, rt, rects);
    }

    /// Hands `event`, an event on a node of this instance, to the widget
    /// inside that holds it, or to this widget's code as the handler its
    /// file names; its signals to `heard`. An event its file names no
    /// handler for goes nowhere.
    ///
    /// The generated sets call it; a page calls its set, not this.
    fn route(&mut self, page: &mut Page, rt: &mut Runtime, event: &Event, heard: &mut dyn FnMut(Self::Signal)) {
        let mut inside: Signals<Self::Handler> = Signals::new();
        let is_inside: bool = self.route_inside(page, rt, event, &mut |handler| inside.push(handler), heard);
        let mut cx: WidgetCx<'_, Self::Signal> = WidgetCx { page, rt, heard };
        if is_inside {
            for handler in inside.drain() {
                self.handle(&mut cx, WidgetEvent { handler, kind: event.kind, node: event.node });
            }
            return;
        }
        if let Some(signal) = Self::signal_of(cx.page, event) {
            cx.emit(signal);
            return;
        }
        if let Some(handler) = Self::handler_of(cx.page, cx.rt, event) {
            self.handle(&mut cx, WidgetEvent { handler, kind: event.kind, node: event.node });
        }
    }

    /// `loaded` of the widgets inside, then of this one.
    fn load_all(&mut self, page: &mut Page, rt: &mut Runtime) {
        self.load_inside(page, rt);
        self.loaded(page, rt);
    }

    /// `frame` of the widgets inside, then of this one.
    fn frame_all(&mut self, page: &mut Page, rt: &mut Runtime, dt_sec: f32) {
        self.frame_inside(page, rt, dt_sec);
        self.frame(page, rt, dt_sec);
    }

    /// True when this widget or one inside it needs more frames
    /// (`needs_frames`).
    fn needs_frames_all(&self) -> bool {
        self.needs_frames() || self.needs_frames_inside()
    }

    /// `after_layout` of the widgets inside, then of this one.
    fn after_layout_all(&mut self, page: &mut Page, rt: &mut Runtime, rects: &[RectEpx]) {
        self.after_layout_inside(page, rt, rects);
        self.after_layout(page, rt, rects);
    }
}

/// What `Widget::handle` gets: the handler the widget's file names, what
/// happened, and on which node — the fields a page's event has.
#[derive(Clone, Debug, PartialEq)]
pub struct WidgetEvent<H> {
    pub handler: H,
    /// What happened, with its value: a slider's new value, a finger's
    /// place. For a signal of a widget inside, the event that raised it.
    pub kind: EventKind,
    /// The node it happened on.
    pub node: NodeId,
}

/// What a widget's `handle` works with: the page it sits on, that page's
/// runtime, and the way out for its signals.
pub struct WidgetCx<'a, S> {
    pub page: &'a mut Page,
    pub rt: &'a mut Runtime,
    heard: &'a mut dyn FnMut(S),
}

impl<'a, S> WidgetCx<'a, S> {
    /// A context over `page` and `rt` whose signals go to `heard`.
    ///
    /// Needed by a test that drives one widget by hand, and by a host
    /// whose page is not built (a page compiled at run time).
    pub fn new(page: &'a mut Page, rt: &'a mut Runtime, heard: &'a mut dyn FnMut(S)) -> WidgetCx<'a, S> {
        WidgetCx { page, rt, heard }
    }

    /// Raises `signal` to the page that places the widget: the page gets it
    /// in the same call, as a variant of its `Handler`.
    pub fn emit(&mut self, signal: S) {
        (self.heard)(signal)
    }
}

/// The routing of a page's instances with code: the generated `Widgets` of
/// a page, and `<Repeat>Widgets` of one row of a repeat.
///
/// `H` is the page's `Handler`: each signal becomes the handler the line
/// that places the widget names.
pub trait WidgetSet<H> {
    /// Hands `event` to the instance with code that holds its node, and
    /// that instance's signals, as `H`, to `heard`.
    ///
    /// Returns false when no instance with code holds the node: the event
    /// is the level's own (the page's handler table answers it).
    fn route(&mut self, page: &mut Page, rt: &mut Runtime, event: &Event, heard: &mut dyn FnMut(H)) -> bool;

    /// `Widget::load_all` of every instance, in the file's order.
    fn load(&mut self, page: &mut Page, rt: &mut Runtime);

    /// `Widget::load_all` of the instances whose outermost node `is_new` says
    /// yes to: those the page's file gained while the program runs. One that
    /// was there keeps what its code holds.
    ///
    /// Gotcha: an instance inside another one is loaded with that one alone.
    fn load_new(&mut self, page: &mut Page, rt: &mut Runtime, is_new: &dyn Fn(NodeId) -> bool) {
        let _ = (page, rt, is_new);
    }

    /// `Widget::frame_all` of every instance.
    fn frame(&mut self, page: &mut Page, rt: &mut Runtime, dt_sec: f32);

    /// True when an instance needs more frames
    /// (`Widget::needs_frames_all`).
    fn needs_frames(&self) -> bool;

    /// `Widget::after_layout_all` of every instance.
    fn after_layout(&mut self, page: &mut Page, rt: &mut Runtime, rects: &[RectEpx]);
}

/// One struct per row a `repeat` made, in the order the rows were made:
/// the widgets with code in each row (the build's `<Repeat>Widgets`).
///
/// Needed because a page makes rows while it runs: each row's widgets
/// need their struct, made and loaded with the row, and kept as long as
/// the row (a row is never taken away, only hidden).
pub struct Rows<T> {
    rows: Vec<T>,
    /// The outermost node of each row.
    #[cfg(feature = "hot-reload")]
    roots: Vec<NodeId>,
}

impl<T> Rows<T> {
    /// No rows yet, nothing allocated.
    pub fn new() -> Rows<T> {
        Rows {
            rows: Vec::new(),
            #[cfg(feature = "hot-reload")]
            roots: Vec::new(),
        }
    }

    /// Makes the struct of every row `repeat` made since the last call,
    /// with `make` from the row's place and root, and loads it with
    /// `load`.
    ///
    /// The generated `Widgets` calls it when it loads, before it routes an
    /// event and after each layout; a page that made rows and wants their
    /// structs at once calls `Widgets::sync_rows`.
    ///
    /// Allocates only when a row was made.
    pub fn sync(&mut self, page: &mut Page, rt: &mut Runtime, repeat: impl RepeatName, make: impl Fn(usize, NodeId) -> T, load: impl Fn(&mut T, &mut Page, &mut Runtime)) {
        let repeat: NodeId = repeat.repeat_node();
        #[cfg(feature = "hot-reload")]
        self.forget_rows_made_again(rt.row_slots(repeat));
        while self.rows.len() < rt.row_slots(repeat).len() {
            let place: usize = self.rows.len();
            let root: NodeId = rt.row_slots(repeat)[place];
            let mut row: T = make(place, root);
            load(&mut row, page, rt);
            self.rows.push(row);
            #[cfg(feature = "hot-reload")]
            self.roots.push(root);
        }
    }

    /// Drops the structs from the first row on that is another node than it
    /// was: `sync` makes them again.
    ///
    /// Needed when a row's part was added or taken out while the program runs:
    /// every row is made again at other numbers, and its struct holds the old
    /// ones.
    #[cfg(feature = "hot-reload")]
    fn forget_rows_made_again(&mut self, roots: &[NodeId]) {
        let same: usize = self.roots.iter().zip(roots).take_while(|(was, is)| was == is).count();
        self.roots.truncate(same);
        self.rows.truncate(same);
    }
}

impl<T> Default for Rows<T> {
    fn default() -> Rows<T> {
        Rows::new()
    }
}

impl<T> std::ops::Deref for Rows<T> {
    type Target = [T];

    fn deref(&self) -> &[T] {
        &self.rows
    }
}

impl<T> std::ops::DerefMut for Rows<T> {
    fn deref_mut(&mut self) -> &mut [T] {
        &mut self.rows
    }
}

/// Signals kept for a moment, until the struct that raised them is free
/// again: on the stack for the first few, so routing allocates nothing.
///
/// Needed because a widget inside another is a field of it: its signals
/// cannot reach the outer widget's `handle` while it still runs.
pub struct Signals<T> {
    first: [Option<T>; SIGNALS_ON_STACK],
    count: usize,
    /// Past `SIGNALS_ON_STACK`: one event that raises that many is rare,
    /// and allocates only then.
    more: Vec<T>,
}

/// How many signals of one event `Signals` keeps without allocating.
pub const SIGNALS_ON_STACK: usize = 8;

impl<T> Signals<T> {
    /// No signals, nothing allocated.
    pub fn new() -> Signals<T> {
        Signals { first: [const { None }; SIGNALS_ON_STACK], count: 0, more: Vec::new() }
    }

    /// Keeps `signal` after the ones before it.
    pub fn push(&mut self, signal: T) {
        if self.count < SIGNALS_ON_STACK {
            self.first[self.count] = Some(signal);
        } else {
            self.more.push(signal);
        }
        self.count += 1;
    }

    /// How many signals are kept.
    pub fn len(&self) -> usize {
        self.count
    }

    /// True when no signal is kept.
    pub fn is_empty(&self) -> bool {
        self.count == 0
    }

    /// The signals in the order they came, each taken out.
    pub fn drain(&mut self) -> impl Iterator<Item = T> + '_ {
        let on_stack: usize = self.count.min(SIGNALS_ON_STACK);
        self.count = 0;
        self.first[..on_stack].iter_mut().filter_map(Option::take).chain(self.more.drain(..))
    }
}

impl<T> Default for Signals<T> {
    fn default() -> Signals<T> {
        Signals::new()
    }
}
