//! What the loop keeps of one window: the real window, its screen reader, its
//! mouse and keyboard, and where it was.
//!
//! Needed apart from `Loop` so a program can show more than one window: the
//! loop has one of these in turn (`Loop::in_turn`), and the code that hands a
//! key or a mouse move to the pages is the same for every window.

use super::*;

/// One window, as the loop keeps it.
pub(super) struct LoopWindow {
    pub(super) window: Option<Arc<Window>>,
    /// The window's screen reader. `None`: the system has none TurboDot
    /// reaches, or the run is a scripted one.
    pub(super) reader: Option<WindowReader>,
    /// The mouse's buttons down now: its press runs from the first one
    /// down to the last one up (`mouse_button_at`).
    pub(super) mouse_buttons: Buttons,
    /// The keys held now (Shift, Ctrl, Alt). winit reports them in
    /// `ModifiersChanged`, not on the key event: Shift-Tab, Ctrl+A and
    /// the clipboard's shortcuts read them at the key, a pointer's sample
    /// and a wheel's turn carry them.
    pub(super) mods: Mods,
    pub(super) keys_from_elsewhere: KeysFromElsewhere,
    /// The cursor is held for a Surface that has the mouse
    /// (`hold_or_free_the_cursor`).
    pub(super) is_cursor_held: bool,
    /// The cursor the window shows now (`show_the_mouse_cursor`).
    pub(super) cursor_shown: gogo_ui::MouseCursor,
    /// The caret the window was told of last
    /// (`tell_where_letters_are_composed`).
    pub(super) caret_told: Option<RectEpx>,
    /// Measures the screen every page lays out against; fed the window's
    /// readings each frame in `redraw_gpu`.
    pub(super) screen_service: ScreenService,
    /// The window readings of the last drawn frame: a pretend notch the
    /// hooks ask for in that frame is resolved against them
    /// (`Cx::simulate_notch`).
    pub(super) last_readings: Option<ScreenReadings>,
    /// The last insets pass TurboDotActivity forwarded (Android; None on the
    /// desktop and before the first pass): the safe area the screen's
    /// measure resolves the notch from, plus the IME bottom that lifts
    /// bottom-anchored boxes above a risen keyboard.
    pub(super) insets: Option<InsetsReading>,
    /// The (stack, page, node) whose field the IME was last seeded from —
    /// a focus move between fields re-seeds, so typing never lands in the
    /// previous field's text.
    pub(super) ime_field: Option<(Owner, PageId, gogo_ui::NodeId)>,
    /// The (text, span) the IME last saw — seeded by us or pushed by it.
    /// A LOCAL change (long-press select, the bar's All, a commit) must
    /// re-seed, or the IME's next state push reverts it.
    pub(super) ime_seeded: (String, usize, usize),
    /// Up after focus moves into a field: IME pushes are DROPPED until
    /// the IME echoes the seed we just sent. Needed because pushes born
    /// against the PREVIOUS field cross our seed in flight and would
    /// land the old field's text in the new one — including states no
    /// equality check can spot (S24, 2026-09-02: Samsung processed a
    /// hardware Tab as text too, pushing the old text + a tab char).
    /// `ime_barrier_drops` is the safety valve for an IME that never
    /// echoes: a handful of drops, then the barrier lifts itself.
    pub(super) ime_barrier: bool,
    pub(super) ime_barrier_drops: u32,
    pub(super) cursor: PointPx,
    /// The files dropped on the window since the last frame: winit says each
    /// by itself, and a page gets them together.
    pub(super) dropped_files: Vec<PathBuf>,
    /// Where the window is, for the next start
    /// (`StartOptions::remembers_window`). `None`: not remembered.
    #[cfg(not(target_os = "android"))]
    pub(super) window_place: Option<crate::window_place::KeptWindowPlace>,
}
