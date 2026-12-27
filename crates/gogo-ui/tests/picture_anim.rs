//! `anim <name> for=<Image>`: the anim plays the motion that the Image's
//! picture holds. The clock it writes (`PropKey::PictureTime`) reaches
//! the Image's draw; how long it runs comes from the host; an Image off
//! screen asks for no frame; another picture on the Image starts the
//! clock again; and the lines the compiler refuses.
use gogo_ui::anim::Finish;
use gogo_ui::draw::{Draw, PictureLook, draw};
use gogo_ui::layout::{FixedAdvance, RectEpx};
use gogo_ui::outlines::MotionEnd;
use gogo_ui::outlines::motion::Seconds;
use gogo_ui::page::{ImageKey, NodeId, PropKey, StrId, Value};
use gogo_ui::prop;
use gogo_ui::runtime::{Runtime, resolve_animated};
use gogo_ui::{Color_Straight_Srgb_4xU8_RGBA, KeptFrame, Page, compile};

const PAGE: &str = "anim think for=spark\nView v { Panel box { Image spark 40x40, source=\"res://spark.svg\" } }";

struct Fx {
    page: Page,
    rt: Runtime,
    spark: NodeId,
    think: StrId,
}

impl Fx {
    fn new(src: &str) -> Fx {
        let c = compile(src, &|_| None);
        assert!(!gogo_ui::has_errors(&c.diags), "{:#?}", c.diags);
        let page: Page = c.page;
        let rt = Runtime::new(&page);
        let spark: NodeId = page.find("spark").expect("the Image");
        let think: StrId = page.intern_lookup("think");
        Fx { page, rt, spark, think }
    }

    /// The picture a node's `source=` names in the file.
    fn picture(&self, node: NodeId) -> ImageKey {
        match self.page.prop(node, PropKey::Source) {
            Some(Value::VImage(key)) => key,
            other => panic!("no picture: {other:?}"),
        }
    }

    /// One frame: the anims move by `dt`, and the look is made.
    ///
    /// Returns whether the page asks for another frame.
    fn frame(&mut self, dt: f32) -> bool {
        let is_moving: bool = self.rt.tick(&mut self.page, dt);
        resolve_animated(&self.page, &mut self.rt);
        is_moving | self.rt.is_moving()
    }

    /// What the Image's draw says of its picture, and the draw's tint.
    fn look(&mut self) -> (PictureLook, Color_Straight_Srgb_4xU8_RGBA) {
        let resolved = resolve_animated(&self.page, &mut self.rt);
        let kept = KeptFrame::fresh(&self.page, resolved, RectEpx::new(0.0, 0.0, 200.0, 200.0), &FixedAdvance);
        let draws: Vec<Draw> = draw(&self.page, kept.frame());
        let at: usize = draws.iter().position(|d| matches!(d, Draw::Image { .. })).expect("an Image draw");
        let Draw::Image { tint, .. } = draws[at] else { unreachable!() };
        // The look is the command right before its Image, when it has one.
        let look: PictureLook = match at.checked_sub(1).map(|before| &draws[before]) {
            Some(Draw::PictureLook { look }) => *look,
            _ => PictureLook::AT_REST,
        };
        assert_eq!(draws.iter().filter(|d| matches!(d, Draw::PictureLook { .. })).count(), usize::from(look != PictureLook::AT_REST), "a look comes only with its Image: {draws:?}");
        (look, tint)
    }

    fn time(&mut self) -> Option<f32> {
        self.look().0.time.map(|seconds| seconds.0)
    }

    fn play(&mut self) {
        self.rt.play_id(&self.page, self.think, Finish::Nothing);
    }
}

fn near(a: Option<f32>, b: f32) -> bool {
    a.is_some_and(|a| (a - b).abs() < 1e-4)
}

fn codes(src: &str) -> Vec<String> {
    compile(src, &|_| None).diags.iter().map(|d| d.code.clone()).collect()
}

