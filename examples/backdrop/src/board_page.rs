//! The board: the program's backdrop page. Picture: `ui/board_page.gogo`.

use turbodot::prelude::*;

use crate::AppState;
use crate::ui::board_page::{Handler, PAGE};

#[derive(Default)]
pub struct BoardPage;

impl Page<AppState> for BoardPage {
    const PAGE: &'static BuiltPage = &PAGE;
    type Handler = Handler;

    fn handle(&mut self, host: &mut Host<AppState>, event: PageEvent<Handler>) {
        match event.handler {
            Handler::Mark => host.app.mark_presses += 1,
        }
    }
}
