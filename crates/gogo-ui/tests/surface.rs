//! `Surface`: a box of a page that the program's code draws.
//!
//! The file says how code fills it (`draw=picture`, `draw=commands`,
//! `draw=gpu`) and there is no default. A Surface has no size of its own and holds no
//! child. Its name in a build has a type by its `draw=`. A picture from
//! code belongs in a Surface: an Image names a file.
use gogo_ui::prop;
use gogo_ui::draw::{Draw, Fit, Sampling};
use gogo_ui::input::{EventKind, EventList, Input, Phase, Touch};
use gogo_ui::layout::{FixedAdvance, RectEpx, TextMeasure};
use gogo_ui::page::{ImageKey, Kind, NO_KEY, NodeId, PropKey, StrId, Value};
use gogo_ui::runtime::Runtime;
use gogo_ui::{Color_Straight_Srgb_4xU8_RGBA, CommandSurface, GpuSurface, KeptFrame, Page, PictureSurface, SurfaceAsk, SurfaceDraw, TextAlign, compile};
use gogo_ui::{Epx, PointEpx, SizeEpx, SizePx};

/// Codes of every diagnostic `src` gets.
fn codes(src: &str) -> Vec<String> {
    compile(src, &|_| None).diags.iter().map(|d| d.code.clone()).collect()
}

/// The message of the first diagnostic of `src` with `code`.
fn message(src: &str, code: &str) -> String {
    let c = compile(src, &|_| None);
    c.diags.iter().find(|d| d.code == code).unwrap_or_else(|| panic!("no {code} in {:#?}", c.diags)).message.clone()
}

/// A page, its runtime, and the frame road a host runs.
struct Fx {
    page: Page,
    rt: Runtime,
    kept: KeptFrame,
    draws: Vec<Draw>,
}

impl Fx {
    fn new(src: &str) -> Fx {
        let c = compile(src, &|_| None);
        assert!(!gogo_ui::has_errors(&c.diags), "{:#?}", c.diags);
        let rt = Runtime::new(&c.page);
        Fx { page: c.page, rt, kept: KeptFrame::default(), draws: Vec::new() }
    }

    /// One frame of a window `width` x `height` epx.
    fn frame(&mut self, width: f32, height: f32) {
        self.rt.tick(&mut self.page, 0.0);
        self.kept.frame_retained(&mut self.rt, &mut self.page, RectEpx::new(0.0, 0.0, width, height), &FixedAdvance, &mut self.draws, None);
    }

    fn id(&self, name: &str) -> NodeId {
        self.page.find(name).unwrap()
    }

    fn rect(&self, name: &str) -> RectEpx {
        self.kept.rects()[self.id(name).index()]
    }

    /// Writes one red rectangle over the whole of each Surface asked
    /// for, as a host does after its frame. Returns the asks answered.
    fn answer_asks(&mut self) -> Vec<SurfaceAsk> {
        let mut asks: Vec<SurfaceAsk> = Vec::new();
        while let Some(ask) = self.rt.next_surface_to_draw() {
            let mut out = self.page.write_surface(ask);
            let rect: RectEpx = RectEpx { x: Epx(0.0), y: Epx(0.0), w: out.width(), h: out.height() };
            out.draw(Draw::Quad { rect, color: RED, corner: Epx(0.0), border: Epx(0.0), border_color: Color_Straight_Srgb_4xU8_RGBA::TRANSPARENT });
            asks.push(ask);
        }
        asks
    }
}

const RED: Color_Straight_Srgb_4xU8_RGBA = Color_Straight_Srgb_4xU8_RGBA([0xFF, 0, 0, 0xFF]);

// ---------------------------------------------------------------- the file

/// A Surface says how code fills it. Without `draw=` it does not compile:
/// nobody gets one kind of drawing by forgetting to ask for another.
#[test]
fn a_surface_without_draw_does_not_compile() {
    assert!(codes("View v { Surface s width=10, height=10 }").contains(&"G7015".to_string()));
    assert!(message("View v { Surface s width=10, height=10 }", "G7015").contains("there is no default"));
    assert!(codes("View v { Surface s draw=picture, width=10, height=10 }").is_empty());
    assert!(codes("View v { Surface s draw=commands, width=10, height=10 }").is_empty());
    assert!(codes("View v { Surface s draw=gpu, width=10, height=10 }").is_empty());
    // A word that is none of the set is one error, at the word.
    assert_eq!(codes("View v { Surface s draw=shader, width=10, height=10 }"), ["G0057"]);
}

/// How a Surface is filled is fixed when the page is built: its name in
/// the code has a type by it. A `when` cannot change it.
#[test]
fn draw_is_written_on_the_surface_s_own_line() {
    let src = "View v { Surface s draw=commands, width=10, height=10 {\n when screen.landscape draw=picture\n} }";
    assert!(codes(src).contains(&"G7015".to_string()), "{:?}", codes(src));
}

/// `fit=`, `window=` and `sampling=` place a picture: they belong to a
/// `draw=picture` Surface. `clip_contents=` cuts draw commands at the
/// Surface's edge: it belongs to a `draw=commands` one.
#[test]
fn a_surface_takes_the_words_of_its_own_draw() {
    assert!(codes("View v { Surface s draw=picture, fit=cover, sampling=pixel, window=[0, 0, 4, 4], width=10, height=10 }").is_empty());
    assert!(codes("View v { Surface s draw=commands, clip_contents=true, width=10, height=10 }").is_empty());
    for word in ["fit=cover", "sampling=pixel", "window=[0, 0, 4, 4]"] {
        let src = format!("View v {{ Surface s draw=commands, {word}, width=10, height=10 }}");
        assert_eq!(codes(&src), ["G7016"], "{src}");
    }
    let said: String = message("View v { Surface s draw=picture, clip_contents=true, width=10, height=10 }", "G7016");
    assert!(said.contains("`clip_contents=` belongs to a `draw=commands` Surface") && said.contains("`draw=picture`"), "{said}");
}

/// A Surface holds nothing: what goes over it is a node beside it in a
/// `Layers`.
#[test]
fn a_surface_holds_no_child() {
    let src = "View v { Surface s draw=commands, width=10, height=10 {\n Label l text=\"x\"\n} }";
    assert!(codes(src).contains(&"G7014".to_string()), "{:?}", codes(src));
}

/// An Image names a picture file. A name that is no file made an Image
/// show what code draws, with nothing on the line to say so: it is an
/// error that names the Surface to write.
#[test]
fn an_image_names_a_file_and_a_picture_from_code_goes_in_a_surface() {
    let said: String = message("View v { Image i source=\"preview://brush\", width=10, height=10 }", "G2023");
    assert!(said.contains("`source=\"preview://brush\"` names no picture file") && said.contains("Surface <name> draw=picture"), "{said}");
    // In a `when` too: every `source=` passes the same check.
    let in_when = "View v { Image i source=\"res://a.png\", width=10, height=10 {\n when screen.landscape source=\"live://b\"\n} }";
    assert!(codes(in_when).contains(&"G2023".to_string()), "{:?}", codes(in_when));
    // A file, and an Image with no picture yet, stay as they were.
    assert!(!codes("View v { Image i source=\"res://a.png\", width=10, height=10 }").contains(&"G2023".to_string()));
    assert!(codes("View v { Image i source=\"\", width=10, height=10 }").is_empty());
}

// ---------------------------------------------------------------- layout