#[test]
fn a_play_runs_the_pictures_clock_to_the_end_the_host_said() {
    let mut fx = Fx::new(PAGE);
    let spark_svg: ImageKey = fx.picture(fx.spark);
    fx.rt.set_picture_motion_ends([(spark_svg, MotionEnd::At(Seconds(2.0)))].into_iter());
    assert_eq!(fx.time(), None, "nothing plays: the picture is at rest");
    fx.play();
    assert!(fx.frame(0.5));
    assert!(near(fx.time(), 0.5), "{:?}", fx.time());
    assert!(fx.frame(1.0));
    assert!(near(fx.time(), 1.5), "the clock is in the picture's own seconds: {:?}", fx.time());
    fx.frame(1.0);
    assert!(near(fx.time(), 2.0), "past the end the picture stays at its end: {:?}", fx.time());
    assert_eq!(fx.rt.take_finished(), vec![fx.think]);
    assert!(!fx.frame(0.1), "ended: no frame is asked for");
    assert!(near(fx.time(), 2.0));
}

#[test]
fn a_stop_that_restores_shows_the_picture_at_rest() {
    let mut fx = Fx::new(PAGE);
    let spark_svg: ImageKey = fx.picture(fx.spark);
    fx.rt.set_picture_motion_ends([(spark_svg, MotionEnd::Never)].into_iter());
    fx.play();
    fx.frame(0.25);
    assert!(near(fx.time(), 0.25));
    fx.rt.stop_id(fx.think, true);
    assert_eq!(fx.time(), None);
    assert!(!fx.frame(0.1));
}

#[test]
fn speed_and_repeat_are_the_headers() {
    let mut fx = Fx::new("anim think for=spark, speed=2, repeat=forever\nView v { Image spark 40x40, source=\"res://spark.svg\" }");
    let spark_svg: ImageKey = fx.picture(fx.spark);
    fx.rt.set_picture_motion_ends([(spark_svg, MotionEnd::At(Seconds(2.0)))].into_iter());
    fx.play();
    fx.frame(0.5);
    assert!(near(fx.time(), 1.0), "twice as fast: {:?}", fx.time());
    assert!(fx.frame(0.75), "a picture that ends starts again with `repeat=forever`");
    assert!(near(fx.time(), 0.5), "{:?}", fx.time());
}

#[test]
fn a_picture_that_loops_keeps_a_small_clock() {
    let mut fx = Fx::new(PAGE);
    let spark_svg: ImageKey = fx.picture(fx.spark);
    fx.rt.set_picture_motion_ends([(spark_svg, MotionEnd::Loops { from: Seconds(0.5), every: Seconds(1.0) })].into_iter());
    fx.play();
    let mut clock: f32 = 0.0;
    for _ in 0..100 {
        assert!(fx.frame(0.25));
        clock += 0.25;
        let time: f32 = fx.time().expect("it plays");
        assert!(time < 2.75, "the clock goes back by the loop: {time}");
        assert!(((clock - time) % 1.0).abs() < 1e-4, "and only by whole loops: {time} at {clock}");
    }
}

#[test]
fn an_image_off_screen_asks_for_no_frame() {
    let mut fx = Fx::new(PAGE);
    let spark_svg: ImageKey = fx.picture(fx.spark);
    let panel: NodeId = fx.page.find("box").expect("the Panel");
    fx.rt.set_picture_motion_ends([(spark_svg, MotionEnd::Never)].into_iter());
    fx.play();
    assert!(fx.frame(0.25));
    fx.rt.set_visible(&mut fx.page, panel, false);
    // The frame that hides the Panel still moved the clock, before the
    // look said the Panel is gone.
    fx.frame(0.25);
    assert!(!fx.frame(0.25), "the Panel around the Image is gone");
    assert!(!fx.frame(0.25));
    fx.rt.set_visible(&mut fx.page, panel, true);
    assert!(fx.frame(0.25), "shown again: the frame that shows it asks for the next");
    fx.frame(0.25);
    assert!(near(fx.time(), 0.75), "the clock stood while the Image was gone: {:?}", fx.time());
}

