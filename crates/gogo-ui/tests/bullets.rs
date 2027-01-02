//! The boxes a Document shows in place of its items' bullets (`template
//! Bullet`): which items have them, where they sit, and the item a press on one
//! reaches the page with (docs/todo-claude.md, CL101).
#![cfg(feature = "markdown")]

use gogo_ui::layout::{FixedAdvance, RectEpx};
use gogo_ui::outlines::MotionEnd;
use gogo_ui::runtime::Runtime;
use gogo_ui::{BulletItem, Buttons, Draw, Epx, ImageKey, Input, KeptFrame, Kind, NodeId, Page, Phase, PointEpx, TextPlace, Touch, compile, has_errors, prop};

const VIEW: RectEpx = RectEpx::new(0.0, 0.0, 400.0, 800.0);

/// A letter for each bullet, so a test finds it among what is drawn. An item's
/// words move in by 30.
const PAGE: &str = r#"
text_theme Reader { list indent=30 }
View v {
    Column col valign=top {
        Document talk text_theme=Reader, height=300 {
            template Bullet for_type=worked {
                Label word text="W", halign=right, valign=center
            }
            template Bullet for_type=failed {
                Button again text="F", width=20, height=12, halign=right, valign=center, on:activate=TryAgain
            }
        }
    }
}
"#;

const TALK: &str = "Did it:\n\n- [worked] Build it\n- [failed] Push **it**\n- Plain\n- [unknown] Kept";

struct Fx {
    page: Page,
    rt: Runtime,
    input: Input,
    kept: KeptFrame,
    draws: Vec<Draw>,
    now: f64,
}

impl Fx {
    fn new(src: &str, talk: &str) -> Fx {
        let c = compile(src, &|_| None);
        assert!(!has_errors(&c.diags), "{:#?}", c.diags);
        let rt = Runtime::new(&c.page);
        let mut fx = Fx { page: c.page, rt, input: Input::new(), kept: KeptFrame::default(), draws: Vec::new(), now: 0.0 };
        fx.say(talk);
        fx
    }

    fn talk(&self) -> NodeId {
        self.page.find("talk").expect("the Document")
    }

    fn say(&mut self, talk: &str) {
        let document: NodeId = self.talk();
        self.rt.set_markdown(&mut self.page, document, talk);
        self.frame();
    }

    fn frame(&mut self) {
        self.input.tick(&self.page, &mut self.rt, self.kept.frame(), 0.016);
        self.rt.tick(&mut self.page, 0.016);
        self.kept.frame_retained(&mut self.rt, &mut self.page, VIEW, &FixedAdvance, &mut self.draws, None);
    }

    /// The words of each block and each plain bullet, in the order drawn.
    fn blocks(&self) -> Vec<&str> {
        self.draws.iter().filter_map(|draw| if let Draw::RichText { rich, .. } = draw { Some(self.page.rich(*rich).text()) } else { None }).collect()
    }

    /// Where the drawn block whose words start with `start` sits.
    fn block(&self, start: &str) -> RectEpx {
        let found = self.draws.iter().find_map(|draw| match draw {
            Draw::RichText { rect, rich, .. } if self.page.rich(*rich).text().starts_with(start) => Some(*rect),
            _ => None,
        });
        found.unwrap_or_else(|| panic!("`{start}` shows among {:?}", self.blocks()))
    }

    /// The box of item `item`'s bullet, with the letter it shows; `None` for a
    /// plain bullet.
    fn bullet(&self, item: usize) -> Option<(&str, RectEpx)> {
        let row: NodeId = self.rt.bullet_row(&self.page, self.talk(), item)?;
        let inside = self.page.node_ids().filter(|node| self.page.nodes[*node].parent == row);
        inside.into_iter().find_map(|node| Some((self.rt.text_of(&self.page, node)?, self.kept.frame().rects()[node.index()])))
    }

