//! A shared item: a box of one page that flies to the box of the next
//! page that carries the same `page_shared_as=` label. What a host that
//! opens and closes pages hands a runtime, and what the runtime shows.

use gogo_ui::anim::Easing;
use gogo_ui::compile;
use gogo_ui::layout::{FixedAdvance, RectEpx, TextMeasure};
use gogo_ui::page::{NodeId, Page, PageSlot, StrId};
use gogo_ui::runtime::Runtime;
use gogo_ui::{Draw, Epx, ImageKey, MotionSetting, MotionSettings, OsMotion, PointEpx, SizeEpx, SizePx};

const VIEW: RectEpx = RectEpx::new(0.0, 0.0, 400.0, 800.0);

/// What the pages here are laid out with: `FixedAdvance` for text (a
/// letter is 0.55 of its size wide, a line 1.25 of it high), and every
/// picture is 80 by 40 px.
struct Ruler;

impl TextMeasure for Ruler {
    fn measure(&self, text: &str, font_size: Epx, max_width: Option<Epx>, font: Option<&str>) -> SizeEpx {
        FixedAdvance.measure(text, font_size, max_width, font)
    }

    fn image_size(&self, _key: ImageKey) -> Option<SizePx> {
        Some(SizePx::new(80.0, 40.0))
    }
}

/// A compiled page with its runtime, drawn in a 400x800 view as a host
/// draws it: the shared items that are held or fly go into `above`.
struct Fx {
    page: Page,
    rt: Runtime,
    rects: Vec<RectEpx>,
    draws: Vec<Draw>,
    above: Vec<Draw>,
}

impl Fx {
    fn new(src: &str) -> Fx {
        let c = compile(src, &|_| None);
        assert!(!gogo_ui::has_errors(&c.diags), "{:#?}", c.diags);
        let page = c.page;
        let rt = Runtime::new(&page);
        let mut fx = Fx { page, rt, rects: Vec::new(), draws: Vec::new(), above: Vec::new() };
        fx.frame();
        fx
    }

    fn node(&self, name: &str) -> NodeId {
        self.page.find(name).unwrap_or_else(|| panic!("no node named {name}"))
    }

    fn label(&self, name: &str) -> StrId {
        self.page.intern_lookup(name)
    }

    fn frame(&mut self) {
        let top: Option<NodeId> = self.rt.page_shared_lifted().first().copied();
        if top.is_none() {
            self.above.clear();
        }
        self.rt.frame_retained(&mut self.page, VIEW, &Ruler, &mut self.rects, &mut self.draws, top.map(|top| (top, &mut self.above)));
    }

    fn tick(&mut self, dt: f32) {
        self.rt.tick(&mut self.page, dt);
        self.frame();
    }

    fn rect(&self, name: &str) -> RectEpx {
        self.rects[self.node(name).index()]
    }

    /// The plates in `draws`, each as (x, y, w, h, alpha of its color).
    fn plates(draws: &[Draw]) -> Vec<(f32, f32, f32, f32, u8)> {
        draws.iter().filter_map(|d| if let Draw::Quad { rect, color, .. } = d { Some((rect.x.0, rect.y.0, rect.w.0, rect.h.0, color.0[3])) } else { None }).collect()
    }
}

const FLY: &str = "page_transition come {
    forward_enter { each page_shared_item { fly duration=0.4, easing=linear } }
    forward_exit { }
    back_exit { }
    back_enter { each page_shared_item { fly duration=0.4, easing=linear } }
}
";

/// The page that opens: one large picture.
fn person_page() -> Fx {
    Fx::new(&format!("{FLY}View v page_transition=come {{ Panel portrait page_shared_as=photo, background=#FF0000FF, width=200, height=100, halign=right, valign=bottom }}"))
}