#[test]
fn a_play_waits_for_the_host_to_say_how_long_pictures_last() {
    let mut fx = Fx::new(PAGE);
    let spark_svg: ImageKey = fx.picture(fx.spark);
    fx.play();
    assert!(!fx.frame(0.25), "nobody said how long: the play waits and asks for nothing");
    assert!(fx.rt.take_finished().is_empty());
    fx.rt.set_picture_motion_ends([(spark_svg, MotionEnd::At(Seconds(1.0)))].into_iter());
    assert!(fx.frame(0.25));
    assert!(near(fx.time(), 0.25));
}

#[test]
fn another_picture_on_the_image_starts_its_motion_from_the_beginning() {
    let mut fx = Fx::new("anim think for=spark\nView v { Image spark 40x40, source=\"res://spark.svg\"; Image other 40x40, source=\"res://other.svg\"; Image still 40x40, source=\"res://still.png\" }");
    let spark_svg: ImageKey = fx.picture(fx.spark);
    let other_svg: ImageKey = fx.picture(fx.page.find("other").expect("an Image"));
    let still_png: ImageKey = fx.picture(fx.page.find("still").expect("an Image"));
    fx.rt.set_picture_motion_ends([(spark_svg, MotionEnd::Never), (other_svg, MotionEnd::At(Seconds(3.0)))].into_iter());
    fx.play();
    fx.frame(0.5);
    fx.frame(0.5);
    assert!(near(fx.time(), 1.0));
    fx.rt.set_prop(fx.spark, prop::SOURCE, other_svg);
    fx.frame(0.25);
    fx.frame(0.25);
    assert!(near(fx.time(), 0.25), "the frame after the write starts the new picture: {:?}", fx.time());
    fx.frame(3.0);
    assert_eq!(fx.rt.take_finished(), vec![fx.think], "the new picture's end is the play's");
    // A picture with no motion: a play of it ends at once.
    fx.rt.set_prop(fx.spark, prop::SOURCE, still_png);
    fx.frame(0.1);
    fx.play();
    fx.frame(0.1);
    assert_eq!(fx.rt.take_finished(), vec![fx.think]);
    assert!(!fx.frame(0.1));
}

#[test]
fn code_shows_a_moment_of_a_picture() {
    let mut fx = Fx::new(PAGE);
    fx.rt.set_prop(fx.spark, prop::PICTURE_TIME, Seconds(1.25));
    assert!(near(fx.time(), 1.25));
    fx.rt.clear_prop(fx.spark, PropKey::PictureTime);
    assert_eq!(fx.time(), None);
}

#[test]
fn color_on_an_image_is_its_pictures_current_color() {
    let mut fx = Fx::new("View v { Image spark 40x40, source=\"res://spark.svg\", color=#3366CC80, opacity=0.5 }");
    let (look, tint) = fx.look();
    assert_eq!(look.current_color, Some(Color_Straight_Srgb_4xU8_RGBA([0x33, 0x66, 0xCC, 255])), "the color, opaque");
    assert_eq!(tint, Color_Straight_Srgb_4xU8_RGBA([0x33, 0x66, 0xCC, 0x40]), "the tint holds the color and both fades");
    let mut plain = Fx::new("View v { Image spark 40x40, source=\"res://spark.svg\" }");
    assert_eq!(plain.look().0, PictureLook::AT_REST);
}

/// The build warns of an Image whose picture moves and that no anim
/// plays (G4006): the compile lists the lines it may warn of.
#[test]
fn the_images_no_anim_plays_are_listed_for_the_build() {
    let c = compile("anim think for=spark\nView v {\n    Image spark 40x40, source=\"res://spark.svg\"\n    Image other 40x40, source=\"res://spark.svg\"\n    Image 40x40, source=\"res://spark.svg\"\n}", &|_| None);
    assert!(!gogo_ui::has_errors(&c.diags), "{:#?}", c.diags);
    let listed: Vec<(Option<&str>, u32)> = c.unplayed_pictures.iter().map(|u| (u.node.as_deref(), u.line)).collect();
    assert_eq!(listed, [(Some("other"), 4), (None, 5)], "`spark` has its anim");
}

