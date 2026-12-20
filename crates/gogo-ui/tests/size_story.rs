//! Why a box is as big as it is (`size_story`), and the line each of its
//! words is written on (`Compiled::word_lines`): what a preview shows
//! beside a box picked in it.

use gogo_ui::layout::{FixedAdvance, RectEpx};
use gogo_ui::page::State;
use gogo_ui::runtime::Runtime;
use gogo_ui::{CompileOptions, Compiled, Epx, Kind, NodeId, Page, PropKey, SizeStory, SizeWhy, compile, compile_with, resolve, size_story};

const VIEW: RectEpx = RectEpx::new(0.0, 0.0, 400.0, 800.0);
/// What `FixedAdvance` answers at the default font size (15): the width
/// of one letter.
const LETTER: f32 = 8.25;

fn page(src: &str) -> Page {
    let c: Compiled = compile(src, &|_| None);
    assert!(!gogo_ui::has_errors(&c.diags), "{src}\n{:#?}", c.diags);
    c.page
}

/// The story of box `name` of the page `src` makes, in a 400 x 800 view.
fn story(src: &str, name: &str) -> SizeStory {
    let page: Page = page(src);
    let rt: Runtime = Runtime::new(&page);
    let look = resolve(&page, &rt);
    let id: NodeId = page.find(name).unwrap_or_else(|| panic!("no node `{name}`"));
    size_story(&page, &look, VIEW, &FixedAdvance, id)
}

fn near(a: Epx, b: f32) -> bool {
    (a.0 - b).abs() < 0.01
}

/// A file's path cut to the room its Row leaves, with the button after
/// it still in view: the path gives way, the button hugs its words.
///
/// Red when a cut label in a Row is told as hugging, or the room it
/// gave way to is not its words'.
#[test]
fn a_cut_path_in_a_row_gives_way() {
    let src: &str = "View v {\n Row r width=200, spacing=4 {\n  Label path text=\"crates/app/ui/effect_select.gogo\", clip_text=path\n  Button copy text=\"Copy\", padding=0\n }\n}\n";
    let path: SizeStory = story(src, "path");
    let words: f32 = 32.0 * LETTER;
    assert_eq!(path.width.why, SizeWhy::GivesWay { words: Epx(words) }, "{path:#?}");
    assert!(near(path.width.size, 200.0 - 4.0 - 4.0 * LETTER), "{path:#?}");
    let copy: SizeStory = story(src, "copy");
    assert_eq!(copy.width.why, SizeWhy::Hugs, "{copy:#?}");
    let line = copy.parent.and_then(|parent| parent.line).expect("a Row lays its boxes in a line");
    assert!(line.is_across && line.place == 1 && line.count == 2, "{line:#?}");
    assert!(near(line.others, path.width.size.0) && near(line.spacing, 4.0), "{line:#?}");
}

/// A box with no size word and no alignment in a Column takes the
/// Column's width; down the Column it is as tall as what it holds.
///
/// Red when a stretched box is told as filling by a word, or its height
/// as stretched.
#[test]
fn a_box_with_no_size_word_stretches_across_a_column() {
    let s: SizeStory = story("View v {\n Column c padding=10 {\n  Label title text=\"Title\"\n }\n}\n", "title");
    assert_eq!(s.width.why, SizeWhy::FillsRoom { room: Epx(380.0), is_stretched: true }, "{s:#?}");
    assert_eq!(s.height.why, SizeWhy::Hugs, "{s:#?}");
    let parent = s.parent.expect("a Column placed it");
    assert_eq!((parent.kind, parent.room.w), (Kind::Column, Epx(380.0)));
}

/// A written number, `fill` along a Row's line, and the page's root.
///
/// Red when a number written is not told as written, or the room a
/// `fill` box shares is not what the other boxes leave.
#[test]
fn a_written_number_and_a_fill_along_a_row() {
    let src: &str = "View v {\n Row r spacing=10 {\n  Rectangle fixed width=60, height=20\n  Rectangle rest width=fill, height=20\n }\n}\n";
    let fixed: SizeStory = story(src, "fixed");
    assert_eq!((fixed.width.why, fixed.height.why), (SizeWhy::Written, SizeWhy::Written), "{fixed:#?}");
    let rest: SizeStory = story(src, "rest");
    assert_eq!(rest.width.why, SizeWhy::FillsLine { left: Epx(330.0), sharers: 0 }, "{rest:#?}");
    let root: SizeStory = story(src, "v");
    assert_eq!(root.width.why, SizeWhy::FillsRoom { room: Epx(400.0), is_stretched: true }, "{root:#?}");
    assert!(root.parent.is_none());
}

/// A cap and a floor that bind.
///
/// Red when a box cut to its `max_width=` or raised to its `min_width=`
/// is told as hugging.
#[test]
fn a_cap_and_a_floor_that_bind() {
    let src: &str = "View v {\n Column c {\n  Label capped text=\"aaaa bbbb cccc dddd\", max_width=60, halign=left\n  Button floored text=\"a\", min_width=80, halign=left\n }\n}\n";
    let capped: SizeStory = story(src, "capped");
    assert_eq!(capped.width.why, SizeWhy::Cap, "{capped:#?}");
    assert!(near(capped.width.size, 60.0));
    let floored: SizeStory = story(src, "floored");
    assert_eq!(floored.width.why, SizeWhy::Floor, "{floored:#?}");
}

