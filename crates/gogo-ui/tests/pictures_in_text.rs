//! Pictures in a rich text: Markdown's `![words](address)` on a Label and
//! a Document, found by the host (`TextMeasure::find_picture`), shown in
//! their words' place once their size is known (docs/todo-richtext.md,
//! RT7, step 3).
#![cfg(feature = "markdown")]

use std::cell::{Cell, RefCell};
use std::path::{Path, PathBuf};

use gogo_ui::layout::{FixedAdvance, RectEpx, ShownRich, TextMeasure};
use gogo_ui::markdown::{MarkdownFormats, read_markdown};
use gogo_ui::rich::{FormatId, LinkId, RichStr, RichText, Tap, TextFormat};
use gogo_ui::runtime::Runtime;
use gogo_ui::{BlockKind, Blocks, BuildOptions, Color_Straight_Srgb_4xU8_RGBA, Draw, Epx, FoundPicture, ImageKey, Input, KeptFrame, Key, Mods, NodeId, Page, PictureBox, PointEpx, SizeEpx, TextAlign, Touch, WholeSizePx, build_pages, compile, has_errors};

const VIEW: RectEpx = RectEpx::new(0.0, 0.0, 400.0, 800.0);

/// The picture at `res://maps/north.png`: 300 by 200 pixels.
const MAP: ImageKey = ImageKey::new(2);

/// `FixedAdvance` that finds pictures from a table, and notes the folder
/// each find was asked with.
struct Pictures {
    answers: RefCell<Vec<(&'static str, FoundPicture)>>,
    serial: Cell<u64>,
    folders: RefCell<Vec<Option<PathBuf>>>,
}

impl Pictures {
    fn new() -> Pictures {
        Pictures { answers: RefCell::new(vec![("res://maps/north.png", FoundPicture::Ready { image: MAP, size: WholeSizePx::new(300, 200) })]), serial: Cell::new(0), folders: RefCell::new(Vec::new()) }
    }

    /// From now on `address` is `found`, and a text that waited for it
    /// asks again.
    fn land(&self, address: &'static str, found: FoundPicture) {
        self.answers.borrow_mut().retain(|(known, _)| *known != address);
        self.answers.borrow_mut().push((address, found));
        self.serial.set(self.serial.get() + 1);
    }
}

impl TextMeasure for Pictures {
    fn measure(&self, text: &str, font_size: Epx, max_width: Option<Epx>, font: Option<&str>) -> SizeEpx {
        FixedAdvance.measure(text, font_size, max_width, font)
    }
    fn measure_rich(&self, rich: RichStr<'_>, font_size: Epx, max_width: Option<Epx>, font: Option<&str>) -> SizeEpx {
        FixedAdvance.measure_rich(rich, font_size, max_width, font)
    }
    fn rich_places(&self, shown: ShownRich<'_>, places: &mut Vec<(FormatId, RectEpx)>) {
        FixedAdvance.rich_places(shown, places);
    }
    fn rich_index_at(&self, shown: ShownRich<'_>, at: PointEpx) -> usize {
        FixedAdvance.rich_index_at(shown, at)
    }
    fn rich_word_at(&self, shown: ShownRich<'_>, at: PointEpx) -> std::ops::Range<usize> {
        FixedAdvance.rich_word_at(shown, at)
    }
    fn rich_range_rects(&self, shown: ShownRich<'_>, ranges: &[std::ops::Range<usize>], rects: &mut Vec<RectEpx>) {
        FixedAdvance.rich_range_rects(shown, ranges, rects);
    }
    fn rich_boxes(&self, shown: ShownRich<'_>, boxes: &mut Vec<(NodeId, RectEpx)>) {
        FixedAdvance.rich_boxes(shown, boxes);
    }
    fn narrowest_wrap(&self, text: &str, font_size: Epx, font: Option<&str>) -> Epx {
        FixedAdvance.narrowest_wrap(text, font_size, font)
    }
    fn narrowest_wrap_rich(&self, rich: RichStr<'_>, font_size: Epx, font: Option<&str>) -> Epx {
        FixedAdvance.narrowest_wrap_rich(rich, font_size, font)
    }
    fn find_picture(&self, address: &str, folder: Option<&Path>) -> FoundPicture {
        self.folders.borrow_mut().push(folder.map(Path::to_path_buf));
        self.answers.borrow().iter().find(|(known, _)| *known == address).map_or(FoundPicture::Missing, |(_, found)| *found)
    }
    fn pictures_serial(&self) -> u64 {
        self.serial.get()
    }
}

/// A Label and a Document, each in 20 epx text, whose pictures are at
/// most 150 epx wide with corners of 6 epx; a Document's picture alone in
/// its paragraph sits in the middle.
const PAGE: &str = r#"
text_theme Pics {
    picture max_width=150, corner_radius=6, halign=center
}
View v {
    Column col valign=top {
        Label notes font_size=20, wrap=true, text_theme=Pics
        Document doc height=400, font_size=20
        Document framed height=300, font_size=20, text_theme=Pics
    }
}
"#;

struct Fx {
    page: Page,
    rt: Runtime,
    input: Input,
    kept: KeptFrame,
    draws: Vec<Draw>,
    text: Pictures,
    now: f64,
}

impl Fx {
    fn new() -> Fx {
        let c = compile(PAGE, &|_| None);
        assert!(!has_errors(&c.diags), "{:#?}", c.diags);
        let rt = Runtime::new(&c.page);
        let mut fx = Fx { page: c.page, rt, input: Input::new(), kept: KeptFrame::default(), draws: Vec::new(), text: Pictures::new(), now: 0.0 };
        fx.frame();
        fx
    }

