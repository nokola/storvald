//! The accent code picks while a page runs (`Runtime::set_accent`): all that says
//! `accent` in the file follows, and gogo's own widgets and marks.

use gogo_ui::layout::{FixedAdvance, RectEpx};
use gogo_ui::runtime::Runtime;
use gogo_ui::{Color_Straight_Srgb_4xU8_RGBA, Draw, KeptFrame, NodeId, Page, PropKey, Value, compile, has_errors};

const VIEW: RectEpx = RectEpx::new(0.0, 0.0, 400.0, 800.0);
const BLUE: Color_Straight_Srgb_4xU8_RGBA = rgb(0x2060FF);
const GREEN: Color_Straight_Srgb_4xU8_RGBA = rgb(0x20C060);

const fn rgb(hex: u32) -> Color_Straight_Srgb_4xU8_RGBA {
    Color_Straight_Srgb_4xU8_RGBA([(hex >> 16) as u8, (hex >> 8) as u8, hex as u8, 0xFF])
}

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

    fn set_accent(&mut self, color: Option<Color_Straight_Srgb_4xU8_RGBA>) {
        self.rt.set_accent(&mut self.page, color);
        self.frame();
    }

    fn color(&self, name: &str, key: PropKey) -> Option<Color_Straight_Srgb_4xU8_RGBA> {
        let node: NodeId = self.page.find(name).unwrap_or_else(|| panic!("no node `{name}`"));
        match self.rt.resolved().prop(&self.page, node, key) {
            Some(Value::VColor(color)) => Some(color),
            _ => None,
        }
    }

    /// Whether any plate or shape of the last frame has the color `color`.
    fn draws_in(&self, color: Color_Straight_Srgb_4xU8_RGBA) -> bool {
        format!("{:?}", self.draws).contains(&format!("{color:?}"))
    }
}

/// Every way a file says the word follows the accent code picks, at the alpha of
/// that use, and goes back to the file's color. Another palette word does not.
///
/// Red when a use of `accent` keeps the color it was built with.
#[test]
fn all_that_says_accent_follows_the_one_code_picks() {
    let src = "theme {\n    accent = #2060FF\n    danger = accent\n}\n$brand = accent\n$tint = alpha(accent, 0.2)\nwidget Dot $color=white { Rectangle dot color=$color, size=10x10 }\nView v { Column c {\n    Rectangle plain color=accent, size=10x10\n    Rectangle faded color=alpha(accent, 0.5), size=10x10\n    Rectangle value color=$brand, size=10x10\n    Rectangle tint color=$tint, size=10x10\n    Rectangle linked color=danger, size=10x10\n    Dot given color=accent\n    Label text text=\"a\", font_color=accent\n    Rectangle blue color=blue, size=10x10\n    Gradient g stops=[accent, white], width=20, height=20\n} }\n";
    let mut fx: Fx = Fx::new(src);
    let shown = |fx: &Fx| ["plain", "faded", "value", "tint", "linked", "given"].map(|name| fx.color(name, PropKey::Color).expect("a color"));
    let of = |color: Color_Straight_Srgb_4xU8_RGBA| [color, color.with_opacity(0.5), color, color.with_opacity(0.2), color, color];
    let other: Option<Color_Straight_Srgb_4xU8_RGBA> = fx.color("blue", PropKey::Color);
    assert_eq!((shown(&fx), fx.color("text", PropKey::FontColor)), (of(BLUE), Some(BLUE)));
    fx.set_accent(Some(GREEN));
    assert_eq!((shown(&fx), fx.color("text", PropKey::FontColor), fx.color("blue", PropKey::Color)), (of(GREEN), Some(GREEN), other));
    assert!(fx.draws_in(GREEN) && !fx.draws_in(BLUE), "the same frame draws it: {:?}", fx.draws);
    fx.set_accent(None);
    assert_eq!(shown(&fx), of(BLUE));
    assert!(fx.draws_in(BLUE) && !fx.draws_in(GREEN));
}

/// The accent code picks shows under each theme variant, over what the file's own
/// `theme dark { accent = … }` says; without one the variant picks again.
#[test]
fn a_picked_accent_shows_under_every_theme_variant() {
    let mut fx: Fx = Fx::new("theme { accent = #2060FF }\ntheme dark { accent = #80A0FF }\nView v { Rectangle r color=accent, size=10x10 }\n");
    let color = |fx: &Fx| fx.color("r", PropKey::Color).expect("a color");
    assert_eq!(color(&fx), BLUE);
    fx.rt.set_theme_variant(&fx.page, "dark");
    fx.frame();
    assert_eq!(color(&fx), rgb(0x80A0FF));
    fx.set_accent(Some(GREEN));
    assert_eq!(color(&fx), GREEN);
    fx.rt.set_theme_variant(&fx.page, "");
    fx.frame();
    assert_eq!(color(&fx), GREEN);
    fx.set_accent(None);
    assert_eq!(color(&fx), BLUE);
}

/// gogo's own widgets and the marks it draws itself follow too, in a page whose
/// file never says the word and in one that changes it.
///
/// Red when a switch or a Check stays blue in a green app.
#[test]
fn gogos_own_controls_follow_the_accent() {
    let controls = "View v { Column c {\n    Check check text=\"a\", selected=true\n    OnOffSwitch switch value=1\n    ProgressBar bar value=0.5, width=100\n} }\n";
    let builtin: Color_Straight_Srgb_4xU8_RGBA = gogo_ui::page::palette_color("accent").expect("gogo's own");
    for (src, before) in [(controls.to_string(), builtin), (format!("theme {{ accent = #2060FF }}\n{controls}"), BLUE)] {
        let mut fx: Fx = Fx::new(&src);
        assert!(fx.draws_in(before) && !fx.draws_in(GREEN));
        fx.set_accent(Some(GREEN));
        assert!(fx.draws_in(GREEN) && !fx.draws_in(before), "all three: {:?}", fx.draws);
        fx.set_accent(None);
        assert!(fx.draws_in(before) && !fx.draws_in(GREEN));
    }
}

