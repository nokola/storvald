//! Cached page. Picture: `ui/settings_page.gogo`.

use turbodot::prelude::*;

use crate::AppState;
use crate::ui::settings_page::{Handler, NAMES, PAGE};

/// Count of lines in page's long text.
const BODY_LINE_COUNT: usize = 80;
/// Side of the picture page makes in code, in pixels. Its Surface in
/// `ui/settings_page.gogo` is as many epx wide and tall.
pub const MADE_PICTURE_SIDE_PX: u32 = 12;
/// Its one color: R, G, B, A.
pub const MADE_PICTURE_COLOR: [u8; 4] = [0x30, 0xC0, 0x60, 0xFF];
/// Size of the picture page makes for its `madeShaped` Surface, in
/// pixels: twice as wide as tall. The Surface takes that shape.
pub const SHAPED_PICTURE_SIZE_PX: WholeSizePx = WholeSizePx::new(24, 12);

pub struct SettingsPage {
    /// Count of notes at page's last open.
    note_count: usize,
}

impl SettingsPage {
    /// Page opened while there are `note_count` notes.
    pub fn new(note_count: usize) -> SettingsPage {
        SettingsPage { note_count }
    }

    /// Count of notes at page's last open.
    #[cfg(test)]
    pub fn note_count(&self) -> usize {
        self.note_count
    }
}

impl CachedPage<AppState> for SettingsPage {
    const PAGE: &'static BuiltPage = &PAGE;
    type Handler = Handler;
    /// Home page makes this page ahead (`preload_if_cache_enabled`).
    /// With this line engine also shapes its text and loads its
    /// pictures while the user rests, so its first open has no slow
    /// frame.
    const HINT_PRELOAD: bool = true;

    /// Long text, written once: later open finds it scrolled to same place.
    fn loaded(&mut self, host: &mut Host<AppState>) {
        let body: String = (1..=BODY_LINE_COUNT).map(|line| format!("Line {line} of a long text.\n")).collect();
        host.ui.set_text(NAMES.body_text, &body);
        // Picture made here: needs no file and no GPU. Engine uploads it
        // when a frame is drawn.
        let pixels: Vec<u8> = MADE_PICTURE_COLOR.repeat((MADE_PICTURE_SIDE_PX * MADE_PICTURE_SIDE_PX) as usize);
        host.ui.set_picture(NAMES.made_in_code, WholeSizePx::new(MADE_PICTURE_SIDE_PX, MADE_PICTURE_SIDE_PX), pixels);
        let shaped: WholeSizePx = SHAPED_PICTURE_SIZE_PX;
        host.ui.set_picture(NAMES.made_shaped, shaped, MADE_PICTURE_COLOR.repeat((shaped.w * shaped.h) as usize));
    }

    fn show(&mut self, host: &mut Host<AppState>) {
        host.ui.set_text(NAMES.note_count, &format!("{} notes when this page was opened", self.note_count));
    }

    fn handle(&mut self, host: &mut Host<AppState>, event: PageEvent<Handler>) {
        match event.handler {
            Handler::GoBack => host.nav.back(),
        }
    }

    /// Cached page opens again: takes over opener's value.
    fn reopened(&mut self, fresh: Self) {
        self.note_count = fresh.note_count;
    }

    fn arrived(&mut self, host: &mut Host<AppState>) {
        host.app.page_log.push("settings arrived");
    }

    /// Cached page gets this call too, each time it is off screen.
    fn left(&mut self, host: &mut Host<AppState>) {
        host.app.page_log.push("settings left");
    }
}

/// Comes back after the device ended the program, with the count it
/// showed.
impl Restorable<AppState> for SettingsPage {
    type Saved = usize;

    fn save(&self, _host: &SaveHost<AppState>) -> usize {
        self.note_count
    }

    fn restore(note_count: usize, _app: &mut AppState) -> Option<SettingsPage> {
        Some(SettingsPage::new(note_count))
    }
}
