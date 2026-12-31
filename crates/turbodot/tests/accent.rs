//! The accent a program shows (`Nav::set_accent`): its pages alive, the ones made
//! later, and a page that has one of its own.

use gogo_ui::{Color_Straight_Srgb_4xU8_RGBA, CompileOptions, PropKey, SizeEpx, Value, compile_with};
use turbodot::prelude::PageUi;
use turbodot::{FileOnlyPage, PageWithFiles, Program};

#[allow(dead_code, unused_imports, clippy::all)]
mod ui {
    include!("loop_page/built.rs");
}

const GREEN: Color_Straight_Srgb_4xU8_RGBA = Color_Straight_Srgb_4xU8_RGBA([0x20, 0xC0, 0x60, 0xFF]);
const RED: Color_Straight_Srgb_4xU8_RGBA = Color_Straight_Srgb_4xU8_RGBA([0xF0, 0x40, 0x40, 0xFF]);

/// A page whose one box says `accent`, a blue in its file.
fn page() -> FileOnlyPage {
    let text: &str = "theme { accent = #2060FF }\nView v background=accent { }\n";
    let compiled = compile_with(text, &|_: &str| None, CompileOptions::default());
    FileOnlyPage::with_files(PageWithFiles::read::<&str>(compiled, &[]))
}

/// The accent the page on top shows.
fn shown(program: &mut Program<()>) -> Color_Straight_Srgb_4xU8_RGBA {
    program.frame(SizeEpx::new(400.0, 300.0), 0.1);
    let ui: &PageUi = program.ui();
    match ui.runtime.resolved().prop(&ui.page, gogo_ui::NodeId::new(0), PropKey::Background) {
        Some(Value::VColor(color)) => color,
        other => panic!("the page has a color behind it, not {other:?}"),
    }
}

/// Every page shows the program's accent, one made later from its first frame
/// on, and `None` gives each its file's again. A page with an accent of its own
/// keeps it.
///
/// Red when a page opened after the pick starts in the old color, or a tool's
/// accent colors the page it shows of someone's app.
#[test]
fn every_page_shows_the_programs_accent_but_one_with_its_own() {
    let blue: Color_Straight_Srgb_4xU8_RGBA = Color_Straight_Srgb_4xU8_RGBA([0x20, 0x60, 0xFF, 0xFF]);
    let mut program: Program<()> = Program::new(&ui::BUILT, (), page()).expect("the page can be shown");
    assert_eq!((shown(&mut program), program.accent()), (blue, None));
    program.set_accent(GREEN);
    assert_eq!((shown(&mut program), program.accent()), (GREEN, Some(GREEN)));

    program.go(page());
    assert_eq!(shown(&mut program), GREEN);
    program.with_page(|_: &mut FileOnlyPage, host| host.nav.set_accent(RED));
    assert_eq!(shown(&mut program), RED);
    program.with_page(|_: &mut FileOnlyPage, host| host.ui.set_accent(GREEN));
    program.set_accent(None);
    assert_eq!(shown(&mut program), GREEN, "it picked its own");
    program.back();
    assert_eq!(shown(&mut program), blue);

    program.set_accent(GREEN);
    program.go(page().with_accent(None));
    assert_eq!(shown(&mut program), blue, "its file's");
    program.go(page().with_accent(RED));
    assert_eq!(shown(&mut program), RED);
}