    /// Presses the middle of `rect`; each event's handler, with what it is
    /// about.
    fn press(&mut self, rect: RectEpx) -> Vec<(String, Option<TextPlace>)> {
        let at: PointEpx = rect.center();
        let mut heard: Vec<(String, Option<TextPlace>)> = Vec::new();
        for (phase, buttons) in [(Phase::Down, Buttons::PRIMARY), (Phase::Up, Buttons::NONE)] {
            self.now += 0.05;
            for event in self.input.touch(&self.page, &mut self.rt, self.kept.frame(), &FixedAdvance, Touch::mouse(phase, at, self.now, buttons)) {
                if let Some(name) = self.page.handler_name(&event) {
                    heard.push((name.to_string(), self.rt.text_place_of(&self.page, event.node)));
                }
            }
            self.frame();
        }
        heard
    }
}

/// An item that starts with a name the file has boxes for shows them where its
/// bullet would be, in the first frame, and its words without the name. Any
/// other item shows as on GitHub.
///
/// Red when a chat says `[worked] Build it`, or a README that has an item like
/// that loses its words.
#[test]
fn a_named_item_shows_its_boxes_as_its_bullet() {
    let fx: Fx = Fx::new(PAGE, TALK);
    assert_eq!(fx.blocks(), ["Did it:", "Build it", "Push it", "•", "Plain", "•", "[unknown] Kept"]);
    for (item, letter, words) in [(0, "W", "Build"), (1, "F", "Push")] {
        let (shown, rect): (&str, RectEpx) = fx.bullet(item).expect("its boxes");
        let words: RectEpx = fx.block(words);
        assert_eq!((shown, words.x), (letter, Epx(30.0)));
        assert!(rect.x >= Epx::ZERO && rect.right() < words.x && rect.y >= words.y && rect.bottom() <= words.bottom(), "{rect:?} left of {words:?}, on its line");
    }
    assert_eq!((fx.bullet(2), fx.bullet(3)), (None, None));
    // Right of the room of a bullet, as gogo's own mark is.
    let (_, rect): (&str, RectEpx) = fx.bullet(0).expect("its boxes");
    let plain: RectEpx = fx.draws.iter().find_map(|draw| if let Draw::RichText { rect, rich, .. } = draw { (fx.page.rich(*rich).text() == "•").then_some(*rect) } else { None }).expect("a plain bullet");
    assert_eq!(rect.right(), plain.right());
}

/// What is no name of an item: a task, a link, a number's item, a name in the
/// middle, one with a letter right after it, and words in a block of code.
#[test]
fn other_brackets_stay_words() {
    let bare: String = PAGE.replace("for_type=worked", "for_type=done");
    for (talk, blocks) in [
        ("- [worked](https://a.b) Build it", vec!["•", "worked Build it"]),
        ("1. [worked] Build it", vec!["1.", "[worked] Build it"]),
        ("- Build [worked] it", vec!["•", "Build [worked] it"]),
        ("- [worked]it", vec!["•", "[worked]it"]),
        ("[worked] Build it", vec!["[worked] Build it"]),
        ("```\n- [worked] Build it\n```", vec!["- [worked] Build it"]),
        ("- \\[worked] Build it", vec!["•", "[worked] Build it"]),
    ] {
        assert_eq!(Fx::new(PAGE, talk).blocks(), blocks, "{talk}");
        assert!(Fx::new(PAGE, talk).rt.bullet_row(&Fx::new(PAGE, talk).page, Fx::new(PAGE, talk).talk(), 0).is_none(), "{talk}");
    }
    assert_eq!(Fx::new(&bare, "- [worked] Build it").blocks(), ["•", "[worked] Build it"], "a name of no template");
    assert_eq!(Fx::new(PAGE, "- [x] Build it").bullet(0), None, "a task has its Check");
}

