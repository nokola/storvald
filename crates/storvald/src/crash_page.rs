//! Page that says why Storvald crashed last time: the note the crash left
//! (`turbodot::take_crash_note`), to read and to copy. Picture:
//! `ui/crash_page.gogo`.

use turbodot::prelude::*;

use crate::AppState;
use crate::ui::crash_page::{Handler, NAMES, PAGE};

#[derive(Default)]
pub struct CrashPage;

impl Page<AppState> for CrashPage {
    const PAGE: &'static BuiltPage = &PAGE;
    type Handler = Handler;

    fn loaded(&mut self, host: &mut Host<AppState>) {
        host.ui.set_text(NAMES.note, host.app.crash_note.as_deref().unwrap_or_default());
    }

    fn handle(&mut self, host: &mut Host<AppState>, event: PageEvent<Handler>) {
        match event.handler {
            Handler::GoBack => host.nav.back(),
            Handler::NoteCopied => {
                host.platform.copy_text(host.app.crash_note.as_deref().unwrap_or_default());
                host.ui.set_text(NAMES.copy, "Copied");
            }
        }
    }
}
