//! Text themes: the looks of a rich text's parts, written once
//! (`text_theme Reader { h2 font_size=22 }`) and picked by a Label, a
//! Document, a box for everything under it, or the whole page
//! (docs/todo-richtext.md, RT9).
#![cfg(feature = "markdown")]

use gogo_ui::layout::{FixedAdvance, RectEpx};
use gogo_ui::rich::{RichStr, TextFormat};
use gogo_ui::runtime::Runtime;
use gogo_ui::{Color_Straight_Srgb_4xU8_RGBA, Draw, Epx, KeptFrame, NodeId, Page, PropKey, Value, compile, has_errors};

const VIEW: RectEpx = RectEpx::new(0.0, 0.0, 400.0, 800.0);

struct Fx {
    page: Page,
    rt: Runtime,
    kept: KeptFrame,
    draws: Vec<Draw>,
}

impl Fx {
    fn new(src: &str) -> Fx {
        let c = compile(src, &|_| None);
        assert!(!has_errors(&c.diags), "{:#?}", c.diags);
        let rt = Runtime::new(&c.page);
        let mut fx = Fx { page: c.page, rt, kept: KeptFrame::default(), draws: Vec::new() };
        fx.frame();
        fx
    }

    fn frame(&mut self) {
        self.rt.tick(&mut self.page, 0.0);
        self.kept.frame_retained(&mut self.rt, &mut self.page, VIEW, &FixedAdvance, &mut self.draws, None);
    }

    fn id(&self, name: &str) -> NodeId {
        self.page.find(name).unwrap_or_else(|| panic!("no node `{name}`"))
    }

    /// Shows `markdown` on the Label or the Document `name`, and draws a
    /// frame.
    fn show(&mut self, name: &str, markdown: &str) {
        let node: NodeId = self.id(name);
        self.rt.set_markdown(&mut self.page, node, markdown);
        self.frame();
    }

    /// The format of the words `words` on the Label `name`.
    fn label_format(&self, name: &str, words: &str) -> TextFormat {
        let rich: RichStr<'_> = self.rt.rich_of(&self.page, self.id(name)).expect("a rich text");
        let spans: Vec<(String, TextFormat)> = rich.spans().map(|(bytes, format)| (rich.text()[bytes].to_string(), rich.format(format).clone())).collect();
        spans.iter().find(|(shown, _)| shown == words).unwrap_or_else(|| panic!("no words {words:?} in {spans:?}")).1.clone()
    }

    /// The format of the first run of the drawn block whose words are
    /// `words`, and where it is drawn.
    fn drawn_block(&self, words: &str) -> (TextFormat, RectEpx) {
        self.draws
            .iter()
            .find_map(|draw| match draw {
                Draw::RichText { rich, rect, .. } if self.page.rich(*rich).text() == words => {
                    let rich: RichStr<'_> = self.page.rich(*rich);
                    Some((rich.format(rich.runs()[0].format).clone(), *rect))
                }
                _ => None,
            })
            .unwrap_or_else(|| panic!("no block {words:?} drawn"))
    }

    /// The plates and lines drawn in `color`, each with its corner (a
    /// line's is 0).
    fn quads_in(&self, color: u32) -> Vec<(RectEpx, Epx)> {
        let color: Color_Straight_Srgb_4xU8_RGBA = Color_Straight_Srgb_4xU8_RGBA::opaque(color);
        self.draws
            .iter()
            .filter_map(|draw| match draw {
                Draw::Quad { rect, color: drawn, corner, .. } if *drawn == color => Some((*rect, *corner)),
                Draw::Line { rect, color: drawn, .. } if *drawn == color => Some((*rect, Epx::ZERO)),
                _ => None,
            })
            .collect()
    }
}

/// The codes `src` builds with.
fn codes(src: &str) -> Vec<String> {
    compile(src, &|_| None).diags.iter().filter(|diag| diag.code.starts_with('G')).map(|diag| diag.code.to_string()).collect()
}

