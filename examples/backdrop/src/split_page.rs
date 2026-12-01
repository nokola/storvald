//! The board in one box, a second board beside it. Picture:
//! `ui/split_page.gogo`.
//!
//! The board, the backdrop page, shows in `boardBox` (`backdrop in=`); a
//! second `BoardPage`, a child page, shows in `miniBoard`. Two pages of
//! one type: `Host::with_backdrop` reaches the first, `with_child_page`
//! the second.

use turbodot::prelude::*;

use crate::AppState;
use crate::board_page::BoardPage;
use crate::ui::split_page::{Handler, NAMES, PAGE};

#[derive(Default)]
pub struct SplitPage;

impl Page<AppState> for SplitPage {
    const PAGE: &'static BuiltPage = &PAGE;
    type Handler = Handler;
    /// A touch beside this page's nodes is a board's.
    const TAKES_EVERY_TOUCH: bool = false;

    fn loaded(&mut self, host: &mut Host<AppState>) {
        host.nav.set_child_page(NAMES.mini_board, BoardPage::default());
    }

    fn handle(&mut self, host: &mut Host<AppState>, event: PageEvent<Handler>) {
        match event.handler {
            Handler::Done => host.nav.back(),
        }
    }
}
