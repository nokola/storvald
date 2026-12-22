//! Page that says what is new in the version that waits: the changelog of its
//! release, from that version on (`turbodot::updates::NewVersion`). Picture:
//! `ui/what_changed_page.gogo`.

use turbodot::prelude::*;

use crate::AppState;
use crate::ui::what_changed_page::{Handler, NAMES, PAGE};

pub struct WhatChangedPage {
    /// The changes, in Markdown.
    changes: String,
}

impl WhatChangedPage {
    pub fn new(changes: String) -> WhatChangedPage {
        WhatChangedPage { changes }
    }
}

impl Page<AppState> for WhatChangedPage {
    const PAGE: &'static BuiltPage = &PAGE;
    type Handler = Handler;

    fn loaded(&mut self, host: &mut Host<AppState>) {
        host.ui.set_markdown(NAMES.changes, &self.changes);
    }

    fn handle(&mut self, host: &mut Host<AppState>, event: PageEvent<Handler>) {
        match event.handler {
            Handler::GoBack => host.nav.back(),
        }
    }
}