#[test]
fn what_an_anim_for_a_picture_refuses() {
    let image: &str = "View v { Image spark 40x40, source=\"res://spark.svg\"; Panel box }";
    assert_eq!(codes(&format!("anim think for=box\n{image}")), ["G4005"], "a Panel has no picture");
    assert_eq!(codes(&format!("anim think for=nobody\n{image}")), ["G0060"]);
    assert_eq!(codes(&format!("anim think for=spark {{ box.opacity to=0, duration=1 }}\n{image}")), ["G4005"], "lines of its own");
    assert_eq!(codes(&format!("anim think for=spark, easing=cubic_out\n{image}")), ["G4005"], "the file holds its curves");
    assert_eq!(codes(&format!("anim think for=spark, duration_each=2\n{image}")), ["G4005"]);
    assert_eq!(codes(&format!("anim think for=spark\nanim both {{ play think\n then box.opacity to=0, duration=1 }}\n{image}")), ["G4005"], "a step in a chain");
    assert_eq!(codes(&format!("anim think for=spark, speed=2, repeat=forever\n{image}")), Vec::<String>::new());
}

/// What the page gives the parts of the Image's picture now, as the
/// draw list hands it to a renderer: each word as written, with its
/// value.
fn part_words(fx: &mut Fx) -> Vec<(String, f32)> {
    let resolved = resolve_animated(&fx.page, &mut fx.rt);
    let kept = KeptFrame::fresh(&fx.page, resolved, RectEpx::new(0.0, 0.0, 200.0, 200.0), &FixedAdvance);
    let draws: Vec<Draw> = draw(&fx.page, kept.frame());
    let image_at: usize = draws.iter().position(|d| matches!(d, Draw::Image { .. })).expect("an Image draw");
    let mut given = [gogo_ui::outlines::motion::PartGiven { id: "", word: gogo_ui::outlines::motion::PartWord::Opacity, value: 0.0 }; gogo_ui::MAX_PICTURE_PART_WORDS];
    let read: usize = gogo_ui::picture_parts(&fx.page, &draws, image_at, &mut given).len();
    let mut words: Vec<(String, f32)> = draws.iter().filter_map(|d| if let Draw::PicturePart { lane, value } = d { Some((fx.page.str(*lane).to_string(), *value)) } else { None }).collect();
    assert_eq!(read, words.len(), "a renderer reads each word the draw list holds: {draws:?}");
    words.sort_by(|a, b| a.0.cmp(&b.0));
    words
}

/// A part of an Image's picture is named with dotted words on the
/// Image's line (`part.<id>.<word>`) and after the Image's name in an
/// anim. The value written on the line reaches the picture's drawer
/// from the first frame; an anim moves its word from where the part is
/// at rest, and holds its end.
///
/// Red when a word of a part is read as an unknown property, when an
/// anim's lane on a part never reaches the draw list, or when a size
/// nobody wrote starts from 0 and not from 1.
#[test]
fn a_page_places_a_part_of_an_images_picture() {
    let mut fx = Fx::new("anim think {\n spark.part.rays.rotate from=0, to=360, duration=2\n and spark.part.rays.scale to=2, duration=2\n}\nView v { Panel box { Image spark 40x40, source=\"res://spark.svg\", part.core.opacity=0.5 } }");
    assert_eq!(part_words(&mut fx), [("part.core.opacity".to_string(), 0.5)], "what the line writes, before any play");
    fx.play();
    fx.frame(1.0);
    assert_eq!(part_words(&mut fx), [("part.core.opacity".to_string(), 0.5), ("part.rays.rotate".to_string(), 180.0), ("part.rays.scale".to_string(), 1.5)], "half way: a size nobody wrote starts at 1");
    fx.frame(1.5);
    assert_eq!(part_words(&mut fx), [("part.core.opacity".to_string(), 0.5), ("part.rays.rotate".to_string(), 360.0), ("part.rays.scale".to_string(), 2.0)], "the anim holds its end");
    // The page's own word, moved by an anim: from what the line writes.
    let mut fades = Fx::new("anim think {\n spark.part.core.opacity to=0, duration=1\n}\nView v { Panel box { Image spark 40x40, source=\"res://spark.svg\", part.core.opacity=0.5 } }");
    fades.play();
    fades.frame(0.5);
    assert_eq!(part_words(&mut fades), [("part.core.opacity".to_string(), 0.25)]);
}

