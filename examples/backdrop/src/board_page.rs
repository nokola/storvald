//! The board: the program's backdrop page. Picture: `ui/board_page.gogo`.

use turbodot::prelude::*;

use crate::AppState;
use crate::ui::board_page::{Handler, PAGE};

#[derive(Default)]
pub struct BoardPage {
    /// Presses of this board's own button. The split page shows two
    /// boards at once: each counts its own.
    pub presses: u32,
    /// Last sample of a finger on the board beside its button: its place
    /// in the board (`x`, `y`), in the window (`x_window`, `y_window`),
    /// and in the screen's pixels (`window_px`).
    pub last_touch: Option<PointerSample>,
}

impl Page<AppState> for BoardPage {
    const PAGE: &'static BuiltPage = &PAGE;
    type Handler = Handler;

    fn handle(&mut self, host: &mut Host<AppState>, event: PageEvent<Handler>) {
        match event.handler {
            Handler::Mark => {
                self.presses += 1;
                host.app.mark_presses += 1;
            }
            Handler::BoardTouched => {
                if let EventKind::Pointer(_, sample) = event.kind {
                    self.last_touch = Some(sample);
                }
            }
        }
    }
}