/// The name may have its words on the next line, none at all, and lists and
/// paragraphs in and after its item.
#[test]
fn an_items_words_start_after_its_name() {
    for (talk, blocks) in [
        ("* [worked]   Build it", vec!["Build it"]),
        ("- [worked]\n  Build it", vec!["Build it"]),
        ("- [worked] Build\n  it", vec!["Build it"]),
        ("- [worked]", vec![""]),
        ("- [worked] **Build** `it`\n\n  And more\n- [failed] Push", vec!["Build it", "And more", "Push"]),
        ("- [worked] Build\n  - [failed] Push\n  - Wait", vec!["Build", "Push", "•", "Wait"]),
        ("> - [worked] Build it", vec!["Build it"]),
        // The text has an address of that name: still a bullet.
        ("- [worked] Build it\n\n[worked]: https://a.b", vec!["Build it"]),
    ] {
        let fx: Fx = Fx::new(PAGE, talk);
        assert_eq!(fx.blocks(), blocks, "{talk}");
        assert_eq!(fx.bullet(0).map(|(letter, _)| letter), Some("W"), "{talk}");
    }
    let nested: Fx = Fx::new(PAGE, "- [worked] Build\n  - [failed] Push");
    let (outer, inner) = (nested.bullet(0).expect("its boxes").1, nested.bullet(1).expect("its boxes").1);
    assert!(inner.right() == outer.right() + Epx(30.0) && inner.y > outer.bottom(), "{outer:?} {inner:?}");
}

/// With no `for_type=` a template is every other bullet, and no task's and no
/// number's.
#[test]
fn a_template_with_no_type_is_every_plain_bullet() {
    let page: String = PAGE.replace("template Bullet for_type=failed {", "template Bullet {");
    let fx: Fx = Fx::new(&page, "- [worked] One\n- Two\n- [failed] Three\n- [ ] Four\n\n1. Five");
    assert_eq!([0, 1, 2].map(|item| fx.bullet(item).map(|(letter, _)| letter)), [Some("W"), Some("F"), Some("F")]);
    let blocks: Vec<&str> = fx.blocks();
    assert!(!blocks.contains(&"•") && blocks.contains(&"[failed] Three") && blocks.contains(&"1."), "{blocks:?}");
}

/// A press on a box reaches the page with the item it is the bullet of.
#[test]
fn a_press_on_a_bullet_carries_its_item() {
    let mut fx: Fx = Fx::new(PAGE, TALK);
    let (_, button): (&str, RectEpx) = fx.bullet(1).expect("its boxes");
    let row: NodeId = fx.rt.bullet_row(&fx.page, fx.page.find("talk").expect("the Document"), 1).expect("its boxes");
    assert_eq!(fx.press(button), [("TryAgain".to_string(), Some(TextPlace::Bullet(BulletItem { bullet: "failed".to_string(), text: "Push it".to_string(), row })))]);
}

/// A word that changes shows its other boxes in that frame, and the items
/// around it keep theirs: the same nodes, so a ring that turns in one turns on.
#[test]
fn a_bullet_that_changes_leaves_the_others_alone() {
    let mut fx: Fx = Fx::new(PAGE, "- [worked] One\n- [worked] Two\n- [worked] Three");
    let row = |fx: &Fx, item: usize| fx.rt.bullet_row(&fx.page, fx.talk(), item);
    let before = [0, 2].map(|item| row(&fx, item));
    fx.say("- [worked] One\n- [failed] Two\n- [worked] Three\n- [worked] Four");
    assert_eq!([0, 1, 2, 3].map(|item| fx.bullet(item).map(|(letter, _)| letter)), [Some("W"), Some("F"), Some("W"), Some("W")]);
    assert_eq!([0, 2].map(|item| row(&fx, item)), before);
    assert_eq!(fx.blocks(), ["One", "Two", "Three", "Four"]);
    fx.say("- One\n- [failed] Two\n- [worked] Three\n- [worked] Four");
    assert_eq!((fx.bullet(0), fx.blocks()), (None, vec!["•", "One", "Two", "Three", "Four"]), "a name that is gone");
    fx.say("- [failed] One\n- [failed] Two\n- [worked] Three\n- [worked] Four");
    assert_eq!((fx.bullet(0).map(|(letter, _)| letter), fx.blocks()), (Some("F"), vec!["One", "Two", "Three", "Four"]), "and there again");
    fx.say("Nothing.");
    assert!((0..4).all(|item| fx.bullet(item).is_none()) && !fx.draws.iter().any(|draw| matches!(draw, Draw::Text { text, .. } if fx.page.str(*text) == "W")), "gone with their items");
}