/// The words of a sentence, a gradient, and a color on its way to the accent
/// follow too. A gradient's stop with a place keeps the file's color.
#[test]
fn sentences_gradients_and_motions_follow_the_accent() {
    let src = "theme { accent = #2060FF }\nView v { Column c {\n    Label line text=rich\"one [two](b)\" { Run b font_color=accent }\n    Gradient plain stops=[accent, white], width=20, height=20\n    Gradient placed stops=[accent@0.25, white@1], width=20, height=20\n    Button go width=40, height=20, background=white {\n        when selected background=accent\n        transition duration=0.2\n    }\n} }\n";
    let mut fx: Fx = Fx::new(src);
    let stops = |fx: &Fx| -> Vec<Color_Straight_Srgb_4xU8_RGBA> { fx.draws.iter().filter_map(|draw| if let Draw::GradientStop { color, .. } = draw { Some(*color) } else { None }).collect() };
    let word = |fx: &Fx| {
        let rich = fx.rt.rich_of(&fx.page, fx.page.find("line").expect("the Label")).expect("its sentence");
        rich.spans().find(|(bytes, _)| &rich.text()[bytes.clone()] == "two").and_then(|(_, format)| rich.format(format).color)
    };
    let white: Color_Straight_Srgb_4xU8_RGBA = rgb(0xFFFFFF);
    assert_eq!((stops(&fx), word(&fx)), (vec![BLUE, white, BLUE, white], Some(BLUE)));
    fx.set_accent(Some(GREEN));
    assert_eq!((stops(&fx), word(&fx)), (vec![GREEN, white, BLUE, white], Some(GREEN)));

    let go: NodeId = fx.page.find("go").expect("the Button");
    fx.rt.set_state(go, gogo_ui::runtime::SELECTED, true);
    for _ in 0..30 {
        fx.rt.tick(&mut fx.page, 0.016);
        fx.frame();
    }
    assert_eq!(fx.color("go", PropKey::Background), Some(GREEN), "where the motion ends");
}

/// A hot reload keeps the accent code picked.
///
/// Red when a save of the file turns the running app back to the file's color.
#[test]
fn a_reload_keeps_the_picked_accent() {
    let mut fx: Fx = Fx::new("View v { Rectangle r color=accent, size=10x10 }\n");
    fx.set_accent(Some(GREEN));
    let mut fresh: Page = compile("theme { accent = #2060FF }\nView v { Rectangle r color=accent, size=12x10 }\n", &|_| None).page;
    fx.rt = fx.rt.carried_to(&fx.page, &mut fresh).expect("the same boxes");
    fx.page = fresh;
    fx.frame();
    assert_eq!(fx.color("r", PropKey::Color), Some(GREEN));
    fx.set_accent(None);
    assert_eq!(fx.color("r", PropKey::Color), Some(BLUE));
}

/// A file whose accent is see-through shows nothing in it until code picks one,
/// and what holds its place is drawn from then on.
#[test]
fn a_box_in_a_clear_accent_shows_once_one_is_picked() {
    let mut fx: Fx = Fx::new("theme { accent = #2060FF00 }\nView v { Column c { Rectangle r color=accent, size=10x10; Label l text=\"a\", font_color=accent } }\n");
    let is_box_drawn = |fx: &Fx| fx.draws.iter().any(|draw| matches!(draw, Draw::Quad { color, .. } if *color == GREEN));
    let is_text_drawn = |fx: &Fx| fx.draws.iter().any(|draw| matches!(draw, Draw::Text { color, .. } if *color == GREEN));
    fx.set_accent(Some(GREEN));
    assert!(is_box_drawn(&fx) && is_text_drawn(&fx), "{:?}", fx.draws);
    fx.set_accent(None);
    assert!(!fx.draws_in(GREEN));
}

/// The accent written again changes nothing, so a settings page may write it at
/// each show.
#[test]
fn the_same_accent_again_asks_for_no_frame() {
    let mut fx: Fx = Fx::new("View v { Rectangle r color=accent, size=10x10 }\n");
    fx.set_accent(Some(GREEN));
    fx.rt.dirty = false;
    fx.rt.set_accent(&mut fx.page, Some(GREEN));
    assert!(!fx.rt.dirty);
    fx.rt.set_accent(&mut fx.page, Some(BLUE));
    assert!(fx.rt.dirty);
}

/// An alpha on a widget's `$color` counts whatever color the instance gives: the
/// accent, and a word that turns with `dark`.
#[test]
fn a_faded_parameter_keeps_its_alpha() {
    let src = "widget Dot $color=white { Rectangle dot color=alpha($color, 0.25), size=10x10 }\nView v { Column c {\n    Dot a color=accent\n    Dot b color=surface\n    Dot c1 color=#102030\n} }\n";
    let mut fx: Fx = Fx::new(src);
    fx.set_accent(Some(GREEN));
    let alphas = ["a", "b", "c1"].map(|name| fx.color(name, PropKey::Color).expect("a color").0[3]);
    assert_eq!(alphas, [GREEN.with_opacity(0.25).0[3]; 3]);
}