/// A Surface has no size of its own: gogo does not know what code draws.
/// In a parent that asks its children for their size it answers 0, and
/// it takes the size its words give it.
#[test]
fn a_surface_has_no_size_of_its_own() {
    let mut fx = Fx::new("View v { Layers l width=fill, height=fill {\n Surface bare draw=picture, halign=left, valign=top\n Column c halign=left, valign=top {\n  Surface sized draw=picture, width=120, height=40\n  Surface wide draw=commands, width=fill, height=30\n }\n} }");
    fx.frame(400.0, 800.0);
    assert_eq!((fx.rect("bare").w, fx.rect("bare").h), (Epx(0.0), Epx(0.0)));
    assert_eq!((fx.rect("sized").w, fx.rect("sized").h), (Epx(120.0), Epx(40.0)));
    assert_eq!((fx.rect("wide").w, fx.rect("wide").h), (Epx(120.0), Epx(30.0)), "`fill` takes the column's width, which the sized Surface gives");
    assert_eq!((fx.rect("c").w, fx.rect("c").h), (Epx(120.0), Epx(70.0)), "the column is as large as its two sized Surfaces");
}

/// A measure that knows the size of one picture, key 7: 300 x 200.
struct KnowsOnePicture;

impl TextMeasure for KnowsOnePicture {
    fn measure(&self, text: &str, font_size: Epx, max_width: Option<Epx>, font: Option<&str>) -> SizeEpx {
        FixedAdvance.measure(text, font_size, max_width, font)
    }
    fn image_size(&self, key: ImageKey) -> Option<SizePx> {
        (key == ImageKey::new(7)).then_some(SizePx::new(300.0, 200.0))
    }
}

/// A Surface does not take the size of the picture code handed it, where
/// an Image with the same picture does: the Surface's file sizes it, and
/// `size=hug` on it is 0 by 0.
#[test]
fn a_surface_does_not_take_its_picture_s_size() {
    let mut fx = Fx::new("View v { Layers l width=fill, height=fill {\n Image file source=\"\", size=hug, halign=left, valign=top\n Surface made draw=picture, size=hug, halign=left, valign=top\n} }");
    let (file, made): (NodeId, PictureSurface) = (fx.id("file"), PictureSurface::find(&fx.page, "made").unwrap());
    fx.rt.set_prop(file, prop::SOURCE, ImageKey::new(7));
    fx.rt.set_picture(made, ImageKey::new(7));
    fx.rt.tick(&mut fx.page, 0.0);
    fx.kept.frame_retained(&mut fx.rt, &mut fx.page, RectEpx::new(0.0, 0.0, 400.0, 800.0), &KnowsOnePicture, &mut fx.draws, None);
    assert_eq!((fx.rect("file").w, fx.rect("file").h), (Epx(300.0), Epx(200.0)), "the Image hugs its picture");
    assert_eq!((fx.rect("made").w, fx.rect("made").h), (Epx(0.0), Epx(0.0)), "the Surface has no size of its own");
}

/// `aspect=natural` goes on a `draw=picture` Surface: a picture code
/// hands over has a shape. A Surface the code draws another way has
/// none, and an error says where the word goes.
#[test]
fn aspect_natural_goes_on_a_picture_surface() {
    assert!(codes("View v { Layers l width=fill, height=fill {\n Surface s draw=picture, width=40, aspect=natural\n} }").is_empty());
    for draw in ["commands", "gpu"] {
        let src: String = format!("View v {{ Layers l width=fill, height=fill {{\n Surface s draw={draw}, width=40, aspect=natural\n}} }}");
        assert_eq!(codes(&src), ["G1017"], "{src}");
        let said: String = message(&src, "G1017");
        assert!(said.contains("an Image or a `Surface draw=picture`"), "{said}");
    }
    let said: String = message("View v { Layers l width=fill, height=fill {\n Rectangle r width=40, aspect=natural\n} }", "G1017");
    assert!(said.contains("an Image or a `Surface draw=picture`"), "{said}");
}

/// A `draw=picture` Surface with `aspect=natural` takes the shape of the
/// picture code handed it, as an Image takes its file's: the side its
/// words give drives, the other side follows the picture. Before code
/// hands a picture over, the side that follows is 0.
#[test]
fn a_picture_surface_with_aspect_natural_takes_its_picture_s_shape() {
    // In a Row the height fills it and the width follows (the effect
    // page's mask tiles); in a Column the width it offers drives.
    let src = "View v { Column c width=300, height=fill {\n Row r width=fill, height=50 {\n  Surface tile draw=picture, height=fill, aspect=natural, halign=left\n  Image file source=\"\", height=fill, aspect=natural, halign=left\n }\n Surface wide draw=picture, aspect=natural\n} }";
    let mut fx = Fx::new(src);
    let (tile, wide): (PictureSurface, PictureSurface) = (PictureSurface::find(&fx.page, "tile").unwrap(), PictureSurface::find(&fx.page, "wide").unwrap());
    fx.rt.tick(&mut fx.page, 0.0);
    fx.kept.frame_retained(&mut fx.rt, &mut fx.page, RectEpx::new(0.0, 0.0, 400.0, 800.0), &KnowsOnePicture, &mut fx.draws, None);
    assert_eq!(fx.rect("tile").w, Epx(0.0), "no picture yet: no shape to follow");
    assert_eq!(fx.rect("wide").h, Epx(0.0), "no picture yet: no shape to follow");

    // The picture is 300 x 200.
    fx.rt.set_picture(tile, ImageKey::new(7));
    fx.rt.set_picture(wide, ImageKey::new(7));
    let file: NodeId = fx.id("file");
    fx.rt.set_prop(file, prop::SOURCE, ImageKey::new(7));
    fx.rt.tick(&mut fx.page, 0.0);
    fx.kept.frame_retained(&mut fx.rt, &mut fx.page, RectEpx::new(0.0, 0.0, 400.0, 800.0), &KnowsOnePicture, &mut fx.draws, None);
    assert_eq!((fx.rect("tile").w, fx.rect("tile").h), (Epx(75.0), Epx(50.0)));
    assert_eq!((fx.rect("file").w, fx.rect("file").h), (Epx(75.0), Epx(50.0)), "the same as an Image with that picture");
    assert_eq!((fx.rect("wide").w, fx.rect("wide").h), (Epx(300.0), Epx(200.0)));
}

/// `window=` shows one rectangle of the picture, and that rectangle is
/// what lays out: `aspect=natural` takes its shape and `size=hug` its
/// size, as an atlas slice does. A window code writes counts the same:
/// that is how a TurboDot page shows a slice of a texture.
#[test]
fn a_window_gives_its_shape_to_aspect_natural_and_hug() {
    let src = "View v { Column c width=300, height=fill {\n Row r width=fill, height=50 {\n  Surface tile draw=picture, height=fill, aspect=natural, halign=left, window=[0, 0, 50, 100]\n  Surface coded draw=picture, height=fill, aspect=natural, halign=left\n }\n Image file source=\"\", size=hug, halign=left, window=[10, 20, 50, 100]\n} }";
    let mut fx = Fx::new(src);
    let (tile, coded): (PictureSurface, PictureSurface) = (PictureSurface::find(&fx.page, "tile").unwrap(), PictureSurface::find(&fx.page, "coded").unwrap());
    // The picture is 300 x 200, so its own shape would make a 50-high
    // box 75 wide and a hugging one 300 x 200.
    fx.rt.set_picture(tile, ImageKey::new(7));
    fx.rt.set_picture(coded, ImageKey::new(7));
    let file: NodeId = fx.id("file");
    fx.rt.set_prop(file, prop::SOURCE, ImageKey::new(7));
    let first: u32 = fx.page.values.len() as u32;
    fx.page.values.extend([Value::VNum(0.0), Value::VNum(0.0), Value::VNum(150.0), Value::VNum(50.0)]);
    fx.rt.set_prop_raw(coded, PropKey::Window, Value::VList(first, 4));
    fx.rt.tick(&mut fx.page, 0.0);
    fx.kept.frame_retained(&mut fx.rt, &mut fx.page, RectEpx::new(0.0, 0.0, 400.0, 800.0), &KnowsOnePicture, &mut fx.draws, None);
    assert_eq!((fx.rect("tile").w, fx.rect("tile").h), (Epx(25.0), Epx(50.0)), "a 50 x 100 window, 50 high");
    assert_eq!((fx.rect("coded").w, fx.rect("coded").h), (Epx(150.0), Epx(50.0)), "a 150 x 50 window code wrote");
    assert_eq!((fx.rect("file").w, fx.rect("file").h), (Epx(50.0), Epx(100.0)), "an Image hugs its window");

    // Another window, written after the layout was kept: the next frame
    // lays the Surface out again.
    let second: u32 = fx.page.values.len() as u32;
    fx.page.values.extend([Value::VNum(0.0), Value::VNum(0.0), Value::VNum(100.0), Value::VNum(100.0)]);
    fx.rt.set_prop_raw(coded, PropKey::Window, Value::VList(second, 4));
    fx.rt.tick(&mut fx.page, 0.0);
    fx.kept.frame_retained(&mut fx.rt, &mut fx.page, RectEpx::new(0.0, 0.0, 400.0, 800.0), &KnowsOnePicture, &mut fx.draws, None);
    assert_eq!((fx.rect("coded").w, fx.rect("coded").h), (Epx(50.0), Epx(50.0)), "a 100 x 100 window, 50 high");
}

