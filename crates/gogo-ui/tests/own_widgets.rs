//! gogo's own widgets (`gogo_ui::own_widgets`): words of the language that no
//! page needs a `uses` for.

use gogo_ui::draw::Draw;
use gogo_ui::emit::emit_widget_names;
use gogo_ui::layout::RectEpx;
use gogo_ui::own_widgets::{FindBarNames, OWN_WIDGETS, OnOffSwitchNames, ProgressBarNames};
use gogo_ui::runtime::SELECTED;
use gogo_ui::{Color_Straight_Srgb_4xU8_RGBA, Compiled, FixedAdvance, KeptFrame, Page, Runtime, compile};

const SCREEN: RectEpx = RectEpx::new(0.0, 0.0, 400.0, 300.0);

fn compiled(source: &str, files: &[(&str, &str)]) -> Compiled {
    compile(source, &|file: &str| files.iter().find(|(name, _)| *name == file).map(|(_, text)| text.to_string()))
}

fn built(source: &str) -> Page {
    let compiled = compiled(source, &[]);
    assert!(compiled.diags.is_empty(), "{:#?}", compiled.diags);
    compiled.page
}

/// The boxes a page draws once it is at rest, each with its color.
fn boxes(page: &mut Page, rt: &mut Runtime) -> Vec<(RectEpx, Color_Straight_Srgb_4xU8_RGBA)> {
    let mut draws: Vec<Draw> = Vec::new();
    let mut kept: KeptFrame = KeptFrame::default();
    for _ in 0..3 {
        draws.clear();
        rt.tick(page, 1.0);
        kept.frame_retained(rt, page, SCREEN, &FixedAdvance, &mut draws, None);
    }
    draws.iter().filter_map(|draw| if let Draw::Quad { rect, color, .. } = draw { Some((*rect, *color)) } else { None }).collect()
}

/// Each is one line of a page, with no `uses`, and no file of the program's.
///
/// Red when one does not compile with nothing given, or a tool is told to
/// watch a file that is not there.
#[test]
fn each_is_a_word_of_the_language() {
    for own in OWN_WIDGETS {
        let one = compiled(&format!("View v {{ {} it }}", own.name), &[]);
        assert!(one.diags.is_empty(), "{}: {:#?}", own.name, one.diags);
        assert!(one.uses.is_empty(), "{:?}", one.uses);
        assert_eq!(one.widgets.iter().map(|widget| (widget.name.as_str(), widget.is_own)).collect::<Vec<_>>(), [(own.name, true)], "and no other is read");
        assert!(own.file.starts_with("<gogo>/") && own.text.contains(&format!("widget {} ", own.name)));
    }
    assert!(compiled("View v { Label l text=\"x\" }", &[]).widgets.is_empty(), "a page that names none reads none");
}

/// The types `src/own_widgets/names.rs` gives their parts are what a build
/// writes for them.
///
/// Red when a file of theirs changed: run this test with `GOGO_WRITE_NAMES=1`.
#[test]
fn their_types_are_what_a_build_writes() {
    let page: Page = built(&format!("View v {{ Column c {{ {} }} }}", OWN_WIDGETS.iter().enumerate().map(|(at, own)| format!("{} w{at}\n", own.name)).collect::<String>()));
    let code: String = format!("//! Written by the test `their_types_are_what_a_build_writes`: the parts of\n//! gogo's own widgets by name, the same in every program.\n\nuse crate as gogo_ui;\n{}", emit_widget_names(&[("own", &page)], &[]).expect("their names"));
    let file: String = format!("{}/src/own_widgets/names.rs", env!("CARGO_MANIFEST_DIR"));
    if std::env::var_os("GOGO_WRITE_NAMES").is_some() {
        std::fs::write(&file, &code).expect("the file can be written");
    }
    let there: String = std::fs::read_to_string(&file).expect("the file").replace("\r\n", "\n");
    assert!(there == code, "src/own_widgets/names.rs is older than their .gogo files: run this test with GOGO_WRITE_NAMES=1");
    let own: Vec<&str> = OWN_WIDGETS.iter().map(|own| own.name).collect();
    let of_program: String = emit_widget_names(&[("own", &page)], &own).expect("their names");
    assert!(of_program.contains("pub use gogo_ui::own_widgets::ProgressBarNames;") && !of_program.contains("pub struct"), "{of_program}");
}