/// The message of the first diagnostic of `code` `src` builds with.
fn message(src: &str, code: &str) -> String {
    let c = compile(src, &|_| None);
    c.diags.iter().find(|diag| diag.code == code).unwrap_or_else(|| panic!("no {code} in {:?}", codes(src))).message.clone()
}

const MARKDOWN: &str = "# Title\n\nSee [why](https://example.com/why).";

/// The page's text theme gives every Label its parts' looks; a Label's
/// own `text_theme=` wins, and a box's `theme text_theme=…` line picks
/// one for every Label under it.
///
/// Red when a Label takes gogo's looks under a page's text theme, or a
/// nearer pick does not win.
#[test]
fn the_page_picks_a_text_theme_and_a_nearer_pick_wins() {
    let mut fx: Fx = Fx::new(
        r#"
text_theme Reader {
    h1 font_size=40
}
text_theme Plain {
    h1 font_size=18, font_weight=regular
}
theme {
    text_theme = Reader
}
View v {
    Column c {
        Label page_wide
        Label own text_theme=Plain
        Column under {
            theme text_theme=Plain
            Label inside
        }
    }
}
"#,
    );
    for name in ["page_wide", "own", "inside"] {
        fx.show(name, MARKDOWN);
    }
    let size_and_bold = |format: TextFormat| (format.font_size, format.is_bold);
    assert_eq!(size_and_bold(fx.label_format("page_wide", "Title")), (Some(Epx(40.0)), true));
    assert_eq!(size_and_bold(fx.label_format("own", "Title")), (Some(Epx(18.0)), false));
    assert_eq!(size_and_bold(fx.label_format("inside", "Title")), (Some(Epx(18.0)), false));
}

/// `.Base` starts a text theme from another's words, written above or
/// below it: the nearer block's word wins, the parent's others stay.
///
/// Red when a parent's words are lost, or a parent's word beats the
/// child's.
#[test]
fn a_text_theme_starts_from_another_and_the_nearer_word_wins() {
    let mut fx: Fx = Fx::new(
        r#"
text_theme Child .Base {
    h1 font_size=30
}
text_theme Base {
    h1 font_size=40, italic=true
    link font_color=#FF0000
}
View v {
    Label notes text_theme=Child
}
"#,
    );
    fx.show("notes", MARKDOWN);
    let title: TextFormat = fx.label_format("notes", "Title");
    assert_eq!((title.font_size, title.is_italic), (Some(Epx(30.0)), true));
    assert_eq!(fx.label_format("notes", "why").color, Some(Color_Straight_Srgb_4xU8_RGBA::opaque(0xFF0000)));
}

/// A text theme that starts from two has the words of both, and of a word both
/// have the later one's.
#[test]
fn a_text_theme_starts_from_two() {
    let mut fx: Fx = Fx::new("text_theme Large {\n    h1 font_size=40, italic=true\n}\ntext_theme Red {\n    h1 font_size=30\n    link font_color=#FF0000\n}\ntext_theme Both .Large .Red { }\nView v {\n    Label notes text_theme=Both\n}\n");
    fx.show("notes", MARKDOWN);
    let title: TextFormat = fx.label_format("notes", "Title");
    assert_eq!((title.font_size, title.is_italic), (Some(Epx(30.0)), true));
    assert_eq!(fx.label_format("notes", "why").color, Some(Color_Straight_Srgb_4xU8_RGBA::opaque(0xFF0000)));
}

/// A theme variant picks its own text theme: turned dark, a Label and a
/// Document show their text in the dark block's text theme.
///
/// Red when the text keeps the text theme it was read in.
#[test]
fn the_theme_variant_picks_its_text_theme() {
    let mut fx: Fx = Fx::new(
        r#"
text_theme Day {
    h1 font_size=40
}
text_theme Night {
    h1 font_size=20
}
theme {
    text_theme = Day
}
theme dark {
    text_theme = Night
}
View v {
    Column c valign=top {
        Label notes
        Document doc height=300
    }
}
"#,
    );
    fx.show("notes", MARKDOWN);
    fx.show("doc", MARKDOWN);
    assert_eq!(fx.label_format("notes", "Title").font_size, Some(Epx(40.0)));
    assert_eq!(fx.drawn_block("Title").0.font_size, Some(Epx(40.0)));
    fx.rt.set_theme_variant(&fx.page, "dark");
    fx.frame();
    assert_eq!(fx.label_format("notes", "Title").font_size, Some(Epx(20.0)));
    assert_eq!(fx.drawn_block("Title").0.font_size, Some(Epx(20.0)));
}