// ---------------------------------------------------------------- draw=picture

/// A `draw=picture` Surface shows the picture code handed it as an Image
/// shows a file: its own `fit=`, `window=` and `sampling=`. Before code
/// hands one over it draws nothing.
#[test]
fn a_picture_surface_shows_the_picture_code_set() {
    let mut fx = Fx::new("View v { Layers l width=fill, height=fill {\n Surface plain draw=picture, width=100, height=50, halign=left, valign=top\n Surface tile draw=picture, fit=distort, sampling=pixel, window=[2, 2, 8, 8], width=40, height=40, halign=right, valign=bottom\n} }");
    fx.frame(400.0, 800.0);
    assert!(!fx.draws.iter().any(|d| matches!(d, Draw::Image { .. })), "no picture yet: {:?}", fx.draws);

    let plain: PictureSurface = PictureSurface::find(&fx.page, "plain").unwrap();
    let tile: PictureSurface = PictureSurface::find(&fx.page, "tile").unwrap();
    fx.rt.set_picture(plain, ImageKey::new(7));
    fx.rt.set_picture(tile, ImageKey::new(9));
    fx.frame(400.0, 800.0);
    let images: Vec<&Draw> = fx.draws.iter().filter(|d| matches!(d, Draw::Image { .. })).collect();
    assert_eq!(images.len(), 2, "{:?}", fx.draws);
    let white = Color_Straight_Srgb_4xU8_RGBA::opaque(0xFFFFFF);
    assert_eq!(*images[0], Draw::Image { rect: RectEpx::new(0.0, 0.0, 100.0, 50.0), image: ImageKey::new(7), tint: white, fit: Fit::Contain, window: None, sampling: Sampling::Smooth });
    assert_eq!(*images[1], Draw::Image { rect: RectEpx::new(360.0, 760.0, 40.0, 40.0), image: ImageKey::new(9), tint: white, fit: Fit::Distort, window: Some([2.0, 2.0, 8.0, 8.0]), sampling: Sampling::Pixel });

    // Code takes the picture away again.
    fx.rt.set_picture(plain, gogo_ui::NO_IMAGE);
    fx.frame(400.0, 800.0);
    assert_eq!(fx.draws.iter().filter(|d| matches!(d, Draw::Image { .. })).count(), 1);
}

/// A name's type follows the file's `draw=`: a `draw=commands` Surface
/// is no `PictureSurface`, and a node that is no Surface is neither.
#[test]
fn a_surface_s_name_has_the_type_of_its_draw() {
    let fx = Fx::new("View v { Layers l {\n Surface photo draw=picture, width=10, height=10\n Surface board draw=commands, width=10, height=10\n Panel plate width=10, height=10\n} }");
    assert!(PictureSurface::find(&fx.page, "photo").is_some());
    assert!(PictureSurface::find(&fx.page, "board").is_none());
    assert!(CommandSurface::find(&fx.page, "board").is_some());
    assert!(CommandSurface::find(&fx.page, "photo").is_none());
    assert!(PictureSurface::find(&fx.page, "plate").is_none() && CommandSurface::find(&fx.page, "plate").is_none());
    assert_eq!(SurfaceDraw::of(&fx.page, fx.id("photo")), Some(SurfaceDraw::Picture));
    assert_eq!(SurfaceDraw::of(&fx.page, fx.id("plate")), None);
    assert_eq!(fx.page.nodes[fx.id("board").index()].kind, Kind::Surface);
}

/// A Surface's name goes where any node is asked for, as it is: code
/// that sizes, hides or asks about a Surface writes no `.node()`, and
/// the line reads like the one for a Panel beside it.
#[test]
fn a_surface_s_name_goes_where_any_node_is_asked_for() {
    let mut fx = Fx::new("View v { Layers l {\n Surface photo draw=picture, width=10, height=10\n Panel plate width=10, height=10\n} }");
    let photo: PictureSurface = PictureSurface::find(&fx.page, "photo").unwrap();
    let plate: NodeId = fx.id("plate");
    fx.rt.set_prop(photo, prop::WIDTH, Epx(40.0));
    fx.rt.set_prop(plate, prop::WIDTH, Epx(30.0));
    fx.frame(400.0, 800.0);
    assert_eq!((fx.kept.rects()[photo.index()].w, fx.rect("plate").w), (Epx(40.0), Epx(30.0)), "each got the width written by its name");
    assert_eq!(fx.kept.look().prop(&fx.page, photo, PropKey::Draw).and_then(|word| word.word(&fx.page, PropKey::Draw)), Some("picture"), "what a frame reads of it");
    assert!(matches!(fx.page.prop(photo, PropKey::Draw), Some(Value::VWord(_))), "the file's own word");
    assert!(fx.page.is_under(photo, fx.id("l")) && fx.page.is_under(plate, fx.id("l")));
    assert!(!fx.kept.look().gone(&fx.page, photo));
    fx.rt.set_visible(&mut fx.page, photo, false);
    fx.frame(400.0, 800.0);
    assert!(fx.kept.look().gone(&fx.page, photo), "hidden by its name");
    assert!(!fx.kept.look().gone(&fx.page, plate));

    // A name and a node compare, either way round.
    assert!(photo == fx.id("photo") && fx.id("photo") == photo);
    assert!(photo != plate && plate != photo);
    assert_eq!(photo.index(), fx.id("photo").index());
    assert_eq!(SurfaceDraw::of(&fx.page, photo), Some(SurfaceDraw::Picture));
}

/// The build writes each Surface's name with its type, in `NAMES`, in a
/// repeat's row (the row itself when it is a Surface) and in a widget's
/// names.
#[test]
fn the_build_writes_a_surface_s_name_with_its_type() {
    let src = "widget Card {\n Layers width=40, height=40 {\n  Surface face draw=picture, width=fill, height=fill\n }\n}\nView v { Column c {\n Surface board draw=commands, width=100, height=100\n Card first\n repeat tiles capacity=2 {\n  Surface tile draw=picture, width=10, height=10\n }\n repeat rows capacity=2 {\n  Layers row width=20, height=20 {\n   Surface thumb draw=picture, width=fill, height=fill\n  }\n }\n} }";
    let c = compile(src, &|_| None);
    assert!(!gogo_ui::has_errors(&c.diags), "{:#?}", c.diags);
    let code: String = gogo_ui::emit::emit_rust(&c.page, "m").unwrap();
    let board: NodeId = c.page.find("board").unwrap();
    assert!(code.contains("pub board: gogo_ui::CommandSurface,"), "{code}");
    assert!(code.contains(&format!("board: gogo_ui::CommandSurface::from_build(gogo_ui::{board:?}),")), "{code}");
    // A row that is a Surface: `root` has the type, and the repeat's
    // `at` reaches the row's node through it (`RowNames::row_root`).
    assert!(code.contains("pub struct TilesSlot {\n        pub root: gogo_ui::PictureSurface,\n    }"), "{code}");
    assert!(code.contains("impl gogo_ui::RowNames for TilesSlot {\n        fn row_root(&self) -> NodeId {\n            self.root.node()\n        }"), "{code}");
    // A Surface inside a row.
    assert!(code.contains("pub struct RowsSlot {\n        pub root: NodeId,\n        pub thumb: gogo_ui::PictureSurface,\n    }"), "{code}");
    // A Surface inside a widget: the widget's names, and its `bind`
    // finds it by name and by `draw=`.
    let names: String = gogo_ui::emit::emit_widget_names(&[("m", &c.page)], &[]).unwrap();
    assert!(names.contains("pub struct CardNames {\n    pub root: NodeId,\n    pub face: gogo_ui::PictureSurface,\n}"), "{names}");
    assert!(names.contains("face: gogo_ui::PictureSurface::find(page, &format!(\"{instance}/face\"))?,"), "{names}");
}