/// The page it opens over: three rows, each with a small picture. Its
/// exit turns the rows away.
fn people_page() -> Fx {
    Fx::new(
        "page_transition list {
            forward_enter { }
            forward_exit { each page_item { rotate.y to=80, duration=0.2
                and opacity to=0, duration=0.2 } }
            back_exit { }
            back_enter { each page_shared_item { fly duration=0.4, easing=linear } }
        }
        View v page_transition=list { Column c {
            Panel anna page_item=true, height=60, width=fill { Panel annaThumb page_shared_as=photo, background=#00FF00FF, width=50, height=50 }
            Panel boris page_item=true, height=60, width=fill { Panel borisThumb page_shared_as=photo, background=#00FF00FF, width=50, height=50 }
            Panel vera page_item=true, height=60, width=fill { Panel veraThumb page_shared_as=photo, background=#00FF00FF, width=50, height=50 }
        } }",
    )
}

/// The item of the page that leaves is held where it is, lit, above its
/// page, while its row turns away. Then both items go the same way: the
/// one that comes starts at the other's box, as large as fits inside
/// it, clear, and ends at its own, solid; the one that leaves ends at
/// that box, clear.
///
/// Red when the held item turns and fades with its row, or the two
/// items do not meet.
#[test]
fn a_shared_item_flies_from_one_pages_box_to_the_others() {
    let (mut people, mut person): (Fx, Fx) = (people_page(), person_page());
    let (thumb, portrait): (RectEpx, RectEpx) = (people.rect("borisThumb"), person.rect("portrait"));
    let (boris_thumb, portrait_node): (NodeId, NodeId) = (people.node("borisThumb"), person.node("portrait"));
    let pressed: PointEpx = people.rect("boris").center();

    // The page that leaves: the pressed row's picture is held.
    let mut held: Vec<(StrId, RectEpx)> = Vec::new();
    people.rt.hold_page_shared_items(&people.page, &[people.label("photo")], Some(pressed), &Ruler, &mut held);
    assert_eq!(held, vec![(people.label("photo"), thumb)], "the picture in the row that was pressed");
    people.rt.play_page_slot(&people.page, PageSlot::ForwardExit, Some(pressed));
    people.tick(0.2);
    people.tick(0.0);
    assert_eq!(Fx::plates(&people.above), vec![(thumb.x.0, thumb.y.0, 50.0, 50.0, 255)], "held where it is, lit, though its row turned away");
    assert!(!Fx::plates(&people.draws).iter().any(|plate| plate.0 == thumb.x.0 && plate.1 == thumb.y.0), "and not drawn with its row");

    // The page that comes: its picture starts at the held one's box.
    assert!(person.rt.page_shared_fly(&person.page, PageSlot::ForwardEnter).is_some());
    person.rt.set_page_shared_boxes(&[(person.label("photo"), thumb)]);
    assert!(person.rt.play_page_slot(&person.page, PageSlot::ForwardEnter, None));
    person.frame();
    // 200 by 100 inside 50 by 50, shape kept: a quarter, the centers one.
    let start: &gogo_ui::Motion = &person.rt.motion[portrait_node];
    assert_eq!((start.translate.x, start.translate.y), (thumb.center().x - portrait.center().x, thumb.center().y - portrait.center().y), "at the other's box");
    assert_eq!((start.scale, start.opacity), ([0.25, 0.25], 0.0), "as large as fits inside it, clear");
    assert_eq!(person.rt.page_shared_lifted(), [portrait_node], "above its page");
    let mut arrivals: Vec<(StrId, RectEpx)> = Vec::new();
    assert!(person.rt.take_page_shared_arrivals(&mut arrivals));
    assert_eq!(arrivals, vec![(person.label("photo"), portrait)]);
    assert!(!person.rt.take_page_shared_arrivals(&mut arrivals), "handed once");

    // The held one flies to where that picture rests.
    people.rt.fly_page_shared_items_out(&people.page, &[(people.label("photo"), portrait)], 0.0, 0.4, Easing::LINEAR);
    // A tenth of the way: the one that leaves is solid still, the one
    // that comes clear still. One thing is seen, not two.
    people.tick(0.04);
    person.tick(0.04);
    assert_eq!((people.rt.motion[boris_thumb].opacity, person.rt.motion[portrait_node].opacity), (1.0, 0.0), "solid for the first part of the way");
    people.tick(0.16);
    person.tick(0.16);
    let half_way: PointEpx = PointEpx { x: (thumb.center().x + portrait.center().x) / 2.0, y: (thumb.center().y + portrait.center().y) / 2.0 };
    let (out, into): (&gogo_ui::Motion, &gogo_ui::Motion) = (&people.rt.motion[boris_thumb], &person.rt.motion[portrait_node]);
    assert!(out.opacity.abs() < 1e-3 && (into.opacity - 1.0).abs() < 1e-3, "half way the one that leaves is gone and the one that comes is solid: {} {}", out.opacity, into.opacity);
    let out_center: PointEpx = PointEpx { x: thumb.center().x + out.translate.x, y: thumb.center().y + out.translate.y };
    let into_center: PointEpx = PointEpx { x: portrait.center().x + into.translate.x, y: portrait.center().y + into.translate.y };
    assert!((out_center.x - half_way.x).abs() < Epx(0.01) && (out_center.y - half_way.y).abs() < Epx(0.01), "the one that leaves is half way: {out_center:?}");
    assert!((into_center.x - half_way.x).abs() < Epx(0.01) && (into_center.y - half_way.y).abs() < Epx(0.01), "so is the one that comes: {into_center:?}");
    assert!(people.rt.is_page_shared_flight_playing() && person.rt.is_page_slot_playing(&person.page, PageSlot::ForwardEnter));
    // Half way between a quarter and whole: 125 by 62.5 around that point.
    assert_eq!(Fx::plates(&person.above).iter().map(|plate| (plate.0, plate.1, plate.2, plate.3)).collect::<Vec<_>>(), vec![(half_way.x.0 - 62.5, half_way.y.0 - 31.25, 125.0, 62.5)], "drawn above its page, where the flight has it");

    people.tick(0.25);
    person.tick(0.25);
    people.tick(0.0);
    person.tick(0.0);
    assert_eq!((person.rt.motion[portrait_node].opacity, person.rt.motion[portrait_node].scale, person.rt.motion[portrait_node].translate.x), (1.0, [1.0, 1.0], Epx(0.0)), "at rest, solid");
    assert!(person.rt.page_shared_lifted().is_empty() && person.above.is_empty(), "a box of its page again");
    // 50 by 50 inside 200 by 100: 100 by 100.
    assert_eq!((people.rt.motion[boris_thumb].opacity, people.rt.motion[boris_thumb].scale), (0.0, [2.0, 2.0]), "gone into the other's box");
    assert!(!people.rt.is_page_shared_flight_playing() && people.rt.page_shared_lifted().is_empty());
}

/// The animation box is determined by what the node draws: a Label's
/// is the box of its text, an Image's the box of its picture, whatever
/// room the node takes. So a name and a title that both fill their
/// rows start with one text exactly on the other.
///
/// Red when the node's own box is matched: the title would start half
/// as large in the middle of the name's row, 178 epx beside the name.
#[test]
fn the_animation_box_is_determined_by_what_the_node_draws() {
    let mut people: Fx = Fx::new(&format!(
        "{FLY}View v page_transition=come {{ Column c valign=top {{
            Label name text=\"Anna\", font_size=20, width=fill, page_shared_as=who
            Image thumb source=\"res://pic.png\", width=50, height=50, halign=left, page_shared_as=photo
        }} }}"
    ));
    let mut person: Fx = Fx::new(&format!(
        "{FLY}View v page_transition=come {{ Column c valign=top {{
            Image portrait source=\"res://pic.png\", width=fill, height=300, page_shared_as=photo
            Label title text=\"Anna\", font_size=40, width=fill, page_shared_as=who
        }} }}"
    ));
    let (name, thumb, title, portrait): (RectEpx, RectEpx, RectEpx, RectEpx) = (people.rect("name"), people.rect("thumb"), person.rect("title"), person.rect("portrait"));
    assert_eq!((name.w, title.w, portrait.w), (Epx(400.0), Epx(400.0), Epx(400.0)), "each fills its row");
    // Four letters: 44 by 25 at size 20, 88 by 50 at size 40, from the
    // row's left. The picture, 2 to 1, in the middle of its box.
    let name_text: RectEpx = RectEpx { w: Epx(44.0), h: Epx(25.0), ..name };
    let title_text: RectEpx = RectEpx { w: Epx(88.0), h: Epx(50.0), ..title };
    let thumb_picture: RectEpx = RectEpx { y: thumb.y + Epx(12.5), h: Epx(25.0), ..thumb };
    let portrait_picture: RectEpx = RectEpx { y: portrait.y + Epx(50.0), h: Epx(200.0), ..portrait };

    let mut held: Vec<(StrId, RectEpx)> = Vec::new();
    people.rt.hold_page_shared_items(&people.page, &[people.label("who"), people.label("photo")], None, &Ruler, &mut held);
    assert_eq!(held, vec![(people.label("who"), name_text), (people.label("photo"), thumb_picture)], "the text's box and the picture's");

    person.rt.set_page_shared_boxes(&[(person.label("who"), name_text), (person.label("photo"), thumb_picture)]);
    assert!(person.rt.play_page_slot(&person.page, PageSlot::ForwardEnter, None));
    person.frame();
    let mut arrivals: Vec<(StrId, RectEpx)> = Vec::new();
    assert!(person.rt.take_page_shared_arrivals(&mut arrivals));
    assert_eq!(arrivals, vec![(person.label("who"), title_text), (person.label("photo"), portrait_picture)]);
    // Where each node's own box and its animation box are, as the
    // flight's first frame has them: a node scales about its center.
    let shown = |fx: &Fx, node: &str, laid_out: RectEpx, drawn: RectEpx| -> RectEpx {
        let motion: &gogo_ui::Motion = &fx.rt.motion[fx.node(node)];
        let center: PointEpx = laid_out.center();
        let scale: f32 = motion.scale[0];
        RectEpx { x: center.x + (drawn.x - center.x) * scale + motion.translate.x, y: center.y + (drawn.y - center.y) * scale + motion.translate.y, w: drawn.w * scale, h: drawn.h * scale }
    };
    assert_eq!(shown(&person, "title", title, title_text), name_text, "the title's letters start exactly on the name's");
    assert_eq!(shown(&person, "portrait", portrait, portrait_picture), thumb_picture, "the large picture starts exactly on the small one");
}