/// A text theme's `code font=` shows code in that font: a Document's
/// block of code, and code in a line on a Label.
///
/// Red when the `code` line's font is not read: code shows in the text's
/// own font, and columns written with spaces do not line up.
#[test]
fn code_shows_in_the_text_themes_code_font() {
    let mut fx: Fx = Fx::new(
        r#"
text_theme Reader {
    code font="res://fonts/mono.ttf"
}
theme {
    text_theme = Reader
}
View v {
    Column c valign=top {
        Label notes wrap=true, width=fill
        Document doc height=400
    }
}
"#,
    );
    fx.show("notes", "Run `cargo test` now.");
    fx.show("doc", "Before.\n\n```\nlet a = 1;\n```");
    let font_of = |format: TextFormat| format.font.as_ref().map(|font| font.as_str().to_string());
    assert_eq!(font_of(fx.label_format("notes", "cargo test")).as_deref(), Some("res://fonts/mono.ttf"));
    assert_eq!(font_of(fx.drawn_block("let a = 1;").0).as_deref(), Some("res://fonts/mono.ttf"));
    assert_eq!(font_of(fx.drawn_block("Before.").0), None, "words keep the text's own font");
}

/// A text theme's `task` line gives a task's box its size (`- [ ]`,
/// `- [x]`); with no `task` line the box is 0.8 of the text's size. Its
/// look is no word of the line: `color=` is refused.
///
/// Red when the `task` line's `size=` is read by nothing, or the line
/// takes a word of the box's look.
#[test]
fn a_tasks_box_takes_its_text_themes_look() {
    let mut fx: Fx = Fx::new(
        r#"
text_theme Reader {
    task size=14
}
View v {
    Column c valign=top {
        Document plain height=200, font_size=20
        Document doc height=200, text_theme=Reader
    }
}
"#,
    );
    fx.show("plain", "- [ ] a task to do");
    fx.show("doc", "- [x] a task done");
    let task_of = |words: &str| -> (gogo_ui::LineBox, TextFormat) {
        let rich: RichStr<'_> = fx.draws.iter().find_map(|draw| match draw {
            Draw::RichText { rich, .. } if fx.page.rich(*rich).text().ends_with(words) => Some(fx.page.rich(*rich)),
            _ => None,
        }).unwrap_or_else(|| panic!("no block {words:?} drawn"));
        let line_box: gogo_ui::LineBox = rich.boxes()[0];
        (line_box, rich.format(rich.format_at(line_box.at as usize)).clone())
    };
    let (plain, plain_format) = task_of("a task to do");
    assert_eq!((plain.task, plain.size, plain.corner, plain_format.color), (Some(gogo_ui::TaskMark::ToDo), gogo_ui::SizeEpx::new(16.0, 16.0), Epx(3.2), None));
    let (done, done_format) = task_of("a task done");
    assert_eq!((done.task, done.size, done.corner, done_format.color), (Some(gogo_ui::TaskMark::Done), gogo_ui::SizeEpx::new(14.0, 14.0), Epx(2.8), None));
    assert_eq!(codes("text_theme Reader {\n    task color=#C00000\n}\nView v {\n    Document doc\n}\n"), vec!["G6009"]);
}