    fn frame(&mut self) {
        self.input.tick(&self.page, &mut self.rt, self.kept.frame(), 0.0);
        self.rt.tick(&mut self.page, 0.0);
        self.kept.frame_retained(&mut self.rt, &mut self.page, VIEW, &self.text, &mut self.draws, None);
    }

    fn id(&self, name: &str) -> NodeId {
        self.page.find(name).unwrap_or_else(|| panic!("no node `{name}`"))
    }

    /// The Label's words, a picture as U+FFFC, and its pictures' boxes:
    /// key, size, corners.
    fn label(&self) -> (String, Vec<(ImageKey, SizeEpx, Epx)>) {
        let rich: RichStr<'_> = self.rt.rich_of(&self.page, self.id("notes")).expect("a rich text");
        (rich.text().to_string(), rich.boxes().iter().map(|line_box| (line_box.image, line_box.size, line_box.corner)).collect())
    }

    /// The selection's marks drawn: see-through quads.
    fn highlights(&self) -> Vec<RectEpx> {
        self.draws
            .iter()
            .filter_map(|draw| match draw {
                Draw::Quad { rect, color, .. } if color.0[3] > 0 && color.0[3] < 128 => Some(*rect),
                _ => None,
            })
            .collect()
    }

    /// Each rich text drawn: its words, its rectangle, its alignment.
    fn texts(&self) -> Vec<(String, RectEpx, TextAlign)> {
        self.draws
            .iter()
            .filter_map(|draw| match draw {
                Draw::RichText { rect, rich, halign, .. } => Some((self.page.rich(*rich).text().to_string(), *rect, *halign)),
                _ => None,
            })
            .collect()
    }