/// A Button with a text and no body flies by the box of that text, as a
/// Label does: a row of a list that is a Button as wide as its page
/// lands on the title of the page it opens.
///
/// Red when the Button is matched by its whole box: the title would
/// start larger than it rests, and the Button would shrink to a sliver.
#[test]
fn a_button_flies_by_the_box_of_its_text() {
    let mut list: Fx = Fx::new(&format!("{FLY}View v page_transition=come {{ Button row text=\"Anna\", font_size=20, width=fill, height=60, valign=top, page_shared_as=who }}"));
    let row: RectEpx = list.rect("row");
    assert_eq!((row.w, row.h), (Epx(400.0), Epx(60.0)));
    let mut held: Vec<(StrId, RectEpx)> = Vec::new();
    list.rt.hold_page_shared_items(&list.page, &[list.label("who")], None, &Ruler, &mut held);
    let [(_, text)] = held[..] else { panic!("{held:?}") };
    assert_eq!((text.w, text.h), (Epx(44.0), Epx(25.0)), "four letters at size 20, not the button's 400 by 60");
    assert_eq!(text.center(), row.center(), "in the middle of the button, where it draws them");
}

/// Of several boxes with one label the shared one is the box code
/// named, else the one in the item pressed, else the one that flew
/// last, else the first on screen in the file's order: a tile that
/// opens a list flies to the list's first row.
#[test]
fn which_box_is_the_shared_one() {
    let mut people: Fx = people_page();
    let photo: StrId = people.label("photo");
    let mut held: Vec<(StrId, RectEpx)> = Vec::new();
    people.rt.hold_page_shared_items(&people.page, &[photo], None, &Ruler, &mut held);
    assert_eq!(held, vec![(photo, people.rect("annaThumb"))], "three boxes, no press: the first on screen");
    people.rt.rest_page_slots();
    held.clear();

    people.rt.hold_page_shared_items(&people.page, &[photo], Some(people.rect("vera").center()), &Ruler, &mut held);
    assert_eq!(held, vec![(photo, people.rect("veraThumb"))], "the pressed row's");
    people.rt.rest_page_slots();
    assert!(people.rt.page_shared_lifted().is_empty(), "let go when the page is at rest again");

    // On the way back no press says which: the one that flew.
    people.rt.set_page_shared_boxes(&[(photo, RectEpx::new(20.0, 20.0, 200.0, 100.0))]);
    assert!(people.rt.play_page_slot(&people.page, PageSlot::BackEnter, None));
    let mut arrivals: Vec<(StrId, RectEpx)> = Vec::new();
    assert!(!people.rt.take_page_shared_arrivals(&mut arrivals) && people.rt.is_page_slot_playing(&people.page, PageSlot::BackEnter), "the flight starts in the page's next frame");
    people.frame();
    assert!(people.rt.take_page_shared_arrivals(&mut arrivals));
    assert_eq!(arrivals, vec![(photo, people.rect("veraThumb"))], "the box it flew from");
    people.rt.end_page_slots_now(&mut people.page);

    let anna_thumb: NodeId = people.node("annaThumb");
    people.rt.set_page_shared_item(anna_thumb);
    people.rt.hold_page_shared_items(&people.page, &[photo], Some(people.rect("vera").center()), &Ruler, &mut held);
    assert_eq!(held, vec![(photo, people.rect("annaThumb"))], "the box code named, whatever was pressed");

    let mut person: Fx = person_page();
    person.rt.hold_page_shared_items(&person.page, &[person.label("photo")], None, &Ruler, &mut held);
    assert_eq!(held.len(), 1, "the only one on screen");
}

