//! Fullscreen page with no ad. Picture: `ui/more_page.gogo`.

use turbodot::prelude::*;

use crate::AppState;
use crate::ui::more_page::{Handler, PAGE};

#[derive(Default)]
pub struct MorePage;

impl Page<AppState> for MorePage {
    const PAGE: &'static BuiltPage = &PAGE;
    type Handler = Handler;

    fn handle(&mut self, host: &mut Host<AppState>, event: PageEvent<Handler>) {
        match event.handler {
            Handler::Done => host.nav.back(),
        }
    }
}