// ---------------------------------------------------------------- draw=commands

/// gogo asks for a Surface's commands when it shows for the first time,
/// when its size changed, and when code said its content changed. In
/// every other frame it asks for nothing and draws the commands it kept.
#[test]
fn gogo_asks_for_commands_in_three_cases_and_keeps_them() {
    let mut fx = Fx::new("View v { Layers l width=fill, height=fill {\n Surface board draw=commands, width=fill, height=100, valign=top\n} }");
    let board: CommandSurface = CommandSurface::find(&fx.page, "board").unwrap();
    fx.frame(400.0, 800.0);
    assert_eq!(fx.answer_asks(), [SurfaceAsk { surface: board, width: Epx(400.0), height: Epx(100.0), zoom: 1.0 }], "it shows for the first time");
    assert_eq!(fx.page.surface_commands(board), [Draw::Quad { rect: RectEpx::new(0.0, 0.0, 400.0, 100.0), color: RED, corner: Epx(0.0), border: Epx(0.0), border_color: Color_Straight_Srgb_4xU8_RGBA::TRANSPARENT }]);

    // An ask is taken once: a host that draws again with no layout in
    // between is not asked again.
    assert_eq!(fx.rt.next_surface_to_draw(), None);
    for _ in 0..3 {
        fx.frame(400.0, 800.0);
        assert_eq!(fx.rt.next_surface_to_draw(), None, "nothing changed");
    }

    fx.frame(300.0, 800.0);
    assert_eq!(fx.answer_asks(), [SurfaceAsk { surface: board, width: Epx(300.0), height: Epx(100.0), zoom: 1.0 }], "its size changed");
    fx.frame(300.0, 800.0);
    assert_eq!(fx.rt.next_surface_to_draw(), None);

    fx.rt.surface_changed(&mut fx.page, board);
    assert!(fx.rt.dirty, "a host that draws only when something changed draws the next frame");
    fx.frame(300.0, 800.0);
    assert_eq!(fx.answer_asks(), [SurfaceAsk { surface: board, width: Epx(300.0), height: Epx(100.0), zoom: 1.0 }], "code said its content changed");
    fx.frame(300.0, 800.0);
    assert_eq!(fx.rt.next_surface_to_draw(), None);
}

/// The page's own draw list holds a mark where the Surface is, and the
/// commands stay with the page. So code that writes its commands again
/// makes gogo build nothing of the page's list, and a page that changes
/// does not ask code for the commands again.
#[test]
fn new_commands_do_not_build_the_page_s_draw_list_again() {
    let mut fx = Fx::new("View v { Layers l width=fill, height=fill {\n Rectangle under width=fill, height=fill, color=#000000FF\n Surface board draw=commands, width=200, height=100, halign=left, valign=top, margin_left=20, margin_top=30, opacity=0.5\n Label over text=\"x\"/_, halign=right, valign=bottom\n} }");
    let board: CommandSurface = CommandSurface::find(&fx.page, "board").unwrap();
    fx.frame(400.0, 800.0);
    fx.answer_asks();
    // Paint order: the rectangle, the Surface's mark, the label.
    let mark_at: usize = fx.draws.iter().position(|d| matches!(d, Draw::Surface { .. })).expect("a mark");
    assert_eq!(fx.draws[mark_at], Draw::Surface { rect: RectEpx::new(20.0, 30.0, 200.0, 100.0), surface: board.node(), alpha: 0.5 });
    assert!(matches!(fx.draws[mark_at - 1], Draw::Quad { .. }) && matches!(fx.draws[mark_at + 1], Draw::Text { .. }), "{:?}", fx.draws);

    // Code writes the commands again: the page's list is not walked.
    fx.frame(400.0, 800.0);
    let list_before: Vec<Draw> = fx.draws.clone();
    fx.rt.surface_changed(&mut fx.page, board);
    fx.frame(400.0, 800.0);
    assert_eq!(fx.answer_asks().len(), 1);
    assert_eq!(fx.rt.debug_draw_stats().emitted, 0, "{:?}", fx.rt.debug_draw_stats());
    assert_eq!(fx.draws, list_before);

    // The page changes beside the Surface: no ask.
    let over: NodeId = fx.id("over");
    fx.rt.set_text(&mut fx.page, over, "y");
    fx.frame(400.0, 800.0);
    assert_eq!(fx.rt.next_surface_to_draw(), None);
}

/// A Surface that is not shown, or has no area, is not asked for: its
/// commands would be for a picture nobody sees. It is asked for when it
/// shows.
#[test]
fn a_surface_that_does_not_show_is_not_asked_for() {
    let mut fx = Fx::new("View v { Layers l width=fill, height=fill {\n Surface gone draw=commands, width=50, height=50, visibility=gone\n Surface kept draw=commands, width=50, height=50, visibility=space_only\n Surface flat draw=commands, width=50, height=0\n} }");
    fx.frame(400.0, 800.0);
    assert_eq!(fx.rt.next_surface_to_draw(), None);
    assert!(!fx.draws.iter().any(|d| matches!(d, Draw::Surface { .. })), "{:?}", fx.draws);
    let gone: NodeId = fx.id("gone");
    fx.rt.set_visible(&mut fx.page, gone, true);
    fx.frame(400.0, 800.0);
    let asked: Vec<NodeId> = fx.answer_asks().iter().map(|ask| ask.surface.node()).collect();
    assert_eq!(asked, [gone]);
}

/// A text of a Surface's commands that changes with every write goes
/// into the string the write before used: a score that counts up adds
/// no string to the page.
#[test]
fn a_text_written_again_uses_the_string_it_had() {
    let mut fx = Fx::new("View v { Surface board draw=commands, width=200, height=100 }");
    let board: CommandSurface = CommandSurface::find(&fx.page, "board").unwrap();
    fx.frame(400.0, 800.0);
    let mut strings_after_first: usize = 0;
    let mut id_of_first: Option<StrId> = None;
    for score in 0..50 {
        fx.rt.surface_changed(&mut fx.page, board);
        fx.frame(400.0, 800.0);
        let ask: SurfaceAsk = fx.rt.next_surface_to_draw().expect("an ask");
        let mut out = fx.page.write_surface(ask);
        let text: StrId = out.text(&format!("score {score}"));
        let label: StrId = out.text("points");
        out.draw(Draw::Text { rect: RectEpx::new(0.0, 0.0, 100.0, 20.0), text, key: NO_KEY, font_size: Epx(14.0), color: RED, halign: TextAlign::Start, valign: TextAlign::Start, wrap: false, font: gogo_ui::NO_STR, clip: gogo_ui::ClipText::NoClip });
        assert_ne!(text, label);
        if score == 0 {
            strings_after_first = fx.page.strings.len();
            id_of_first = Some(text);
        }
        assert_eq!(Some(text), id_of_first);
        assert_eq!(fx.page.str(text), format!("score {score}"));
        assert_eq!(fx.page.str(label), "points");
    }
    assert_eq!(fx.page.strings.len(), strings_after_first);
}