/// A held item with no box to fly to is let go, and a page whose slot
/// has no flight, or no box of the label, starts none. With page
/// transitions off no slot says that items fly.
#[test]
fn no_pair_no_flight() {
    let mut people: Fx = people_page();
    let photo: StrId = people.label("photo");
    let mut held: Vec<(StrId, RectEpx)> = Vec::new();
    people.rt.hold_page_shared_items(&people.page, &[photo], Some(people.rect("anna").center()), &Ruler, &mut held);
    people.rt.fly_page_shared_items_out(&people.page, &[], 0.0, 0.4, Easing::LINEAR);
    assert!(people.rt.page_shared_lifted().is_empty() && !people.rt.is_page_shared_flight_playing(), "let go");

    // `forward_enter` of this page has no flight.
    people.rt.set_page_shared_boxes(&[(photo, RectEpx::new(0.0, 0.0, 10.0, 10.0))]);
    people.rt.play_page_slot(&people.page, PageSlot::ForwardExit, None);
    let mut arrivals: Vec<(StrId, RectEpx)> = vec![(photo, RectEpx::ZERO)];
    assert!(people.rt.take_page_shared_arrivals(&mut arrivals) && arrivals.is_empty(), "the slot looked, and nothing flies");

    let mut person: Fx = person_page();
    person.rt.set_motion(&person.page, MotionSettings { page_transitions: MotionSetting::Off, other_anims: MotionSetting::On }, OsMotion::Full);
    assert!(person.rt.page_shared_fly(&person.page, PageSlot::ForwardEnter).is_none());
}