/// A Document's blocks take their text theme's looks: a block of code's
/// plate, corners and room; a quote's bar; a rule; a list's room and
/// bullet; the room between blocks.
///
/// Red when a word of `code_block`, `quote_bar`, `rule`, `list` or the
/// text theme's `spacing=` is read by nothing.
#[test]
fn a_documents_blocks_take_their_text_themes_looks() {
    let mut fx: Fx = Fx::new(
        r#"
text_theme Reader spacing=30 {
    code_block background=#112233, corner_radius=6, padding=12
    quote_bar color=#FF0000, width=5
    rule color=#00FF00, height=4
    list indent=40, bullet="–"
}
View v {
    Column c valign=top {
        Document doc height=700, text_theme=Reader
    }
}
"#,
    );
    fx.show("doc", "Para one.\n\n```\ncode\n```\n\n> quoted\n\n---\n\n- item");
    let (_, para): (TextFormat, RectEpx) = fx.drawn_block("Para one.");
    let plates: Vec<(RectEpx, Epx)> = fx.quads_in(0x112233);
    assert_eq!(plates.len(), 1, "one block of code's plate");
    let (plate, corner): (RectEpx, Epx) = plates[0];
    assert_eq!(corner, Epx(6.0));
    assert_eq!(plate.y - (para.y + para.h), Epx(30.0), "the text theme's room between blocks");
    let (_, code): (TextFormat, RectEpx) = fx.drawn_block("code");
    assert_eq!((code.x - plate.x, code.y - plate.y), (Epx(12.0), Epx(12.0)), "the code's room in its plate");
    let bars: Vec<(RectEpx, Epx)> = fx.quads_in(0xFF0000);
    assert_eq!(bars.len(), 1, "one quote's bar");
    assert_eq!(bars[0].0.w, Epx(5.0));
    let rules: Vec<(RectEpx, Epx)> = fx.quads_in(0x00FF00);
    assert_eq!(rules.len(), 1, "one rule");
    assert_eq!(rules[0].0.h, Epx(4.0));
    let (_, item): (TextFormat, RectEpx) = fx.drawn_block("item");
    assert_eq!(item.x - para.x, Epx(40.0), "the list's room");
    assert!(fx.draws.iter().any(|draw| matches!(draw, Draw::RichText { rich, .. } if fx.page.rich(*rich).text() == "–")), "the text theme's bullet");
}

/// A Document's tables take their text theme's `table` line: their lines
/// in `border_color=`, the head row on `header_background=`, `padding=`
/// of room around a cell's words; gogo's lines are the text's color,
/// dimmer, with no plate under the head. A palette word is a color there.
///
/// Red when a word of `table` is read by nothing, or a palette word on
/// `header_background=` paints nothing.
#[test]
fn a_documents_tables_take_their_text_themes_looks() {
    let mut fx: Fx = Fx::new(
        r#"
text_theme Reader {
    table border_color=#FF0000, header_background=#00FF00, padding=10
}
View v {
    Column c valign=top {
        Document doc height=700, text_theme=Reader
    }
}
"#,
    );
    fx.show("doc", "| a | b |\n|---|---|\n| 1 | 2 |");
    let plates: Vec<(RectEpx, Epx)> = fx.quads_in(0x00FF00);
    assert_eq!(plates.len(), 1, "the head row's plate");
    assert_eq!(fx.quads_in(0xFF0000).len(), 9, "above and left of each row, right of each cell, below the last");
    let (format, a): (TextFormat, RectEpx) = fx.drawn_block("a");
    assert!(format.is_bold, "the head row is bold");
    assert_eq!((a.x - plates[0].0.x, a.y - plates[0].0.y), (Epx(11.0), Epx(11.0)), "the line and the room");
    let mut named: Fx = Fx::new("text_theme Named { table header_background=accent }\nView v {\n    Column c valign=top {\n        Document doc height=700, text_theme=Named\n    }\n}\n");
    named.show("doc", "| a |\n|---|\n| 1 |");
    let accent: Color_Straight_Srgb_4xU8_RGBA = gogo_ui::page::palette_color("accent").expect("the palette's accent");
    assert!(named.draws.iter().any(|draw| matches!(draw, Draw::Quad { color, .. } if *color == accent)), "a palette word on the head's plate");
    let mut plain: Fx = Fx::new("View v {\n    Column c valign=top {\n        Document doc height=700\n    }\n}\n");
    plain.show("doc", "| a | b |\n|---|---|\n| 1 | 2 |");
    let (format, a): (TextFormat, RectEpx) = plain.drawn_block("a");
    assert!(format.is_bold, "gogo's head row is bold too");
    let lines: Vec<RectEpx> = plain.draws.iter().filter_map(|draw| match draw { Draw::Line { rect, color, .. } if rect.w.min(rect.h) == Epx(1.0) && color.0[3] < 255 => Some(*rect), _ => None }).collect();
    assert_eq!(lines.len(), 9, "gogo's lines, dimmer than the text");
    let left: Epx = lines.iter().map(|line| line.x).fold(Epx(f32::MAX), Epx::min);
    assert!((a.x - left - Epx(1.0 + 15.0 * 0.35)).0.abs() < 0.01, "a line and 0.35 em of room at 15 epx: {a:?} from {left:?}");
}