/// A row of a `repeat` that is a Surface is asked for like any other:
/// rows the list gains later are found.
#[test]
fn a_surface_in_a_row_added_later_is_asked_for() {
    let mut fx = Fx::new("View v { Column c halign=left, valign=top {\n repeat cells capacity=1 {\n  Surface cell draw=commands, width=30, height=30\n }\n} }");
    let cells: NodeId = fx.id("cells");
    fx.frame(400.0, 800.0);
    assert_eq!(fx.rt.next_surface_to_draw(), None, "the hidden row the others are made from is not asked for");
    fx.rt.set_count(&mut fx.page, cells, 3);
    fx.frame(400.0, 800.0);
    let rows: Vec<NodeId> = fx.rt.items(&fx.page, cells);
    let asked: Vec<NodeId> = fx.answer_asks().iter().map(|ask| ask.surface.node()).collect();
    assert_eq!(asked, rows);
    fx.frame(400.0, 800.0);
    assert_eq!(fx.rt.next_surface_to_draw(), None);
}

// ---------------------------------------------------------------- fingers

fn pointer_downs(events: &EventList) -> Vec<u64> {
    events
        .iter()
        .filter_map(|e| match e.kind {
            EventKind::Pointer(Phase::Down, sample) => Some(sample.finger),
            _ => None,
        })
        .collect()
}

/// A Surface with `on:pointer_multi=` takes every finger that lands on
/// it, each with a press of its own: the program's code tells one finger
/// (a stroke) from two (a zoom). With `on:pointer=` a Surface holds one
/// finger at a time, as any other box does.
#[test]
fn a_surface_with_pointer_multi_takes_every_finger_that_lands_on_it() {
    let src = "View v { Layers l width=fill, height=fill {\n Surface world draw=commands, width=fill, height=300, valign=top, interactive=true, on:pointer_multi=world_pointer\n Surface pad draw=commands, width=fill, height=300, valign=bottom, interactive=true, on:pointer=pad_pointer\n} }";
    let mut fx = Fx::new(src);
    fx.frame(400.0, 800.0);
    let mut input = Input::new();
    let mut touch = |fx: &mut Fx, phase: Phase, x: f32, y: f32, id: u64| -> EventList { input.touch(&fx.page, &mut fx.rt, fx.kept.frame(), &FixedAdvance, Touch { phase, at: PointEpx::new(x, y), t: 0.0, id, ..Touch::PLAIN }) };
    let world: NodeId = fx.id("world");

    assert_eq!(pointer_downs(&touch(&mut fx, Phase::Down, 100.0, 100.0, 1)), [1]);
    assert_eq!(pointer_downs(&touch(&mut fx, Phase::Down, 300.0, 200.0, 2)), [2], "the second finger on the Surface has a press of its own");
    // Each finger's moves and lift arrive under its own id, in the
    // Surface's own space.
    let moved: EventList = touch(&mut fx, Phase::Move, 310.0, 210.0, 2);
    let sample = moved.iter().find_map(|e| match e.kind {
        EventKind::Pointer(Phase::Move, sample) if e.node == world => Some(sample),
        _ => None,
    });
    assert_eq!(sample.map(|s| (s.finger, s.at.x, s.at.y)), Some((2, Epx(310.0), Epx(210.0))));
    let lifted: EventList = touch(&mut fx, Phase::Up, 100.0, 100.0, 1);
    assert!(lifted.iter().any(|e| matches!(e.kind, EventKind::Pointer(Phase::Up, sample) if sample.finger == 1)));
    let lifted: EventList = touch(&mut fx, Phase::Up, 310.0, 210.0, 2);
    assert!(lifted.iter().any(|e| matches!(e.kind, EventKind::Pointer(Phase::Up, sample) if sample.finger == 2)));

    // A Surface with `on:pointer=`: the second finger does nothing.
    assert_eq!(pointer_downs(&touch(&mut fx, Phase::Down, 100.0, 600.0, 3)), [3]);
    assert!(touch(&mut fx, Phase::Down, 300.0, 700.0, 4).is_empty());
}

// ---------------------------------------------------------------- hot reload

/// A saved file that changes a Surface's `draw=` is not shown: the
/// program's code names the Surface with a type by its `draw=`, fixed
/// when the program was built. Any other word of a Surface reloads.
#[test]
fn a_reload_refuses_a_surface_with_another_draw() {
    use gogo_ui::reload::{ShapeChange, same_shape};
    let page = |src: &str| -> Page {
        let c = compile(src, &|_| None);
        assert!(!gogo_ui::has_errors(&c.diags), "{:#?}", c.diags);
        c.page
    };
    let built: Page = page("View v { Surface board draw=commands, width=100, height=50 }");
    assert_eq!(same_shape(&built, &page("View v { Surface board draw=commands, width=200, height=80, opacity=0.5 }")), Ok(()));
    let changed: ShapeChange = same_shape(&built, &page("View v { Surface board draw=picture, width=100, height=50 }")).unwrap_err();
    assert_eq!(changed, ShapeChange::Draw { name: "board".to_string(), old: SurfaceDraw::Commands, new: SurfaceDraw::Picture });
    assert!(changed.to_string().contains("Surface `board` changed its `draw=` (commands -> picture)"), "{changed}");
}

// ---------------------------------------------------------------- draw=gpu

/// A `draw=gpu` Surface takes none of the words of the other two: gogo
/// places no picture in it and cuts no commands of it.
#[test]
fn a_gpu_surface_takes_no_word_of_another_draw() {
    for word in ["fit=cover", "sampling=pixel", "window=[0, 0, 4, 4]", "clip_contents=true"] {
        let src = format!("View v {{ Surface world draw=gpu, {word}, width=10, height=10 }}");
        assert_eq!(codes(&src), ["G7016"], "{src}");
    }
}

/// A `draw=gpu` Surface takes a turn as the other two kinds do, written
/// on it or on a node above it: the code draws into a texture, and gogo
/// turns that. The turn is in the draw list around the Surface's place.
///
/// Red when the build refuses the turn, as it did while the code's
/// drawing could only stand upright.
#[test]
fn a_turn_on_a_gpu_surface_or_above_it_compiles_and_is_drawn() {
    assert!(codes("View v { Surface world draw=gpu, rotate=10, width=10, height=10 }").is_empty());
    assert!(codes("View v { Layers box rotate=45, width=fill, height=fill {\n Panel inner width=fill, height=fill {\n  Surface world draw=gpu, width=fill, height=fill\n }\n} }").is_empty());
    assert!(codes("View v { Surface s draw=picture, rotate=10, width=10, height=10 }").is_empty());
    assert!(codes("View v { Surface s draw=commands, rotate=10, width=10, height=10 }").is_empty());
    let mut fx = Fx::new("View v { Layers box rotate=45, width=100, height=100 {\n Surface world draw=gpu, width=fill, height=fill\n} }");
    fx.frame(400.0, 800.0);
    let turn: usize = fx.draws.iter().position(|d| matches!(d, Draw::RotatePush { .. })).expect("the box's turn");
    let surface: usize = fx.draws.iter().position(|d| matches!(d, Draw::GpuSurface { .. })).expect("the Surface's place");
    let end: usize = fx.draws.iter().position(|d| matches!(d, Draw::RotatePop)).expect("the turn's end");
    assert!(turn < surface && surface < end, "the Surface's place is inside the turn: {:?}", fx.draws);
}