    /// A press of the mouse's left button at `at`, `after` seconds after
    /// the one before, and its release.
    fn click(&mut self, at: PointEpx, after: f64) {
        for (phase, wait) in [(gogo_ui::Phase::Down, after), (gogo_ui::Phase::Up, 0.01)] {
            self.now += wait;
            self.input.touch(&self.page, &mut self.rt, self.kept.frame(), &FixedAdvance, Touch::mouse(phase, at, self.now, gogo_ui::Buttons::PRIMARY));
            self.frame();
        }
    }
}

fn formats() -> MarkdownFormats {
    MarkdownFormats::new(Epx(15.0), Color_Straight_Srgb_4xU8_RGBA::opaque(0x202020))
}

/// A picture keeps its words in the blocks, its address beside them: one
/// alone in its paragraph is a block of its own, one with no words shows
/// its file's name. A writer that knows a picture shows it in its words'
/// place, as one letter with its key, size and corners; inside a link it
/// is pressed as the link.
///
/// Red when a picture's words are lost, its address is not kept, a
/// picture alone is not its own block, or a known picture still shows its
/// words.
#[test]
fn markdown_keeps_a_pictures_words_and_shows_it_once_known() {
    let mut blocks: Blocks = Blocks::new();
    read_markdown("Intro\n\n![A map](maps/north.png)\n\nSee ![](icons/star.png?size=2) and [![Logo](logo.png)](https://example.com).", &formats(), &mut blocks);
    assert_eq!(blocks.len(), 3);
    assert_eq!(blocks.block(1), (BlockKind::Picture, blocks.block(1).1));
    assert_eq!(blocks.block(1).1.text(), "A map");
    assert_eq!(blocks.block(2).0, BlockKind::Paragraph);
    assert_eq!(blocks.block(2).1.text(), "See star.png and Logo.");
    let mut out: RichText = RichText::new();
    blocks.write_block(1, &mut out);
    assert_eq!((out.as_rich_str().text(), out.as_rich_str().boxes().len()), ("A map", 0), "no picture known: its words");
    let logo: ImageKey = ImageKey::new(5);
    let known = |address: &str| match address {
        "maps/north.png" => Some(PictureBox { image: MAP, size: SizeEpx::new(300.0, 200.0), corner: Epx(4.0) }),
        "logo.png" => Some(PictureBox { image: logo, size: SizeEpx::new(40.0, 20.0), corner: Epx::ZERO }),
        _ => None,
    };
    blocks.write_block_with(1, &mut out, &known);
    let rich: RichStr<'_> = out.as_rich_str();
    assert_eq!(rich.text(), "\u{FFFC}");
    assert_eq!((rich.boxes()[0].image, rich.boxes()[0].size, rich.boxes()[0].corner), (MAP, SizeEpx::new(300.0, 200.0), Epx(4.0)));
    blocks.write_block_with(2, &mut out, &known);
    let rich: RichStr<'_> = out.as_rich_str();
    assert_eq!(rich.text(), "See star.png and \u{FFFC}.", "an unknown picture keeps its words");
    let at: usize = rich.boxes()[0].at as usize;
    let format: &TextFormat = rich.spans().find(|(bytes, _)| bytes.contains(&at)).map(|(_, format)| rich.format(format)).expect("the box's format");
    assert_eq!(format.tap, Some(Tap::Link(LinkId(0))), "a picture inside a link is pressed as the link");
    assert_eq!(rich.link_url(LinkId(0)), Some("https://example.com"));
    read_markdown("![A map](maps/north.png) here.\n\nOur ![A map](maps/north.png)", &formats(), &mut blocks);
    assert_eq!((blocks.block(0).0, blocks.block(1).0), (BlockKind::Paragraph, BlockKind::Paragraph), "a picture with words beside it is in its line");
}

/// A Label's Markdown shows the build's picture in its first frame, made
/// smaller to its text theme's `picture max_width=`, with its corners; an
/// unknown picture shows its words.
///
/// Red when a Label's picture shows its words though its size is known,
/// or the text theme's picture words are not taken.
#[test]
fn a_labels_markdown_shows_its_pictures() {
    let mut fx: Fx = Fx::new();
    let notes: NodeId = fx.id("notes");
    fx.rt.set_markdown(&mut fx.page, notes, "![A map](res://maps/north.png) and ![a lake](res://lake.png)");
    fx.frame();
    let (words, pictures) = fx.label();
    assert_eq!(words, "\u{FFFC} and a lake");
    assert_eq!(pictures, vec![(MAP, SizeEpx::new(150.0, 100.0), Epx(6.0))], "300 by 200 at most 150 wide");
}

/// A picture still loading shows its words; when it lands (the measure's
/// serial changes) the Label shows it in that frame. A relative path is
/// asked with the folder code gave (`set_markdown_in`).
///
/// Red when a picture that lands never shows, or a text is written again
/// at every frame while one loads.
#[test]
fn a_loading_picture_shows_its_words_then_itself() {
    let mut fx: Fx = Fx::new();
    let notes: NodeId = fx.id("notes");
    fx.text.land("lake.png", FoundPicture::Loading);
    fx.rt.set_markdown_in(&mut fx.page, notes, "Our ![lake](lake.png).", Path::new("trips"));
    fx.frame();
    assert_eq!(fx.label().0, "Our lake.");
    assert!(fx.text.folders.borrow().iter().all(|folder| folder.as_deref() == Some(Path::new("trips"))));
    fx.text.folders.borrow_mut().clear();
    fx.frame();
    assert!(fx.text.folders.borrow().is_empty(), "nothing landed: the text is not written again");
    fx.text.land("lake.png", FoundPicture::Ready { image: ImageKey::new(7), size: WholeSizePx::new(80, 60) });
    assert!(fx.rt.is_picture_loading(&fx.page), "the page waits for a picture: a host lays it out again when one lands");
    fx.frame();
    assert_eq!(fx.label(), ("Our \u{FFFC}.".to_string(), vec![(ImageKey::new(7), SizeEpx::new(80.0, 60.0), Epx(6.0))]));
    assert!(!fx.rt.is_picture_loading(&fx.page));
}

/// A picture alone in its paragraph on a Document is its own block, as
/// wide as the text at most with its shape kept; in a text theme with
/// `picture halign=center` a small one sits in the middle. A picture
/// whose size comes later shows its words, then lays its block out again.
/// Its pictures are asked with the folder code gave (`set_markdown_in`).
///
/// Red when a picture block is laid out a line high, a wide picture runs
/// past the text, `halign=` is not taken, or a Document's pictures are
/// asked with no folder.
#[test]
fn a_documents_picture_alone_is_a_block_as_wide_as_the_text_at_most() {
    let mut fx: Fx = Fx::new();
    let doc: NodeId = fx.id("doc");
    fx.text.land("wide.png", FoundPicture::Ready { image: ImageKey::new(8), size: WholeSizePx::new(1000, 500) });
    fx.text.land("late.png", FoundPicture::Loading);
    fx.rt.set_markdown_in(&mut fx.page, doc, "Intro\n\n![Wide](wide.png)\n\n![Late](late.png)\n\nEnd.", Path::new("notes"));
    fx.frame();
    let folders: Vec<Option<PathBuf>> = fx.text.folders.borrow().clone();
    assert!(!folders.is_empty() && folders.iter().all(|folder| folder.as_deref() == Some(Path::new("notes"))), "{folders:?}");
    let texts: Vec<(String, RectEpx, TextAlign)> = fx.texts();
    let (_, wide, _) = texts.iter().find(|(words, _, _)| words == "\u{FFFC}").expect("the wide picture shows").clone();
    assert!((wide.h - wide.w * 0.5).0.abs() < 0.01 && wide.w <= Epx(400.0), "as wide as the text, half as tall: {wide:?}");
    assert!(texts.iter().any(|(words, _, _)| words == "Late"), "a picture loading shows its words");
    let end: RectEpx = texts.iter().find(|(words, _, _)| words == "End.").expect("End shows").1;
    fx.text.land("late.png", FoundPicture::Ready { image: ImageKey::new(9), size: WholeSizePx::new(100, 120) });
    fx.frame();
    let texts: Vec<(String, RectEpx, TextAlign)> = fx.texts();
    assert_eq!(texts.iter().filter(|(words, _, _)| words == "\u{FFFC}").count(), 2, "{texts:?}");
    let moved: RectEpx = texts.iter().find(|(words, _, _)| words == "End.").expect("End shows").1;
    assert!(moved.y > end.y + Epx(90.0), "the late picture's block took its height: {end:?} then {moved:?}");

    let framed: NodeId = fx.id("framed");
    fx.rt.set_markdown(&mut fx.page, framed, "![A map](res://maps/north.png)");
    fx.frame();
    let map: (String, RectEpx, TextAlign) = fx.texts().into_iter().find(|(words, rect, _)| words == "\u{FFFC}" && rect.y > Epx(400.0)).expect("the framed map shows");
    assert_eq!(map.2, TextAlign::Center, "the text theme's `picture halign=center`");
    assert!((map.1.h - Epx(100.0)).0.abs() < 0.01, "150 by 100 at most 150 wide: {:?}", map.1);
}

/// A copy of a Document's text gives a picture's words, and a double
/// click on a shown picture selects it whole: its words, and its source
/// up to its `)`; its letter alone is marked.
///
/// Red when a picture copies as U+FFFC, a place in a block after a
/// picture is off by the letters its words took, or a picture alone in
/// its paragraph selects the blank lines after it.
#[test]
fn a_picture_copies_as_its_words() {
    let mut fx: Fx = Fx::new();
    let doc: NodeId = fx.id("doc");
    let source: &str = "Intro\n\nOur ![A big map](res://maps/north.png) here.\n\n![Map](res://maps/north.png)\n\nEnd.";
    fx.rt.set_markdown(&mut fx.page, doc, source);
    fx.frame();
    let line: RectEpx = fx.texts().into_iter().find(|(words, _, _)| words.starts_with("Our")).expect("the line shows").1;
    // `FixedAdvance` finds a letter 11 epx wide in 20 epx text, a
    // picture's one too: the picture is the letter after `Our `.
    let picture: PointEpx = PointEpx { x: line.x + Epx(4.0 * 11.0 + 2.0), y: line.y + Epx(5.0) };
    fx.click(picture, 1.0);
    fx.click(picture, 0.1);
    assert_eq!(fx.rt.selected_words(&fx.page, doc).as_deref(), Some("A big map"));
    assert_eq!(fx.rt.selected_source(doc), Some("![A big map](res://maps/north.png)"));
    let marks: Vec<RectEpx> = fx.highlights();
    assert!(marks.len() == 1 && (marks[0].x - line.x - Epx(4.0 * 11.0)).0.abs() < 0.01, "the picture's letter marked, not the words after it: {marks:?}");
    // `here` after the picture: its place counts the picture as one
    // letter, not as its words.
    let here: PointEpx = PointEpx { x: line.x + Epx(6.0 * 11.0 + 2.0), y: line.y + Epx(5.0) };
    fx.click(here, 1.0);
    fx.click(here, 0.1);
    assert_eq!(fx.rt.selected_words(&fx.page, doc).as_deref(), Some("here"));
    let marks: Vec<RectEpx> = fx.highlights();
    assert!(marks.len() == 1 && (marks[0].x - line.x - Epx(6.0 * 11.0)).0.abs() < 0.01, "under `here`: {marks:?}");
    let block: RectEpx = fx.texts().into_iter().find(|(words, rect, _)| words == "\u{FFFC}" && rect.y > line.y).expect("the picture block shows").1;
    let alone: PointEpx = PointEpx { x: block.x + Epx(5.0), y: block.y + Epx(5.0) };
    fx.click(alone, 1.0);
    fx.click(alone, 0.1);
    assert_eq!(fx.rt.selected_source(doc), Some("![Map](res://maps/north.png)"));
    fx.input.key(&mut fx.page, &mut fx.rt, fx.kept.frame(), &FixedAdvance, Key::Char('a'), Mods::CTRL);
    fx.frame();
    assert_eq!(fx.input.selected_text(&fx.page, &fx.rt).as_deref(), Some("Intro\n\nOur A big map here.\n\nMap\n\nEnd."));
}

/// A file's `rich"""…"""` text shows the build's picture when the
/// page runs, at its own size from frame to frame; a node's box in the
/// same text keeps its own place.
///
/// Red when a file's text shows its picture's words, or a frame sizes a
/// picture's box as a node's.
#[test]
fn a_files_text_shows_the_builds_picture() {
    let c = compile("View v {\n    Label trip font_size=20, wrap=true, text=rich\"\"\"# Trip\n\nThe ![map](res://maps/north.png) of it, {pin}.\"\"\" {\n        Rectangle pin 12x12, color=#FF0000\n    }\n}\n", &|_| None);
    assert!(!has_errors(&c.diags), "{:#?}", c.diags);
    let (mut page, text): (Page, Pictures) = (c.page, Pictures::new());
    let mut rt: Runtime = Runtime::new(&page);
    let (mut kept, mut draws): (KeptFrame, Vec<Draw>) = (KeptFrame::default(), Vec::new());
    let trip: NodeId = page.find("trip").expect("trip");
    let pin: NodeId = page.find("pin").expect("pin");
    for _ in 0..3 {
        rt.tick(&mut page, 0.0);
        kept.frame_retained(&mut rt, &mut page, VIEW, &text, &mut draws, None);
        let rich: RichStr<'_> = rt.rich_of(&page, trip).expect("a rich text");
        assert!(rich.text().ends_with("The \u{FFFC} of it, \u{FFFC}."), "{:?}", rich.text());
        assert_eq!(rich.boxes().iter().map(|line_box| (line_box.image, line_box.size)).collect::<Vec<_>>(), vec![(MAP, SizeEpx::new(300.0, 200.0)), (gogo_ui::NO_IMAGE, SizeEpx::new(12.0, 12.0))]);
        let (pin_at, trip_at): (RectEpx, RectEpx) = (kept.rects()[pin.index()], kept.rects()[trip.index()]);
        assert!(pin_at.w == Epx(12.0) && pin_at.h == Epx(12.0) && pin_at.y > trip_at.y + Epx(200.0), "the pin in its line, under the picture's: {pin_at:?} in {trip_at:?}");
    }
}

/// A picture of the same words at another address lays its block out
/// again; another picture look (a theme variant's text theme) lays every
/// picture out again, the smaller of `max_width=` and `max_height=` taken.
///
/// Red when a Document keeps the height a picture's block had for the
/// picture before.
#[test]
fn another_picture_or_another_look_lays_a_block_out_again() {
    let src: &str = "text_theme Small {\n    picture max_width=50\n}\ntext_theme Big {\n    picture max_width=200, max_height=100\n}\ntheme {\n    text_theme = Small\n}\ntheme dark {\n    text_theme = Big\n}\nView v {\n    Document doc height=600, font_size=20\n}\n";
    let c = compile(src, &|_| None);
    assert!(!has_errors(&c.diags), "{:#?}", c.diags);
    let (mut page, text): (Page, Pictures) = (c.page, Pictures::new());
    let mut rt: Runtime = Runtime::new(&page);
    let (mut kept, mut draws): (KeptFrame, Vec<Draw>) = (KeptFrame::default(), Vec::new());
    let doc: NodeId = page.find("doc").expect("doc");
    text.land("a.png", FoundPicture::Ready { image: ImageKey::new(3), size: WholeSizePx::new(400, 200) });
    text.land("b.png", FoundPicture::Ready { image: ImageKey::new(4), size: WholeSizePx::new(400, 400) });
    let mut picture_height = |rt: &mut Runtime, page: &mut Page| -> Epx {
        rt.tick(page, 0.0);
        kept.frame_retained(rt, page, VIEW, &text, &mut draws, None);
        draws.iter().find_map(|draw| match draw {
            Draw::RichText { rect, rich, .. } if page.rich(*rich).text() == "\u{FFFC}" => Some(rect.h),
            _ => None,
        }).expect("the picture shows")
    };
    rt.set_markdown(&mut page, doc, "Intro\n\n![A](a.png)");
    assert!((picture_height(&mut rt, &mut page) - Epx(25.0)).0.abs() < 0.01, "400 by 200 at most 50 wide");
    rt.set_markdown(&mut page, doc, "Intro\n\n![A](b.png)");
    assert!((picture_height(&mut rt, &mut page) - Epx(50.0)).0.abs() < 0.01, "the same words, another picture: 50 by 50");
    rt.set_theme_variant(&page, "dark");
    assert!((picture_height(&mut rt, &mut page) - Epx(100.0)).0.abs() < 0.01, "the dark theme's text theme: 100 by 100, at most 100 high");
}

/// A wrapping Label that fills a Row as wide as its children folds to
/// its longest word, as its words fold with no picture: a picture is made
/// smaller to any width, so it never holds the Label wider.
///
/// Red when a picture's whole width is the narrowest its text folds to:
/// the Label runs past the view.
#[test]
fn a_picture_never_holds_a_wrapping_label_wider_than_its_longest_word() {
    let c = compile("View v {\n    Row row halign=left, valign=top {\n        Label notes wrap=true, width=fill, font_size=20\n    }\n}\n", &|_| None);
    assert!(!has_errors(&c.diags), "{:#?}", c.diags);
    let (mut page, text): (Page, Pictures) = (c.page, Pictures::new());
    let mut rt: Runtime = Runtime::new(&page);
    let (mut kept, mut draws): (KeptFrame, Vec<Draw>) = (KeptFrame::default(), Vec::new());
    let notes: NodeId = page.find("notes").expect("notes");
    let mut rich: RichText = RichText::new();
    rich.push("Our ");
    rich.push_picture(MAP, SizeEpx::new(1000.0, 500.0), Epx::ZERO, &TextFormat::PLAIN);
    rich.push(" trip.");
    rt.set_rich(&mut page, notes, rich.as_rich_str());
    rt.tick(&mut page, 0.0);
    kept.frame_retained(&mut rt, &mut page, VIEW, &text, &mut draws, None);
    let at: RectEpx = kept.rects()[notes.index()];
    assert!((at.w - Epx(55.0)).0.abs() < 0.01, "`trip.` 55 epx: {at:?}");
}

/// A Row stands as tall as its Label's picture shows, made smaller to the
/// Label's width, not as tall as the whole picture.
///
/// Red when a Row is as tall as its Label measured with no width: empty
/// room under the picture.
#[test]
fn a_row_is_as_tall_as_its_labels_picture_shows() {
    let c = compile("View v {\n    Row row width=400, valign=top {\n        Rectangle dot 20x20, color=#FF0000\n        Label notes wrap=true, width=fill, font_size=20\n    }\n}\n", &|_| None);
    assert!(!has_errors(&c.diags), "{:#?}", c.diags);
    let (mut page, text): (Page, Pictures) = (c.page, Pictures::new());
    let mut rt: Runtime = Runtime::new(&page);
    let (mut kept, mut draws): (KeptFrame, Vec<Draw>) = (KeptFrame::default(), Vec::new());
    let notes: NodeId = page.find("notes").expect("notes");
    let mut rich: RichText = RichText::new();
    rich.push("Our ");
    rich.push_picture(MAP, SizeEpx::new(1000.0, 500.0), Epx::ZERO, &TextFormat::PLAIN);
    rich.push(" trip.");
    rt.set_rich(&mut page, notes, rich.as_rich_str());
    rt.tick(&mut page, 0.0);
    kept.frame_retained(&mut rt, &mut page, VIEW, &text, &mut draws, None);
    let (at, row): (RectEpx, RectEpx) = (kept.rects()[notes.index()], kept.rects()[page.find("row").expect("row").index()]);
    // 380 epx: `Our`, the picture 380 by 190, `trip.` a line each.
    assert!((at.w - Epx(380.0)).0.abs() < 0.01 && (row.h - Epx(25.0 + 190.0 + 25.0)).0.abs() < 0.01, "{at:?} in {row:?}");
}

/// The error codes of `src`'s diagnostics.
fn codes(src: &str) -> Vec<String> {
    compile(src, &|_| None).diags.iter().filter(|diag| diag.severity == gogo_ui::Severity::Error).map(|diag| diag.code.to_string()).collect()
}

/// A text theme's `picture` line takes its four words, a length where a
/// length goes; a file's `rich"…"` text shows the build's pictures and
/// refuses another address; the build holds each one it names.
///
/// Red when a word a picture does not read builds, or a file's text shows
/// a picture from the web.
#[test]
fn a_file_shows_the_builds_pictures_and_its_text_theme_sizes_them() {
    assert_eq!(codes("text_theme T {\n    picture font_size=10\n}\nView v {\n}\n"), vec!["G6009"]);
    assert_eq!(codes("text_theme T {\n    picture max_width=fill\n}\nView v {\n}\n"), vec!["G6009"]);
    let file: &str = "View v {\n    Label l text=rich\"\"\"# Trip\n\n![Map](res://maps/north.png)\"\"\"\n}\n";
    let c = compile(file, &|_| None);
    assert!(!has_errors(&c.diags), "{:#?}", c.diags);
    assert!(c.images.get("res://maps/north.png").is_some(), "the build holds the picture");
    let web = compile("View v {\n    Label l text=rich\"\"\"# Trip\n\n![Map](https://example.com/map.png)\"\"\"\n}\n", &|_| None);
    let message: String = web.diags.iter().map(|diag| format!("{} {}", diag.code, diag.message)).collect();
    assert!(message.contains("G2026") && message.contains("one the build holds"), "{message}");
}

/// A Markdown file under the resource root names a `res://` picture: the
/// build holds it; one it names that no file is stops the build, naming
/// the Markdown file. A file in a `target` folder, a folder whose name
/// starts with a dot, or a folder fenced by `.ignore` is not read.
///
/// Red when a Markdown file's picture is not in the build, or a missing
/// one builds.
#[test]
fn the_build_holds_the_pictures_its_markdown_files_name() {
    let dir: PathBuf = std::env::temp_dir().join(format!("gogo_markdown_pictures_{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    for folder in ["ui", "assets", "docs", "target", ".cache", "drafts"] {
        std::fs::create_dir_all(dir.join(folder)).unwrap();
    }
    std::fs::write(dir.join("assets").join("map.png"), b"png bytes stand-in").unwrap();
    std::fs::write(dir.join("ui").join("page.gogo"), "View v {\n    Label l text=\"Hi\"\n}\n").unwrap();
    std::fs::write(dir.join("docs").join("help.md"), "# Help\n\n![The map](res://assets/map.png)\n\n    ![code, not a picture](res://assets/none.png)\n").unwrap();
    std::fs::write(dir.join("target").join("old.md"), "![gone](res://assets/gone.png)\n").unwrap();
    std::fs::write(dir.join(".cache").join("old.md"), "![gone](res://assets/gone.png)\n").unwrap();
    std::fs::write(dir.join("drafts").join(".ignore"), "").unwrap();
    std::fs::write(dir.join("drafts").join("idea.md"), "![gone](res://assets/gone.png)\n").unwrap();
    let out: PathBuf = dir.join("pages.rs");
    build_pages(&dir.join("ui"), &out, BuildOptions::new(&dir)).unwrap();
    let built: String = std::fs::read_to_string(&out).unwrap();
    assert!(built.contains("(\"res://assets/map.png\", Some(include_bytes!"), "{built}");
    std::fs::write(dir.join("docs").join("trip.md"), "![Lake](res://assets/lake.png)\n").unwrap();
    let err: String = build_pages(&dir.join("ui"), &out, BuildOptions::new(&dir)).unwrap_err();
    assert!(err.contains("trip.md") && err.contains("res://assets/lake.png"), "{err}");
    let _ = std::fs::remove_dir_all(&dir);
}

/// A picture wider than the text is made smaller to it, its shape kept;
/// a node's box keeps its size.
///
/// Red when `FixedAdvance` lays a picture out past the text's width, a
/// box after it sits past the picture's shown width, or a node's box is
/// made smaller.
#[test]
fn a_wide_picture_is_made_smaller_to_the_line() {
    let mut rich: RichText = RichText::new();
    rich.push("A ");
    rich.push_picture(MAP, SizeEpx::new(1000.0, 500.0), Epx::ZERO, &TextFormat::PLAIN);
    rich.push_box(NodeId::new(1));
    let size: SizeEpx = FixedAdvance.measure_rich(rich.as_rich_str(), Epx(20.0), Some(Epx(400.0)), None);
    assert!((size.h - Epx(25.0 + 200.0)).0.abs() < 0.01 && size.w <= Epx(400.0), "`A` on a line, the picture 400 by 200 on the next: {size:?}");
    let mut boxes: Vec<(NodeId, RectEpx)> = Vec::new();
    FixedAdvance.rich_boxes(ShownRich { rich: rich.as_rich_str(), font_size: Epx(20.0), rect: RectEpx::new(0.0, 0.0, 400.0, 800.0), halign: TextAlign::Start, valign: TextAlign::Start, is_wrapped: true, font: None }, &mut boxes);
    assert_eq!(boxes, vec![(NodeId::new(1), RectEpx::new(400.0, 225.0, 0.0, 0.0))], "a picture holds no node; the box after it sits past its 400 epx");
    let line_box = rich.as_rich_str().boxes()[0];
    assert_eq!(gogo_ui::picture_box_size(&line_box, Some(Epx(400.0))), SizeEpx::new(400.0, 200.0));
    assert_eq!(gogo_ui::picture_box_size(&line_box, None), SizeEpx::new(1000.0, 500.0));
    let node_box: gogo_ui::LineBox = gogo_ui::LineBox { image: gogo_ui::NO_IMAGE, ..line_box };
    assert_eq!(gogo_ui::picture_box_size(&node_box, Some(Epx(400.0))), SizeEpx::new(1000.0, 500.0), "a node's box keeps its size");
}