/// The words of a text that are in the accent follow the one code picks
/// (`Runtime::set_accent`), in the same frame: a link of Markdown, on a Label
/// and in a Document, by the text theme's `link font_color=accent`.
///
/// Red when a link stays blue in a text that was shown before the pick.
#[test]
fn words_in_the_accent_follow_the_one_code_picks() {
    const GREEN: Color_Straight_Srgb_4xU8_RGBA = Color_Straight_Srgb_4xU8_RGBA::opaque(0x20C060);
    let src: &str = "text_theme Reader { link font_color=accent }\ntheme {\n    text_theme = Reader\n    accent = #2060FF\n}\nView v {\n    Column c {\n        Label note\n        Document doc height=300\n    }\n}\n";
    let mut fx: Fx = Fx::new(src);
    fx.show("note", "[why](https://example.com/why)");
    fx.show("doc", "[there](https://example.com/there)");
    let colors = |fx: &Fx| [fx.label_format("note", "why"), fx.drawn_block("there").0].map(|format| format.color);
    assert_eq!(colors(&fx), [Some(Color_Straight_Srgb_4xU8_RGBA::opaque(0x2060FF)); 2]);
    fx.rt.set_accent(&mut fx.page, GREEN);
    fx.frame();
    assert_eq!(colors(&fx), [Some(GREEN); 2]);
    fx.rt.set_accent(&mut fx.page, None);
    fx.frame();
    assert_eq!(colors(&fx), [Some(Color_Straight_Srgb_4xU8_RGBA::opaque(0x2060FF)); 2]);
}

/// A Document's own `spacing=` is the room under its statics, as a
/// Column's is between its children; the room between its blocks is its
/// text theme's, gogo's without one.
///
/// Red when a Document's `spacing=` moves its blocks apart, or no longer
/// moves its text below its statics.
#[test]
fn a_documents_spacing_is_the_room_under_its_statics() {
    let mut fx: Fx = Fx::new(
        r#"
View v {
    Column c valign=top {
        Document doc height=600, spacing=50 {
            Label title text="Title", height=40
        }
    }
}
"#,
    );
    fx.show("doc", "First.\n\nSecond.");
    let title: RectEpx = fx.kept.rects()[fx.id("title").index()];
    let (_, first): (TextFormat, RectEpx) = fx.drawn_block("First.");
    let (_, second): (TextFormat, RectEpx) = fx.drawn_block("Second.");
    assert_eq!(first.y - (title.y + title.h), Epx(50.0), "the Document's room under its statics");
    assert_eq!(second.y - (first.y + first.h), Epx(15.0 * 0.75), "gogo's room between blocks: three quarters of the 15 epx text");
}

/// A Label's lists take their text theme's bullet, as a Document's do.
///
/// Red when a Label's Markdown keeps gogo's bullet under a text theme
/// that writes another.
#[test]
fn a_labels_lists_take_their_text_themes_bullet() {
    let mut fx: Fx = Fx::new("text_theme Dashes { list bullet=\"–\" }\nView v { Label notes text_theme=Dashes }");
    fx.show("notes", "- one\n- two");
    let notes: NodeId = fx.id("notes");
    assert_eq!(fx.rt.text_of(&fx.page, notes), Some("– one\n– two"));
}