/// The page's draw list holds a `draw=gpu` Surface's place, in paint
/// order, with how see-through it is: the program's own draw calls run
/// there when the frame is drawn. Its name is a `GpuSurface`.
#[test]
fn a_gpu_surface_puts_its_place_in_the_draw_list() {
    let mut fx = Fx::new("View v { Layers l width=fill, height=fill {\n Rectangle under width=fill, height=fill, color=#000000FF\n Surface world draw=gpu, width=200, height=100, halign=left, valign=top, margin_left=20, margin_top=30, opacity=0.5\n Label over text=\"x\"/_, halign=right, valign=bottom\n Surface unseen draw=gpu, width=50, height=50, visibility=gone\n} }");
    let world: GpuSurface = GpuSurface::find(&fx.page, "world").unwrap();
    assert!(PictureSurface::find(&fx.page, "world").is_none() && CommandSurface::find(&fx.page, "world").is_none());
    assert_eq!(SurfaceDraw::of(&fx.page, world), Some(SurfaceDraw::Gpu));
    fx.frame(400.0, 800.0);
    let marks: Vec<&Draw> = fx.draws.iter().filter(|d| matches!(d, Draw::GpuSurface { .. })).collect();
    assert_eq!(marks, [&Draw::GpuSurface { rect: RectEpx::new(20.0, 30.0, 200.0, 100.0), surface: world.node(), alpha: 0.5, brightness: 1.0 }], "one place: a Surface that does not show has none");
    let at: usize = fx.draws.iter().position(|d| matches!(d, Draw::GpuSurface { .. })).unwrap();
    assert!(matches!(fx.draws[at - 1], Draw::Quad { .. }) && matches!(fx.draws[at + 1], Draw::Text { .. }), "over what comes before it, under what comes after: {:?}", fx.draws);
    // gogo asks for no commands of it: the code draws when the frame is drawn.
    assert_eq!(fx.rt.next_surface_to_draw(), None);
    // The place moves and fades with a page that slides.
    assert_eq!(fx.draws[at].posed(Epx(10.0), Epx(-5.0), 0.5), Draw::GpuSurface { rect: RectEpx::new(30.0, 25.0, 200.0, 100.0), surface: world.node(), alpha: 0.25, brightness: 1.0 });
}

/// The build writes a `draw=gpu` Surface's name as a `GpuSurface`.
#[test]
fn the_build_writes_a_gpu_surface_s_name_with_its_type() {
    let c = compile("View v { Surface world draw=gpu, width=100, height=100 }", &|_| None);
    assert!(!gogo_ui::has_errors(&c.diags), "{:#?}", c.diags);
    let code: String = gogo_ui::emit::emit_rust(&c.page, "m").unwrap();
    assert!(code.contains("pub world: gogo_ui::GpuSurface,"), "{code}");
}

/// The Rust code the build writes for the page `src`, and its mistakes.
fn built(src: &str) -> Result<String, String> {
    let c = compile(src, &|_| None);
    assert!(!gogo_ui::has_errors(&c.diags), "{:#?}", c.diags);
    gogo_ui::emit::emit_rust(&c.page, "m")
}

/// The build asks a page's code of each `draw=gpu` Surface whether it changed,
/// by the Surface's own function (`SurfaceChanges`), and the compiler's error
/// names them all as the file writes them, line after line. A Surface in a row, or
/// with no name, shares one function. A page with none asks nothing.
///
/// Needed because a page that forgets to say so would repaint each of them in
/// every frame.
#[test]
fn the_build_asks_the_code_of_each_gpu_surface_whether_it_changed() {
    let code: String = built("widget Card { Column { Surface preview draw=gpu, width=10, height=10 } }\nView v { Column c {\n Surface miniMap draw=gpu, width=10, height=10\n Card hero\n Surface photo draw=picture, width=10, height=10\n Surface world draw=gpu, width=10, height=10\n} }").unwrap();
    assert!(code.contains("message = \"`{Self}` does not say when its Surfaces change: `hero.preview`, `miniMap` and `world` of `m.gogo`\""), "{code}");
    assert!(code.contains("label = \"needs `impl ui::m::SurfaceChanges<{A}> for {Self}`\""), "{code}");
    for function in ["has_mini_map_changed", "has_hero_preview_changed", "has_world_changed"] {
        assert!(code.contains(&format!("fn {function}(&mut self, app: &A) -> bool;")), "{function}: {code}");
        assert!(code.contains(&format!("return page.{function}(app);")), "{function}: {code}");
    }
    assert!(!code.contains("photo_changed") && !code.contains("has_other_surface_changed"), "{code}");

    let in_rows: String = built("View v { Column c {\n Surface world draw=gpu, width=10, height=10\n Surface draw=gpu, width=10, height=10\n repeat cells { Surface cell draw=gpu, width=10, height=10 }\n} }").unwrap();
    assert!(in_rows.contains("fn has_other_surface_changed(&mut self, app: &A, surface: gogo_ui::GpuSurface) -> bool;"), "{in_rows}");
    assert!(in_rows.contains("`world` and one in a row or with no name of `m.gogo`"), "{in_rows}");
    assert!(!in_rows.contains("has_cell_changed"), "{in_rows}");

    let none: String = built("View v { Surface photo draw=picture, width=10, height=10 }").unwrap();
    assert!(none.contains("impl<P, A> gogo_ui::SurfacesOf<P, A> for Handler {") && !none.contains("SurfaceChanges"), "{none}");

    let clash: String = built("widget Card { Column { Surface map draw=gpu, width=10, height=10 } }\nView v { Column c {\n Card mini\n Surface miniMap draw=gpu, width=10, height=10\n} }").unwrap_err();
    assert!(clash.contains("`Surface miniMap`") && clash.contains("`Surface mini/map`") && clash.contains("has_mini_map_changed"), "{clash}");
}

// ---------------------------------------------------------------- depth=true

/// `depth=true` goes with `draw=gpu` alone: the program's own draw calls
/// test and write depth, and gogo's drawing never does. On a Surface of
/// another `draw=` it is G7016, on any other node G2002, with a message
/// that says whose word it is.
#[test]
fn depth_belongs_to_a_gpu_surface() {
    assert!(codes("View v { Surface world draw=gpu, depth=true, width=10, height=10 }").is_empty());
    assert!(codes("View v { Surface world draw=gpu, depth=false, width=10, height=10 }").is_empty());
    for draw in ["picture", "commands"] {
        let src = format!("View v {{ Surface s draw={draw}, depth=true, width=10, height=10 }}");
        assert_eq!(codes(&src), ["G7016"], "{src}");
        let said: String = message(&src, "G7016");
        assert!(said.contains("`depth=` belongs to a `draw=gpu` Surface") && said.contains(&format!("`draw={draw}`")), "{said}");
    }
    let on_a_shape: String = message("View v { Rectangle r 10x10, depth=true, color=#FF0000FF }", "G2002");
    assert!(on_a_shape.contains("`depth=` gives the program's own draw calls a depth buffer") && on_a_shape.contains("`Surface draw=gpu`"), "{on_a_shape}");
}

/// `depth=` is written out, `true` or `false`: the build reads it off the
/// Surface's line. Another word, a name or a row's field is an error.
#[test]
fn depth_is_written_out() {
    for value in ["maybe", "$deep", "1"] {
        let src = format!("$deep = true\nView v {{ Surface world draw=gpu, depth={value}, width=10, height=10 }}");
        assert_eq!(codes(&src), ["G7018"], "{src}");
        assert!(message(&src, "G7018").contains("written out as `true` or `false`"), "{src}");
    }
}

/// Whether the program has a depth buffer is fixed when the program is
/// built: one Surface that says `depth=true` gives every frame one. A
/// `when` cannot change it.
#[test]
fn depth_is_written_on_the_surface_s_own_line() {
    let src = "View v { Surface world draw=gpu, width=10, height=10 {\n when screen.landscape depth=true\n} }";
    assert_eq!(codes(src), ["G7018"], "{:?}", codes(src));
    assert!(message(src, "G7018").contains("fixed when the program is built"));
}