/// A part's word on what is no Image, and a word no part takes, are
/// refused with G4007.
#[test]
fn what_a_part_word_refuses() {
    for refused in [
        "View v { Panel box part.core.opacity=0.5 { Image spark 40x40, source=\"res://spark.svg\" } }",
        "View v { Panel box { Image spark 40x40, source=\"res://spark.svg\", part.core.fill=#f00 } }",
        "View v { Panel box { Image spark 40x40, source=\"res://spark.svg\", part.opacity=0.5 } }",
        "anim think {\n box.part.core.opacity to=0, duration=1\n}\nView v { Panel box { Image spark 40x40, source=\"res://spark.svg\" } }",
        "anim think {\n spark.part.core.color to=0, duration=1\n}\nView v { Panel box { Image spark 40x40, source=\"res://spark.svg\" } }",
    ] {
        assert!(codes(refused).contains(&"G4007".to_string()), "{refused}: {:?}", codes(refused));
    }
}

/// The build warns of a part that a page names and that the Image's
/// picture does not have (G4008): the compile lists the parts a page
/// names, each once a picture, with the line that names it first, and
/// the build's words say what the picture has.
///
/// Red when a part named only in a `when` or only in an anim is left
/// out, or when a part the picture has is warned of.
#[test]
fn the_parts_a_page_names_are_listed_for_the_build() {
    let c = compile(
        "anim think {\n    spark.part.rays.rotate to=90, duration=1\n    and spark.part.core.opacity to=0, duration=1\n}\nView v {\n    Image spark 40x40, source=\"res://spark.svg\", part.core.opacity=0.5, part.core.scale=2\n    Button b {\n        when held icon.part.dot.opacity=0.2\n        Image icon 40x40, source=\"res://icon.svg\"\n    }\n}",
        &|_| None,
    );
    assert!(!gogo_ui::has_errors(&c.diags), "{:#?}", c.diags);
    let listed: Vec<(&str, &str, u32)> = c.named_parts.iter().map(|named| (c.images.names[named.picture.index()].as_str(), named.part.as_str(), named.line)).collect();
    assert_eq!(listed, [("res://spark.svg", "core", 6), ("res://spark.svg", "rays", 2), ("res://icon.svg", "dot", 8)]);
    let parts: Vec<String> = vec!["core".to_string(), "rays".to_string()];
    assert_eq!(gogo_ui::compile::no_such_part("spark.svg", "core", Some(&parts)), None);
    assert_eq!(gogo_ui::compile::no_such_part("spark.svg", "ray", Some(&parts)).as_deref(), Some("`part.ray`: `spark.svg` has no element with `id=\"ray\"`, so the page places nothing here — its parts are `core`, `rays`"));
    assert!(gogo_ui::compile::no_such_part("spark.svg", "ray", Some(&[])).is_some_and(|why| why.contains("no element of the file has an `id`")));
    assert!(gogo_ui::compile::no_such_part("photo.png", "ray", None).is_some_and(|why| why.contains("is no SVG")));
}