/// A program whose `page_shared_as=` label is on one page only does not
/// build: the box would never fly. With the label on a second page it
/// builds.
///
/// Red when a label nothing pairs with gets through the build.
#[test]
fn a_label_on_one_page_of_a_program_does_not_build() {
    let dir = std::env::temp_dir().join(format!("gogo_page_shared_build_{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let ui = dir.join("ui");
    std::fs::create_dir_all(&ui).unwrap();
    let out = dir.join("pages.rs");
    std::fs::write(ui.join("people.gogo"), "View people {\n    Panel photo page_shared_as=portrait, width=40, height=40\n}\n").unwrap();
    std::fs::write(ui.join("person.gogo"), "View person {\n    Panel photo width=200, height=200\n}\n").unwrap();
    let why: String = gogo_ui::build_pages(&ui, &out, gogo_ui::BuildOptions::new(&dir)).unwrap_err();
    assert!(why.contains("people.gogo: `page_shared_as=portrait` is on this page only. A box flies between two pages that carry the same label: write `page_shared_as=portrait` on a box of the other page too, or take it out here"), "{why}");
    std::fs::write(ui.join("person.gogo"), "View person {\n    Panel photo page_shared_as=portrait, width=200, height=200\n}\n").unwrap();
    let built = gogo_ui::build_pages(&ui, &out, gogo_ui::BuildOptions::new(&dir));
    let _ = std::fs::remove_dir_all(&dir);
    built.expect("two pages carry the label");
}