/// A text theme named like a theme variant is refused (G6007): `theme
/// dark { text_theme = … }` would read as either.
///
/// Red when `text_theme dark` or one named like a declared variant
/// builds.
#[test]
fn a_text_theme_named_like_a_theme_variant_is_refused() {
    let dark: &str = "text_theme dark { h1 font_weight=bold }\nView v { Label l }";
    assert_eq!(codes(dark), vec!["G6007"]);
    assert!(message(dark, "G6007").contains("theme dark { text_theme = Reader }"), "{}", message(dark, "G6007"));
    assert_eq!(codes("theme sepia { $ink = #333333 }\ntext_theme sepia { h1 font_weight=bold }\nView v { Label l }"), vec!["G6007"]);
    assert_eq!(codes("text_theme sepia { h1 font_weight=bold }\ntheme sepia { $ink = #333333 }\nView v { Label l }"), vec!["G6007"]);
}

/// A `text_theme=` that picks nothing is refused (G6008): a name no block
/// has, a value that is no name, a pick in a `when`.
///
/// Red when one builds and the text takes gogo's looks with no word of
/// why.
#[test]
fn a_text_theme_pick_that_picks_nothing_is_refused() {
    let declared: &str = "text_theme Reader { h1 font_weight=bold }\n";
    assert_eq!(codes(&format!("{declared}View v {{ Label l text_theme=Raeder }}")), vec!["G6008"]);
    assert!(message(&format!("{declared}View v {{ Label l text_theme=Raeder }}"), "G6008").contains("Reader"), "suggests the near name");
    assert_eq!(codes(&format!("{declared}View v {{ Label l text_theme=\"Reader\" }}")), vec!["G6008"]);
    assert_eq!(codes(&format!("{declared}theme {{ text_theme = Nothing }}\nView v {{ Label l }}")), vec!["G6008"]);
    assert_eq!(codes(&format!("{declared}View v {{ Column c {{ theme text_theme=Nothing\nLabel l }} }}")), vec!["G6008"]);
    assert_eq!(codes(&format!("{declared}View v {{ Label l disabled=true {{ when disabled {{ text_theme = Reader }} }} }}")), vec!["G6008"]);
    assert_eq!(codes(&format!("{declared}View v {{ Button b text_theme=Reader }}")), vec!["G2002"], "a Button's text is no rich text");
}

/// A text theme's line out of shape is refused (G6009): a part that does
/// not exist, a word its part does not take, a part or a word twice, an
/// assignment, a style, a value its part cannot read.
///
/// Red when one builds and gives no text a look.
#[test]
fn a_text_themes_line_out_of_shape_is_refused() {
    let view: &str = "\nView v { Label l }";
    for (block, says) in [
        ("text_theme T { h7 font_weight=bold }", "no part of a text"),
        ("text_theme T { heading font_weight=bold }", "no part of a text"),
        ("text_theme T { h2 color=#FF0000 }", "no word of a text theme's `h2`"),
        ("text_theme T { rule font_size=12 }", "no word of a text theme's `rule`"),
        ("text_theme T font_size=20 { h1 font_weight=bold }", "on a `text_theme` line"),
        ("text_theme T { h1 font_weight=bold\n h1 italic=true }", "written twice"),
        ("text_theme T { h1 font_weight=bold, font_weight=regular }", "written twice"),
        ("text_theme T { $x = 1 }", "in a text theme"),
        ("text_theme T Big { h1 font_weight=bold }", "`.Name` of a text theme"),
        ("text_theme T extends=Big { h1 font_weight=bold }", "`.Name` of a text theme"),
        ("text_theme T { h1 Big font_weight=bold }", "its words and nothing else"),
        ("text_theme T { code_block padding=8x4 }", "takes one length"),
        ("text_theme T { quote_bar width=fill }", "takes one length"),
        ("text_theme T { list bullet=5 }", "the letters before an item"),
        ("text_theme T { table color=#FF0000 }", "no word of a text theme's `table`"),
        ("text_theme T { table padding=8x4 }", "takes one length"),
    ] {
        let src: String = format!("{block}{view}");
        assert!(codes(&src).contains(&"G6009".to_string()), "{block}: {:?}", codes(&src));
        assert!(message(&src, "G6009").contains(says), "{block}: {}", message(&src, "G6009"));
    }
    assert!(message(&format!("text_theme T {{ h7 font_weight=bold }}{view}"), "G6009").contains("h1"), "suggests a part");
}

