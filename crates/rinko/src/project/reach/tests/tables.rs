// As the file that a build script makes of an app's pages.

pub struct Page {
    pub texts: &'static [&'static str],
    pub wide: u32,
}

const MARGIN: u32 = 8;

pub static PAGE: Page = Page { texts: &["Start", "Stop"], wide: 100 + MARGIN };

/// The address of one, the value of another.
pub static PAGES: &[(&str, &Page)] = &[("home", &PAGE), ("more", &Page { texts: &[], wide: 12 })];
pub static COPY: Page = Page { texts: PAGE.texts, wide: PAGE.wide * 2 };
pub const WIDEST: u32 = COPY.wide + 1;
pub static KEYS: [(&str, u32); 2] = [("one", 1), ("two", WIDEST)];

pub fn weight(page: &Page) -> u32 {
    page.wide / 4 + page.texts.len() as u32
}