/// A box that would fill its room but holds more than the room: it is as
/// wide as what it holds, and pokes past. The page's root, wider than the
/// view, and the Column in it, which fills the root.
///
/// Red when such a box is told as filling the room.
#[test]
fn a_box_larger_than_its_room_is_as_big_as_what_it_holds() {
    let long: String = "aaaa bbbb cccc dddd eeee ffff gggg hhhh ".repeat(2);
    let src: String = format!("View v {{\n Column wide {{\n  Label words text=\"{}\"\n }}\n}}\n", long.trim_end());
    let root: SizeStory = story(&src, "v");
    assert_eq!(root.width.why, SizeWhy::Content { room: Epx(400.0) }, "{root:#?}");
    assert!(near(root.width.size, 79.0 * LETTER));
    let wide: SizeStory = story(&src, "wide");
    assert_eq!(wide.width.why, SizeWhy::FillsRoom { room: Epx(79.0 * LETTER), is_stretched: true }, "{wide:#?}");
}

/// The lines of a box's words: its line, a style above it, a style in a
/// file it `uses`, and a `when` of that style; and nothing kept without
/// the switch.
///
/// Red when a word's line is not the line that wrote it, a `when` from a
/// used file is not given that file, or a compile that did not ask keeps
/// any.
#[test]
fn each_word_of_a_box_has_its_line_and_file() {
    let look: &str = "style Tool padding=4 {\n    when hovered background=#FF0000\n}\n";
    let src: &str = "uses \"look.gogo\"\nstyle Wide width=200\nView v {\n    Panel p .Wide, .Tool, height=40\n}\n";
    let loader = |name: &str| (name == "look.gogo").then(|| look.to_string());
    let c: Compiled = compile_with(src, &loader, CompileOptions { keeps_word_lines: true, ..CompileOptions::default() });
    assert!(!gogo_ui::has_errors(&c.diags), "{:#?}", c.diags);
    let p: NodeId = c.page.find("p").expect("the Panel");
    let words: Vec<(PropKey, &str, u32)> = c.word_lines.of(p).map(|word| (word.key, word.file, word.line)).collect();
    assert_eq!(words, vec![(PropKey::Width, "", 2), (PropKey::Padding, "look.gogo", 1), (PropKey::Height, "", 4)]);
    let node = &c.page.nodes[p];
    let whens: Vec<(String, Option<&str>, u32)> = c.page.whens[node.whens.0 as usize..(node.whens.0 + node.whens.1) as usize].iter().map(|w| (w.state.word(&c.page), c.word_lines.when_file(w), w.line)).collect();
    assert_eq!(whens, vec![("hovered".to_string(), Some("look.gogo"), 2)]);
    assert_eq!(State::Hovered.word(&c.page), "hovered");
    let plain: Compiled = compile_with(src, &loader, CompileOptions::default());
    assert_eq!(plain.word_lines.of(p).count(), 0, "kept with no switch");
}

/// How many widgets' bodies the line of a box is in, and of each line that
/// places it: 0 for a line of the View, also when a widget placed there holds
/// the box; a row's template counts as the page that writes it.
///
/// Red when a box given to a widget to hold counts as one of its body, or a
/// widget in another's body as one of the View.
#[test]
fn a_box_says_how_many_widgets_its_line_is_in() {
    let src: &str = "widget Chip $text=\"\" { Label text=$text }\nwidget Tile $label=\"\" {\n    Panel {\n        Column { Chip inside text=$label }\n        slot\n    }\n}\nView v {\n    Column {\n        Tile one label=\"One\" { Label held text=\"Held\" }\n        List names height=100 {\n            template ListItem $title=\"\" { Chip named text=$title }\n            repeat rows by $item.id { ListItem title=$item.title }\n            empty { }\n        }\n    }\n}\n";
    let c: Compiled = compile_with(src, &|_| None, CompileOptions { keeps_word_lines: true, ..CompileOptions::default() });
    assert!(!gogo_ui::has_errors(&c.diags), "{:#?}", c.diags);
    let says = |name: &str| -> (u32, Vec<(u32, u32)>) {
        let node: NodeId = c.page.node_ids().find(|node| c.page.str(c.page.nodes[node.index()].name) == name).unwrap_or_else(|| panic!("no `{name}` among {:?}", c.page.node_ids().map(|node| c.page.str(c.page.nodes[node.index()].name)).collect::<Vec<_>>()));
        (c.word_lines.widget_depth(node), c.word_lines.placing_lines(node).map(|placing| (placing.line, placing.depth)).collect())
    };
    assert_eq!(says("v"), (0, vec![]));
    assert_eq!(says("one"), (1, vec![(10, 0)]), "the Tile's own Panel, placed by the View");
    assert_eq!(says("one/inside"), (2, vec![(4, 1)]), "a Chip's Label, placed by the Tile's body");
    assert_eq!(says("held"), (0, vec![]), "written in the View, in the Tile's slot");
    let named: NodeId = c.page.node_ids().find(|node| c.word_lines.placing_lines(*node).any(|placing| placing.line == 12)).expect("the template's Chip");
    assert_eq!((c.word_lines.widget_depth(named), c.word_lines.placing_lines(named).map(|placing| (placing.line, placing.depth)).collect::<Vec<(u32, u32)>>()), (1, vec![(12, 0), (13, 0)]), "a template's line is the View's, as the row's is");
    let plain: Compiled = compile_with(src, &|_| None, CompileOptions::default());
    assert!(plain.page.node_ids().all(|node| plain.word_lines.widget_depth(node) == 0), "kept with no switch");
}