/// A text theme that starts from a name that is none, or from itself, is
/// refused once (G6010).
///
/// Red when one builds, or a chain is reported at each of its blocks.
#[test]
fn a_text_theme_starts_from_no_unknown_one_and_not_from_itself() {
    let view: &str = "\nView v { Label l }";
    assert_eq!(codes(&format!("text_theme Reader {{ h1 font_weight=bold }}\ntext_theme T .Raeder {{ h1 font_weight=bold }}{view}")), vec!["G6010"]);
    assert_eq!(codes(&format!("text_theme A .B {{ h1 font_weight=bold }}\ntext_theme B .A {{ h1 font_weight=bold }}{view}")), vec!["G6010"]);
    assert!(message(&format!("text_theme A .B {{ h1 font_weight=bold }}\ntext_theme B .A {{ h1 font_weight=bold }}{view}"), "G6010").contains("A → B → A"));
    assert_eq!(codes(&format!("text_theme A .A {{ h1 font_weight=bold }}{view}")), vec!["G6010"]);
    assert_eq!(codes(&format!("style Big font_size=30\ntext_theme T .Big {{ h1 font_weight=bold }}{view}")), vec!["G6010"], "a style is no text theme");
}

/// A text theme with no name, or one declared twice, is refused (G6011).
///
/// Red when one builds: a Label could not pick the first, and the second
/// would hide one of two looks.
#[test]
fn a_text_theme_with_no_name_or_twice_is_refused() {
    let view: &str = "\nView v { Label l }";
    assert_eq!(codes(&format!("text_theme {{ h1 font_weight=bold }}{view}")), vec!["G6011"]);
    assert_eq!(codes(&format!("text_theme T {{ h1 font_weight=bold }}\ntext_theme T {{ h1 italic=true }}{view}")), vec!["G6011"]);
}

/// A part's `Run` is gone: a Document takes none (G2028), and the error
/// points to a text theme.
///
/// Red when a Document's `Run h1` builds and formats nothing.
#[test]
fn a_documents_run_points_to_a_text_theme() {
    assert!(message("View v { Document d { Run h1 font_size=40 } }", "G2028").contains("text_theme"));
}

/// A theme variant that changes a Document's block looks (another bullet,
/// a token's color for the quote's bar) draws them at the next frame,
/// with the same words.
///
/// Red when a Document keeps the bullets it wrote before, or is not drawn
/// again for a look that lays nothing out.
#[test]
fn a_documents_block_looks_follow_the_theme_variant() {
    let mut fx: Fx = Fx::new(
        r#"
$bar = #FF0000
text_theme Day {
    quote_bar color=$bar
    list bullet="-"
}
text_theme Night .Day {
    list bullet="+"
}
theme {
    text_theme = Day
}
theme dark {
    $bar = #0000FF
    text_theme = Night
}
View v {
    Column c valign=top {
        Document doc height=400
    }
}
"#,
    );
    fx.show("doc", "> quoted\n\n- item");
    let has_text = |fx: &Fx, words: &str| fx.draws.iter().any(|draw| matches!(draw, Draw::RichText { rich, .. } if fx.page.rich(*rich).text() == words));
    assert!(has_text(&fx, "-") && fx.quads_in(0xFF0000).len() == 1, "Day's bullet and bar");
    fx.rt.set_theme_variant(&fx.page, "dark");
    fx.frame();
    assert!(has_text(&fx, "+") && !has_text(&fx, "-"), "Night's bullet");
    assert_eq!(fx.quads_in(0x0000FF).len(), 1, "the dark variant's bar");
    assert!(fx.quads_in(0xFF0000).is_empty());
}