/// A page says of each node whether it is a Surface with `depth=true`:
/// what a renderer asks where it meets the Surface's place in a draw
/// list. The draw list itself carries no word of it.
#[test]
fn a_page_says_which_surface_has_depth() {
    let fx = Fx::new("View v { Layers l width=fill, height=fill {\n Surface world draw=gpu, depth=true, width=fill, height=fill\n Surface flat draw=gpu, width=50, height=50, halign=left, valign=top\n Surface off draw=gpu, depth=false, width=50, height=50, halign=right, valign=top\n} }");
    assert!(fx.page.is_depth_surface(fx.id("world")));
    assert!(!fx.page.is_depth_surface(fx.id("flat")));
    assert!(!fx.page.is_depth_surface(fx.id("off")));
    assert!(!fx.page.is_depth_surface(fx.id("l")), "a node that is no Surface");
}

/// A page says whether any of its Surfaces has depth: what a build asks
/// each page to know if the program needs a depth buffer.
#[test]
fn a_page_says_whether_a_surface_of_it_has_depth() {
    let page = |src: &str| -> Page {
        let c = compile(src, &|_| None);
        assert!(!gogo_ui::has_errors(&c.diags), "{:#?}", c.diags);
        c.page
    };
    assert!(page("View v { Panel p width=fill, height=fill {\n Surface world draw=gpu, depth=true, width=fill, height=fill\n} }").has_depth_surface());
    assert!(!page("View v { Surface world draw=gpu, width=fill, height=fill }").has_depth_surface());
    assert!(!page("View v { Surface world draw=gpu, depth=false, width=fill, height=fill }").has_depth_surface());
    assert!(!page("View v { Surface s draw=picture, width=10, height=10 }").has_depth_surface());
}

