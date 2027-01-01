//! What a developer turns on to see how the program's windows are painted.

/// How the windows of a program are painted while somebody looks for a
/// mistake: `Nav::set_debug_painting`, `StartOptions::debug_painting`.
///
/// Needed because a window paints only what changed: a part that should have
/// changed and did not stays as it was, and a page that changes too much is
/// slow with nothing to show why.
///
/// For a debug view of the program, never for a person who uses it: each
/// costs the GPU work.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct DebugPainting {
    /// Every frame paints its whole window (`--debug-repaint-everything`).
    ///
    /// Needed to tell a wrong pixel's cause: one that is right with this on
    /// was left as it was by a frame that should have painted it.
    pub repaint_everything: bool,
    /// Each part of a window that a frame paints anew flashes, and fades in
    /// half a second (`--debug-flash-repaints`). The whole window flashes
    /// where a frame paints all of it: for another GPU backend than
    /// Direct3D 12, for a page with a `Surface draw=gpu`.
    ///
    /// Gotcha: a program that draws into a window by itself (`Surface
    /// draw=gpu`, `draw=picture`) counts as changed in each frame, and the
    /// fading asks for frames. Such a window flashes on and on.
    pub flash_repaints: bool,
}