/// Code picks another text theme for a Label that shows Markdown code
/// wrote: the Markdown is read again in it, at the next frame.
///
/// Red when the Label keeps the text theme its Markdown was read in.
#[test]
fn another_text_theme_code_picks_reads_a_labels_markdown_again() {
    let mut fx: Fx = Fx::new("text_theme Small { h1 font_size=20 }\ntext_theme Large { h1 font_size=40 }\nView v { Label notes text_theme=Small }");
    fx.show("notes", MARKDOWN);
    assert_eq!(fx.label_format("notes", "Title").font_size, Some(Epx(20.0)));
    let notes: NodeId = fx.id("notes");
    let large: Value = Value::VIdent(fx.page.intern_lookup("Large"));
    fx.rt.set_prop_raw(notes, PropKey::TextTheme, large);
    fx.frame();
    assert_eq!(fx.label_format("notes", "Title").font_size, Some(Epx(40.0)));
}

/// A build that asks a translation key of every shown text asks none of
/// a text theme's `bullet=`, letters and all: a mark, as gogo's own `•`
/// is, shown as written in every language. A key on one is refused.
///
/// Red when a bullet is refused for a missing key (G8002), or a key that
/// would translate nothing builds.
#[test]
fn a_bullet_needs_no_translation_key() {
    let options = || gogo_ui::CompileOptions { require_keys: true, ..gogo_ui::CompileOptions::default() };
    let c = gogo_ui::compile_with("text_theme Rings { list bullet=\"o\" }\nView v { Label notes text_theme=Rings }", &|_| None, options());
    assert!(!has_errors(&c.diags), "{:#?}", c.diags);
    let keyed = gogo_ui::compile_with("text_theme Rings { list bullet=\"o\"/ring }\nView v { Label notes text_theme=Rings }", &|_| None, options());
    assert!(keyed.diags.iter().any(|diag| diag.code == "G6009" && diag.message.contains("no translation key")), "{:#?}", keyed.diags);
}

/// Code picks another text theme for a box above a Document, one that
/// changes only how a quote's bar is drawn: the Document is drawn again
/// at the next frame.
///
/// Red when a look that lays nothing out reaches the Document's draw a
/// frame late, or never.
#[test]
fn a_look_that_lays_nothing_out_is_drawn_at_the_next_frame() {
    let mut fx: Fx = Fx::new(
        r#"
text_theme Red {
    quote_bar color=#FF0000
}
text_theme Blue {
    quote_bar color=#0000FF
}
View v {
    Column c valign=top {
        theme text_theme=Red
        Document doc height=300
    }
}
"#,
    );
    fx.show("doc", "> quoted");
    assert_eq!(fx.quads_in(0xFF0000).len(), 1);
    let column: NodeId = fx.id("c");
    let blue: Value = Value::VIdent(fx.page.intern_lookup("Blue"));
    fx.rt.set_prop_raw(column, PropKey::TextTheme, blue);
    fx.frame();
    assert_eq!(fx.quads_in(0x0000FF).len(), 1, "the new bar, at the next frame");
    assert!(fx.quads_in(0xFF0000).is_empty());
}

/// A text theme's words on a node that does not take them say where they
/// go: `indent=` and `bullet=` on a text theme's `list` line, and
/// `text_theme=` on a Label or a Document, or a box's `theme` line.
///
/// Red when the message names no home for the word.
#[test]
fn a_text_themes_word_on_a_node_says_where_it_goes() {
    assert!(message("View v { Label l indent=4 }", "G2002").contains("`list` line"));
    assert!(message("View v { Label l bullet=\"-\" }", "G2002").contains("`list` line"));
    assert!(message("text_theme T { h1 font_weight=bold }\nView v { Column c text_theme=T }", "G2002").contains("theme text_theme="));
}