/// A picture that plays by itself (`is_playing=true`) moves in the bullet of
/// each item in view, and asks for no frame once they are out of view or gone.
///
/// Red when a ring for a command that runs stands still, or a ring nobody sees
/// keeps the program drawing.
#[test]
fn a_picture_plays_in_a_bullet_in_view() {
    let page: String = PAGE.replace(r#"Label word text="W", halign=right, valign=center"#, r#"Image ring 12x12, source="res://ring.svg", is_playing=true"#);
    let many: String = format!("- [worked] One\n- [worked] Two\n\n{}", "Words.\n\n".repeat(100));
    let mut fx: Fx = Fx::new(&page, &many);
    let ring: NodeId = fx.page.node_ids().find(|node| fx.page.nodes[*node].kind == Kind::Image).expect("the ring");
    let picture: ImageKey = fx.rt.resolved().get(&fx.page, ring, prop::SOURCE).expect("its picture");
    fx.rt.set_picture_motion_ends([(picture, MotionEnd::Never)].into_iter());
    let moving = |fx: &mut Fx, item: usize| {
        // The scroll bar fades away meanwhile.
        (0..200).for_each(|_| fx.frame());
        let row: NodeId = fx.rt.bullet_row(&fx.page, fx.talk(), item)?;
        Some(fx.page.node_ids().any(|node| fx.page.nodes[node].parent == row && fx.rt.is_picture_moving(node)))
    };
    assert_eq!([0, 1].map(|item| moving(&mut fx, item)), [Some(true), Some(true)]);
    assert!(fx.rt.is_moving());
    fx.rt.set_scroll(fx.talk(), PointEpx { x: Epx::ZERO, y: Epx(1000.0) });
    assert_eq!(moving(&mut fx, 0), None);
    assert!(!fx.rt.is_moving(), "out of view");
    fx.rt.set_scroll(fx.talk(), PointEpx { x: Epx::ZERO, y: Epx::ZERO });
    assert_eq!(moving(&mut fx, 0), Some(true), "in view again");
    fx.say("- Plain");
    assert_eq!(moving(&mut fx, 0), None);
    assert!(!fx.rt.is_moving(), "gone with its item");
}

/// An item whose words are written anew each second keeps its bullet's box, and
/// the picture in it turns on from where it was.
///
/// Red when the ring of a command that runs jumps back each time the line says
/// another second.
#[test]
fn a_picture_plays_on_as_its_item_changes() {
    let page: String = PAGE.replace(r#"Label word text="W", halign=right, valign=center"#, r#"Image ring 12x12, source="res://ring.svg", is_playing=true"#);
    let item = |seconds: u32| format!("- [worked] Runs {seconds}s");
    let mut fx: Fx = Fx::new(&page, &item(1));
    let ring: NodeId = fx.page.node_ids().find(|node| fx.page.nodes[*node].kind == Kind::Image).expect("the ring");
    let picture: ImageKey = fx.rt.resolved().get(&fx.page, ring, prop::SOURCE).expect("its picture");
    fx.rt.set_picture_motion_ends([(picture, MotionEnd::Never)].into_iter());
    (0..10).for_each(|_| fx.frame());
    let shown = |fx: &Fx| -> (NodeId, f32) {
        let row: NodeId = fx.rt.bullet_row(&fx.page, fx.talk(), 0).expect("its bullet");
        let ring: NodeId = fx.page.node_ids().find(|node| fx.page.nodes[*node].parent == row).expect("the ring there");
        (ring, fx.rt.resolved().get(&fx.page, ring, prop::PICTURE_TIME).expect("it plays").0)
    };
    for seconds in 1..12 {
        let (box_before, time_before): (NodeId, f32) = shown(&fx);
        let talk: NodeId = fx.talk();
        fx.rt.replace_markdown_end(&mut fx.page, talk, item(seconds).len(), &item(seconds + 1));
        fx.frame();
        let (box_now, time): (NodeId, f32) = shown(&fx);
        assert!(box_now == box_before && time > time_before && time < time_before + 0.1, "{box_before:?} at {time_before}, then {box_now:?} at {time}");
    }
}

/// `width=` says how wide a bullet is: the item's words start right of it, as
/// far from it as from any bullet, and fold in the room that is left. The items
/// around it stay where they are, and the words move back once the item has
/// another bullet.
///
/// Red when a small drawing in place of a bullet covers the first words of its
/// item.
#[test]
fn a_wide_bullet_moves_its_items_words() {
    let page: String = PAGE.replace("template Bullet for_type=failed {", "template Bullet for_type=wide, width=72 {\n                Rectangle width=fill, height=10, color=#FF0000\n            }\n            template Bullet for_type=failed {");
    let long: &str = "Long words that nearly fill one line of this";
    let talk = |bullet: &str| format!("- [worked] Build it\n- [{bullet}] {long}\n  - [worked] Inside\n- Plain");
    let places = |fx: &Fx| ["Build it", long, "Inside", "Plain"].map(|words| fx.block(words));
    for zoom in [1.0, 2.0] {
        let page: String = page.replace("Document talk ", &format!("Document talk zoom={zoom}, "));
        let mut fx: Fx = Fx::new(&page, &talk("worked"));
        let gap: Epx = Epx(30.0 * zoom) - fx.bullet(0).expect("its boxes").1.right();
        let narrow: [RectEpx; 4] = places(&fx);
        fx.say(&talk("wide"));
        let wide: [RectEpx; 4] = places(&fx);
        assert_eq!(wide.map(|rect| rect.x), [Epx(30.0 * zoom), Epx(72.0 * zoom) + gap, Epx(60.0 * zoom), Epx(30.0 * zoom)], "at zoom {zoom}");
        assert_eq!((wide[1].right(), narrow[1].right()), (Epx(400.0), Epx(400.0)), "its words end where they did");
        assert!(wide[1].h > narrow[1].h, "they fold in less room: {:?}, {:?}", wide[1], narrow[1]);
        let bar: RectEpx = fx.draws.iter().find_map(|draw| if let Draw::Quad { rect, color, .. } = draw { (color.0 == [255, 0, 0, 255]).then_some(*rect) } else { None }).expect("the boxes of the wide bullet");
        assert_eq!((bar.x, bar.w), (Epx::ZERO, Epx(72.0 * zoom)));
        fx.say(&talk("worked"));
        assert_eq!(places(&fx), narrow, "back with another bullet");
    }
}

/// Boxes are made for the items in view alone, and move with them.
#[test]
fn only_items_in_view_have_boxes() {
    let many: String = (0..2000).map(|at| format!("- [worked] Step {at}\n")).collect();
    let mut fx: Fx = Fx::new(PAGE, &many);
    let count = fx.page.nodes.len();
    for y in [9000.0, 300.0, 20000.0] {
        fx.rt.set_scroll(fx.talk(), PointEpx { x: Epx::ZERO, y: Epx(y) });
        fx.frame();
        let letters: Vec<RectEpx> = fx.draws.iter().filter_map(|draw| if let Draw::Text { rect, text, .. } = draw { (fx.page.str(*text) == "W").then_some(*rect) } else { None }).collect();
        let items: Vec<RectEpx> = fx.draws.iter().filter_map(|draw| if let Draw::RichText { rect, .. } = draw { Some(*rect) } else { None }).collect();
        assert_eq!(letters.len(), items.len(), "one for each item in view at {y}");
        assert!(letters.iter().zip(&items).all(|(letter, item)| letter.y >= item.y && letter.bottom() <= item.bottom()), "{letters:?} {items:?}");
    }
    assert!(fx.page.nodes.len() < count + 20, "{} nodes, from {count}", fx.page.nodes.len());
}

/// What a person selects is the words, and the text code wrote keeps the name.
#[test]
fn a_selection_is_the_words_and_their_place_in_the_source() {
    let mut fx: Fx = Fx::new(PAGE, TALK);
    let words: RectEpx = fx.block("Build it");
    let (from, to): (PointEpx, PointEpx) = (PointEpx { x: words.x, y: words.y + Epx(4.0) }, PointEpx { x: words.x + Epx(300.0), y: words.y + Epx(4.0) });
    for (phase, at, buttons) in [(Phase::Down, from, Buttons::PRIMARY), (Phase::Move, to, Buttons::PRIMARY), (Phase::Up, to, Buttons::NONE)] {
        fx.now += 0.05;
        fx.input.touch(&fx.page, &mut fx.rt, fx.kept.frame(), &FixedAdvance, Touch::mouse(phase, at, fx.now, buttons));
        fx.frame();
    }
    assert_eq!(fx.input.selected_text(&fx.page, &fx.rt).as_deref(), Some("Build it"));
    assert_eq!(fx.rt.source_of(fx.talk()), Some(TALK));
}

/// The names are a type of the page's: a wrong one does not build. The handler
/// gets the item.
#[test]
fn the_build_writes_an_enum_of_the_bullets() {
    let c = compile(PAGE, &|_| None);
    let rust: String = gogo_ui::emit::emit_rust(&c.page, "chat").expect("the page builds");
    for line in ["pub enum Bullet {\n        Worked,\n        Failed,\n    }", "Bullet::Worked => \"[worked]\",", "TryAgain(gogo_ui::BulletItem),", "(\"TryAgain\", gogo_ui::TextPlace::Bullet(about)) => Some(Handler::TryAgain(about)),"] {
        assert!(rust.contains(line), "{line}\n{rust}");
    }
    let none = compile("View v { Document talk height=300 { template Bullet { Label text=\"-\" } } }", &|_| None);
    assert!(!gogo_ui::emit::emit_rust(&none.page, "chat").expect("the page builds").contains("enum Bullet"), "no name, no enum");
    let in_widget = compile("widget Talk {\n    code crate::Talk\n    Document words height=300 {\n        template Bullet for_type=worked {\n            Label text=\"W\"\n        }\n    }\n}\nView v {\n    Talk talk\n}\n", &|_| None);
    let rust: String = gogo_ui::emit::emit_widget_code(&[("m", &in_widget.page)], &gogo_ui::emit::WidgetCode { widgets: &in_widget.widgets }).expect("the widget builds");
    assert!(rust.contains("pub enum TalkBullet {\n    Worked,\n}"), "{rust}");
}

/// Each wrong line says what to write in its place.
#[test]
fn a_wrong_template_of_a_bullet_is_refused() {
    let dot: &str = "{ Circle size=8, color=#3FB950 }";
    for (template, says) in [
        (format!("template Mark {dot}"), "and `template Bullet`, what shows in place of an item's bullet"),
        (format!("template Bullet for_type=\"It worked\" {dot}"), "takes one word of small letters, digits and `_`"),
        (format!("template Bullet for_type=Worked {dot}"), "takes one word of small letters, digits and `_`"),
        (format!("template Bullet for_type=x {dot}"), "`- [x]` is a task that is done"),
        (format!("template Bullet for_type=worked, size=8 {dot}"), "`size=` on a `template Bullet` line"),
        (format!("template Bullet for_type=worked, width=hug {dot}"), "`width=` of a `template Bullet` takes a number"),
        (format!("template CodeBlock for_type=sh, width=72 {dot}"), "`width=` on a `template CodeBlock` line"),
        (format!("template Bullet $title=\"\" {dot}"), "`$title` on a `template Bullet` line"),
        ("template Bullet for_type=worked { }".to_string(), "an empty `template Bullet` shows nothing"),
        (format!("template Bullet for_type=worked {dot}\n        template Bullet for_type=worked {dot}"), "a second `template Bullet for_type=worked`"),
        (format!("template Bullet {dot}\n        template Bullet {dot}"), "a second `template Bullet` with no `for_type=`"),
    ] {
        let src: String = format!("View v {{\n    Document talk height=300 {{\n        {template}\n    }}\n}}\n");
        let found: Vec<String> = compile(&src, &|_| None).diags.iter().filter(|diag| diag.severity == gogo_ui::Severity::Error).map(|diag| diag.message.clone()).collect();
        assert!(found.len() == 1 && found[0].contains(says), "{template}\n{found:#?}");
    }
}