/// An `id` that is no plain word of gogo goes in quotes after `part.`,
/// as the SVG writes it: on the Image's line, in a `when` and in an
/// anim. The same id with no quotes is one error that shows the quotes.
///
/// Red when an id with `-`, a digit first, a space or a letter outside
/// ASCII cannot be named, when the quoted and the bare spelling of a
/// plain id are two words, or when a bare `part.left-eye` gives errors
/// that do not say what to write.
#[test]
fn an_id_that_is_no_plain_word_goes_in_quotes() {
    let mut fx = Fx::new("anim think {\n spark.part.\"left-eye\".rotate from=0, to=90, duration=1\n and spark.part.\"core\".scale to=2, duration=1\n}\nView v { Panel box { Image spark 40x40, source=\"res://spark.svg\", part.\"1st\".opacity=0.5, part.\"Vector 1\".translate.x=4, part.\"été\".scale.y=2, part.core.scale=1 } }");
    assert_eq!(
        part_words(&mut fx),
        [("part.1st.opacity".to_string(), 0.5), ("part.Vector 1.translate.x".to_string(), 4.0), ("part.core.scale".to_string(), 1.0), ("part.été.scale.y".to_string(), 2.0)],
        "the id as the SVG writes it, with no quotes in the word"
    );
    fx.play();
    fx.frame(1.0);
    let moved: Vec<(String, f32)> = part_words(&mut fx);
    assert!(moved.contains(&("part.left-eye.rotate".to_string(), 90.0)) && moved.contains(&("part.core.scale".to_string(), 2.0)), "`part.\"core\"` and `part.core` are one word: {moved:?}");
    let in_when = compile("View v {\n Button b {\n  when held icon.part.\"left-eye\".opacity=0.2\n  Image icon 40x40, source=\"res://icon.svg\"\n }\n}", &|_| None);
    assert!(!gogo_ui::has_errors(&in_when.diags), "{:#?}", in_when.diags);
    assert_eq!(in_when.named_parts.iter().map(|named| named.part.as_str()).collect::<Vec<&str>>(), ["left-eye"]);
    assert_eq!(gogo_ui::compile::no_such_part("icon.svg", "left-eye", Some(&["right-eye".to_string(), "nose".to_string()])).as_deref(), Some("`part.\"left-eye\"`: `icon.svg` has no element with `id=\"left-eye\"`, so the page places nothing here — its parts are `\"right-eye\"`, `nose`"));

    // With no quotes: one error, which shows them.
    for (bare, quoted) in [("left-eye", "part.\"left-eye\""), ("1st", "part.\"1st\""), ("été", "part.\"été\""), ("a-b-c", "part.\"a-b-c\"")] {
        for src in [format!("View v {{ Image spark 40x40, source=\"res://spark.svg\", part.{bare}.opacity=0.5 }}"), format!("anim a {{\n spark.part.{bare}.opacity to=0, duration=1\n}}\nView v {{ Image spark 40x40, source=\"res://spark.svg\" }}")] {
            let c = compile(&src, &|_| None);
            let errors: Vec<(&str, &str)> = c.diags.iter().map(|d| (d.code.as_str(), d.message.as_str())).collect();
            assert!(errors.len() == 1 && errors[0].0 == "G4007" && errors[0].1.contains(quoted), "{src}: {errors:#?}");
        }
    }
    assert_eq!(codes("View v { Image spark 40x40, source=\"res://spark.svg\", part.\"\".opacity=0.5 }"), ["G4007"], "no id between the quotes");
    assert!(codes("View v { Image spark 40x40, source=\"res://spark.svg\", part.\"left-eye.opacity=0.5 }").contains(&"G4007".to_string()), "quotes that do not close");
}

/// A part's word takes a number. A text, a color, a word or `true` is
/// refused with G4007, on the Image's line and in a `when`, at the line
/// that writes it.
///
/// Red when such a value builds: the part would stay as its file draws
/// it, with no message.
#[test]
fn a_parts_word_takes_a_number() {
    for value in ["\"half\"", "#FF0000", "fill", "true"] {
        let c = compile(&format!("View v {{\n Image spark 40x40, source=\"res://spark.svg\", part.core.opacity={value}\n}}"), &|_| None);
        let errors: Vec<(&str, u32, &str)> = c.diags.iter().map(|d| (d.code.as_str(), d.line, d.message.as_str())).collect();
        assert_eq!(errors, [("G4007", 2, "`part.core.opacity` takes a number: 0 (not seen) to 1")], "{value}");
    }
    let in_when = compile("View v {\n Button b {\n  when held icon.part.\"left-eye\".rotate=\"a bit\"\n  Image icon 40x40, source=\"res://icon.svg\"\n }\n}", &|_| None);
    let errors: Vec<(&str, u32, &str)> = in_when.diags.iter().map(|d| (d.code.as_str(), d.line, d.message.as_str())).collect();
    assert_eq!(errors, [("G4007", 3, "`part.\"left-eye\".rotate` takes a number: degrees")]);
    assert!(in_when.named_parts.is_empty(), "a word that is refused names no part for the build");
    assert_eq!(codes("View v { Image spark 40x40, part.core.scale=0.5 }"), Vec::<String>::new(), "a number, on an Image with no picture written");
}