/// The build writes `HAS_DEPTH_SURFACE`: true when a Surface of any page
/// says `depth=true`, false for a build with none. A host makes a depth
/// buffer by it, so a program with no such Surface never makes one.
#[test]
fn a_build_says_whether_a_surface_of_any_page_has_depth() {
    let build = |tag: &str, pages: &[(&str, &str)]| -> String {
        let dir = std::env::temp_dir().join(format!("gogo_depth_{tag}_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let ui = dir.join("ui");
        std::fs::create_dir_all(&ui).unwrap();
        for (file, text) in pages {
            std::fs::write(ui.join(file), text).unwrap();
        }
        let out = dir.join("pages.rs");
        gogo_ui::build_pages(&ui, &out, gogo_ui::BuildOptions::new(&dir)).unwrap();
        let source: String = std::fs::read_to_string(&out).unwrap();
        let _ = std::fs::remove_dir_all(&dir);
        source
    };
    let flat: &str = "View root { Surface stamp draw=gpu, width=48, height=48 }\n";
    let deep: &str = "View root { Surface world draw=gpu, depth=true, width=fill, height=fill }\n";
    assert!(build("none", &[("a.gogo", flat)]).contains("pub const HAS_DEPTH_SURFACE: bool = false;"));
    // One page of two is enough.
    assert!(build("one", &[("a.gogo", flat), ("b.gogo", deep)]).contains("pub const HAS_DEPTH_SURFACE: bool = true;"));
}

/// A saved file that changes a Surface's `depth=` is not shown: whether
/// the program has a depth buffer was fixed when it was built.
#[test]
fn a_reload_refuses_a_surface_with_another_depth() {
    use gogo_ui::reload::{ShapeChange, same_shape};
    let page = |src: &str| -> Page {
        let c = compile(src, &|_| None);
        assert!(!gogo_ui::has_errors(&c.diags), "{:#?}", c.diags);
        c.page
    };
    let built: Page = page("View v { Surface world draw=gpu, width=100, height=50 }");
    assert_eq!(same_shape(&built, &page("View v { Surface world draw=gpu, depth=false, width=200, height=80 }")), Ok(()), "`depth=false` is what no word says");
    let changed: ShapeChange = same_shape(&built, &page("View v { Surface world draw=gpu, depth=true, width=100, height=50 }")).unwrap_err();
    assert_eq!(changed, ShapeChange::Depth { name: "world".to_string() });
    assert!(changed.to_string().contains("Surface `world` changed its `depth=`") && changed.to_string().contains("needs a rebuild"), "{changed}");
    let deep: Page = page("View v { Surface world draw=gpu, depth=true, width=100, height=50 }");
    assert_eq!(same_shape(&deep, &built), Err(ShapeChange::Depth { name: "world".to_string() }), "and the other way");
}

// ---------------------------------------------------------------- capture_mouse=

/// `capture_mouse=` goes on a Surface, of any `draw=`, and is true or
/// false like any other such word: a `when` may write it. On another
/// node it is an error that says whose word it is.
#[test]
fn capture_mouse_belongs_to_a_surface() {
    for draw in ["picture", "commands", "gpu"] {
        let src = format!("View v {{ Surface world draw={draw}, capture_mouse=true, width=10, height=10 }}");
        assert!(codes(&src).is_empty(), "{src}: {:?}", codes(&src));
    }
    assert!(codes("View v { Surface world draw=gpu, width=10, height=10 {\n when screen.landscape capture_mouse=true\n} }").is_empty());
    let on_a_box: String = message("View v { Panel p capture_mouse=true, width=10, height=10 }", "G2002");
    assert!(on_a_box.contains("`capture_mouse=` hides the cursor") && on_a_box.contains("`Surface`"), "{on_a_box}");
    assert_eq!(codes("View v { Surface world draw=gpu, capture_mouse=maybe, width=10, height=10 }"), ["G0078"]);
}

/// A frame finds the Surface that asks for the mouse: one that shows and
/// whose `capture_mouse=` is true. A host reads it each frame.
#[test]
fn a_surface_whose_capture_mouse_is_true_asks_for_the_mouse() {
    let mut fx = Fx::new("View v { Layers l width=fill, height=fill {\n Surface world draw=gpu, capture_mouse=true, width=fill, height=fill\n} }");
    assert_eq!(fx.rt.mouse_capture(), None, "before the first frame nothing is known");
    fx.frame(400.0, 800.0);
    assert_eq!(fx.rt.mouse_capture(), Some(fx.id("world")));
    assert!(!fx.rt.has_two_mouse_captures());

    for src in [
        "View v { Surface world draw=gpu, capture_mouse=false, width=fill, height=fill }",
        "View v { Surface world draw=gpu, width=fill, height=fill }",
        "View v { Surface world draw=gpu, capture_mouse=true, visibility=gone, width=fill, height=fill }",
        "View v { Surface world draw=gpu, capture_mouse=true, visibility=space_only, width=fill, height=fill }",
    ] {
        let mut fx = Fx::new(src);
        fx.frame(400.0, 800.0);
        assert_eq!(fx.rt.mouse_capture(), None, "{src}");
    }
}

/// Code writes the word while the program runs (true when play starts,
/// false at a pause), also on a Surface whose file never wrote it; and a
/// `when` writes it. The next frame finds the change.
#[test]
fn code_and_a_when_write_capture_mouse() {
    let mut fx = Fx::new("View v { Surface world draw=gpu, width=fill, height=fill }");
    let world: NodeId = fx.id("world");
    fx.frame(400.0, 800.0);
    assert_eq!(fx.rt.mouse_capture(), None);
    fx.rt.set_capture_mouse(world, true);
    fx.frame(400.0, 800.0);
    assert_eq!(fx.rt.mouse_capture(), Some(world), "play starts");
    fx.rt.set_capture_mouse(world, false);
    fx.frame(400.0, 800.0);
    assert_eq!(fx.rt.mouse_capture(), None, "a pause");

    // A `when` of the Surface: the mouse is captured on a wide screen only.
    let mut fx = Fx::new("View v { Surface world draw=gpu, width=fill, height=fill {\n when screen.landscape capture_mouse=true\n} }");
    let world: NodeId = fx.id("world");
    fx.frame(400.0, 800.0);
    assert_eq!(fx.rt.mouse_capture(), None, "an upright screen");
    fx.rt.set_screen(&fx.page, gogo_ui::Orientation::from_view(SizeEpx::new(800.0, 400.0)), gogo_ui::ScreenClass::from_view(SizeEpx::new(800.0, 400.0)));
    fx.frame(800.0, 400.0);
    assert_eq!(fx.rt.mouse_capture(), Some(world), "a wide screen");
}

/// One Surface at a time has the mouse. When two of a page ask, the first
/// in the file has it, and the page says that two asked.
#[test]
fn the_first_surface_in_the_file_has_the_mouse_when_two_ask() {
    // `late` stands before `first` in the node table (a box's children
    // come before their own children there), and after it in the file.
    let mut fx = Fx::new("View v { Layers l width=fill, height=fill {\n Panel box width=fill, height=fill {\n  Surface first draw=gpu, capture_mouse=true, width=fill, height=fill\n }\n Surface late draw=gpu, capture_mouse=true, width=fill, height=fill\n} }");
    assert!(fx.id("late").index() < fx.id("first").index(), "the table's order is not the file's");
    fx.frame(400.0, 800.0);
    assert_eq!(fx.rt.mouse_capture(), Some(fx.id("first")));
    assert!(fx.rt.has_two_mouse_captures());
}

/// What a captured mouse does goes to its Surface with no search for the
/// node under it: a move with no button down to `on:hover=`, a move with
/// one down and a button's change to `on:pointer=`, the wheel to
/// `on:wheel=`. The place stays where the mouse was captured; the move is
/// in the mouse's own counts, and every move is one event.
#[test]
fn a_captured_mouse_s_events_go_to_its_surface() {
    use gogo_ui::input::{Buttons, HoverPhase, MOUSE_ID, Mods, Tool};
    use gogo_ui::{CapturedMouse, Event};
    // The Surface is the right half; a button covers the left half, where
    // the mouse was when it was captured.
    let mut fx = Fx::new("View v { Row r width=fill, height=fill {\n Button other text=\"x\"/_, width=200, height=fill\n Surface world draw=gpu, capture_mouse=true, interactive=true, on:pointer=look, on:hover=look, on:wheel=zoom, width=200, height=fill\n} }");
    fx.frame(400.0, 800.0);
    let world: NodeId = fx.rt.mouse_capture().expect("the Surface asks for the mouse");
    assert_eq!(fx.rect("world"), RectEpx::new(200.0, 0.0, 200.0, 800.0));
    let input: Input = Input::new();
    let at: PointEpx = PointEpx::new(50.0, 300.0);
    let hand = |fx: &mut Fx, what: CapturedMouse, buttons: Buttons| -> Vec<Event> { input.captured_mouse(&fx.page, &mut fx.rt, fx.kept.frame(), world, at, what, buttons, 7.5, Mods::SHIFT).into_iter().collect() };
    let handler = |fx: &Fx, event: &Event| -> String {
        match event.action {
            Some(gogo_ui::page::Action::Named(name)) => fx.page.str(name).to_string(),
            other => panic!("{other:?}"),
        }
    };

    // No button down: `on:hover=` hears each move, with its counts.
    let moved: Vec<Event> = hand(&mut fx, CapturedMouse::Move { dx: 12.0, dy: -3.0 }, Buttons::NONE);
    assert_eq!(moved.len(), 1);
    assert_eq!((moved[0].node, handler(&fx, &moved[0]).as_str()), (world, "look"));
    let EventKind::Hover(HoverPhase::Over, sample) = moved[0].kind else { panic!("{:?}", moved[0].kind) };
    assert_eq!(sample.mouse_counts, (12.0, -3.0));
    assert_eq!((sample.at.x, sample.at.y), (Epx(-150.0), Epx(300.0)), "where the mouse was captured, in the Surface's own space");
    assert_eq!((sample.finger, sample.tool, sample.buttons, sample.time, sample.mods), (MOUSE_ID, Tool::Mouse, Buttons::NONE, 7.5, Mods::SHIFT));

    // A button goes down, the mouse moves, the button lifts: `on:pointer=`.
    let down: Vec<Event> = hand(&mut fx, CapturedMouse::Press(Phase::Down), Buttons::PRIMARY);
    assert!(matches!(down[..], [Event { kind: EventKind::Pointer(Phase::Down, sample), .. }] if sample.buttons == Buttons::PRIMARY && sample.mouse_counts == (0.0, 0.0)), "{down:?}");
    let dragged: Vec<Event> = hand(&mut fx, CapturedMouse::Move { dx: 1.0, dy: 2.0 }, Buttons::PRIMARY);
    assert!(matches!(dragged[..], [Event { kind: EventKind::Pointer(Phase::Move, sample), .. }] if sample.mouse_counts == (1.0, 2.0)), "{dragged:?}");
    let up: Vec<Event> = hand(&mut fx, CapturedMouse::Press(Phase::Up), Buttons::NONE);
    assert!(matches!(up[..], [Event { kind: EventKind::Pointer(Phase::Up, _), .. }]), "{up:?}");

    // The wheel.
    let turned: Vec<Event> = hand(&mut fx, CapturedMouse::Wheel { notches: -2.0 }, Buttons::NONE);
    assert_eq!(handler(&fx, &turned[0]), "zoom");
    assert_eq!(turned[0].kind, EventKind::Wheel { at: PointEpx::new(-150.0, 300.0), notches: -2.0, mods: Mods::SHIFT });

    // The button under the place heard nothing and shows nothing.
    assert!(!fx.rt.has(fx.id("other"), gogo_ui::runtime::HOVERED));

    // A Surface that writes no `on:hover=` hears no move with no button
    // down; one that is disabled hears nothing.
    let mut quiet = Fx::new("View v { Surface world draw=gpu, capture_mouse=true, interactive=true, on:pointer=look, width=fill, height=fill }");
    quiet.frame(400.0, 800.0);
    let world: NodeId = quiet.id("world");
    assert!(input.captured_mouse(&quiet.page, &mut quiet.rt, quiet.kept.frame(), world, at, CapturedMouse::Move { dx: 1.0, dy: 1.0 }, Buttons::NONE, 0.0, Mods::NONE).is_empty());
    assert_eq!(input.captured_mouse(&quiet.page, &mut quiet.rt, quiet.kept.frame(), world, at, CapturedMouse::Press(Phase::Down), Buttons::PRIMARY, 0.0, Mods::NONE).len(), 1);
    quiet.rt.set_prop(world, prop::DISABLED, true);
    quiet.frame(400.0, 800.0);
    assert!(input.captured_mouse(&quiet.page, &mut quiet.rt, quiet.kept.frame(), world, at, CapturedMouse::Press(Phase::Down), Buttons::PRIMARY, 0.0, Mods::NONE).is_empty());

    // A Surface that takes every finger (`on:pointer_multi=`) hears the
    // captured mouse's buttons the same way.
    let mut many = Fx::new("View v { Surface world draw=gpu, capture_mouse=true, interactive=true, on:pointer_multi=look, width=fill, height=fill }");
    many.frame(400.0, 800.0);
    let world: NodeId = many.id("world");
    assert_eq!(input.captured_mouse(&many.page, &mut many.rt, many.kept.frame(), world, at, CapturedMouse::Press(Phase::Down), Buttons::PRIMARY, 0.0, Mods::NONE).len(), 1);
    assert_eq!(input.captured_mouse(&many.page, &mut many.rt, many.kept.frame(), world, at, CapturedMouse::Move { dx: 1.0, dy: 1.0 }, Buttons::PRIMARY, 0.0, Mods::NONE).len(), 1);
}