/// A widget of the program's own with the name of one of gogo's is used in its
/// place, wherever it is declared: on the page, or in a file it uses.
#[test]
fn a_programs_own_widget_of_that_name_wins() {
    let own: &str = "widget ProgressBar $value=0 {\n    Rectangle mine 10x10, color=red\n}\n";
    for (source, files) in [(format!("{own}View v {{ ProgressBar bar value=5 }}"), Vec::new()), (format!("View v {{ ProgressBar bar value=5 }}\n{own}"), Vec::new()), ("uses \"bar.gogo\"\nView v { ProgressBar bar value=5 }".to_string(), vec![("bar.gogo", own)])] {
        let program: Compiled = compiled(&source, &files);
        assert!(program.diags.is_empty(), "{:#?}", program.diags);
        assert!(program.page.find("bar/track").is_none(), "{source}");
        assert_eq!(program.widgets.iter().map(|widget| widget.is_own).collect::<Vec<_>>(), [false]);
    }
}

/// A bar is full to its value, in the page's colors: the palette's, a `theme`'s
/// own `accent`, a style for every bar, or a word on its line.
#[test]
fn a_progress_bar_is_full_to_its_value() {
    let bar = |theme: &str, line: &str| -> Vec<(RectEpx, Color_Straight_Srgb_4xU8_RGBA)> {
        let mut page: Page = built(&format!("{theme}\nView v {{ ProgressBar bar width=200, halign=left, valign=top{line} }}"));
        let mut rt: Runtime = Runtime::new(&page);
        let names: ProgressBarNames = ProgressBarNames::bind(&page, "bar").expect("its parts");
        rt.set_value(&mut page, names.root, 25.0);
        boxes(&mut page, &mut rt)
    };
    let plain = bar("", "");
    assert_eq!(plain.iter().map(|(rect, _)| *rect).collect::<Vec<_>>(), [RectEpx::new(0.0, 0.0, 200.0, 4.0), RectEpx::new(0.0, 0.0, 50.0, 4.0)]);
    let green: Color_Straight_Srgb_4xU8_RGBA = Color_Straight_Srgb_4xU8_RGBA::opaque(0x00CC44);
    for (theme, line) in [("theme { accent = #00CC44 }", ""), ("style Green for=ProgressBar, slot.done.background=#00CC44\ntheme { ProgressBar .Green }", ""), ("", ", slot.done.background=#00CC44"), ("", ", height=9, slot.done.background=#00CC44")] {
        assert_eq!(bar(theme, line)[1].1, green, "{theme}{line}");
    }
    assert_eq!(bar("", ", height=9")[1].0.h.0, 9.0);
}

/// 1 is On, at the left, in the accent color; 0 is Off, at the right, in none.
#[test]
fn a_switch_is_in_the_accent_color_when_it_is_on() {
    let mut page: Page = built("theme { accent = #00CC44 }\nView v { OnOffSwitch music value=1, halign=left, valign=top }");
    let mut rt: Runtime = Runtime::new(&page);
    let names: OnOffSwitchNames = OnOffSwitchNames::bind(&page, "music").expect("its parts");
    let green: Color_Straight_Srgb_4xU8_RGBA = Color_Straight_Srgb_4xU8_RGBA::opaque(0x00CC44);
    let plate = |page: &mut Page, rt: &mut Runtime| *boxes(page, rt).last().expect("the plate");
    assert_eq!(plate(&mut page, &mut rt), (RectEpx::new(0.0, 0.0, 36.0, 22.0), green), "on from the first frame");
    rt.set_checked(&mut page, names.root, false);
    let off = plate(&mut page, &mut rt);
    assert!(off.0 == RectEpx::new(36.0, 0.0, 36.0, 22.0) && off.1 != green, "{off:?}");
    assert!(!rt.has(names.root, SELECTED));
    rt.set_checked(&mut page, names.root, true);
    assert_eq!(plate(&mut page, &mut rt).1, green);
}

/// What is pressed or typed in the bar goes to the page's one handler, and its
/// field takes the words the line gives.
#[test]
fn a_find_bar_tells_the_page_with_one_signal() {
    let page: Page = built("View v { FindBar find placeholder=\"Find a moon\", on:asked=Find }");
    let names: FindBarNames = FindBarNames::bind(&page, "find").expect("its parts");
    for (node, event) in [(names.text, "edit"), (names.text, "key"), (names.back, "activate"), (names.next, "activate"), (names.close, "activate"), (names.more, "activate")] {
        let (first, count): (u32, u32) = page.nodes[node].handlers;
        let handler = page.handlers[first as usize..(first + count) as usize].iter().find(|handler| page.str(handler.event) == event).unwrap_or_else(|| panic!("no on:{event}"));
        assert!(matches!(handler.action, gogo_ui::page::Action::Named(name) if page.str(name) == "Find"), "{handler:?}");
    }
}
