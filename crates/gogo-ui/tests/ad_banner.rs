//! `AdBanner`: the box an ad banner sits on.
//!
//! Host says how big a banner is for a width (`TextMeasure::
//! ad_banner_size`) and whether the program shows ads
//! (`Runtime::set_shows_ads`). The box is that big, or takes no room.
//! What the file writes inside shows in it; `when ad_loaded` in its
//! block hides that while an ad is there.
use gogo_ui::draw::Draw;
use gogo_ui::layout::{FixedAdvance, RectEpx, TextMeasure};
use gogo_ui::page::{Kind, NodeId};
use gogo_ui::runtime::Runtime;
use gogo_ui::{KeptFrame, Page, compile};
use gogo_ui::{Epx, SizeEpx};

/// Codes of every diagnostic `src` gets.
fn codes(src: &str) -> Vec<String> {
    compile(src, &|_| None).diags.iter().map(|d| d.code.clone()).collect()
}

/// An ad service whose banner is 50 epx tall up to 400 epx of width and
/// 90 above, and whose standard banner is 320 x 50.
struct Banners;

impl TextMeasure for Banners {
    fn measure(&self, text: &str, font_size: Epx, max_width: Option<Epx>, font: Option<&str>) -> SizeEpx {
        FixedAdvance.measure(text, font_size, max_width, font)
    }
    fn ad_banner_size(&self, width: Option<Epx>) -> Option<SizeEpx> {
        Some(match width {
            None => SizeEpx::new(320.0, 50.0),
            Some(width) => SizeEpx { w: width, h: if width > Epx(400.0) { Epx(90.0) } else { Epx(50.0) } },
        })
    }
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

    /// One frame of a window `width` x `height` epx, with `measure` as
    /// the host's answers.
    fn frame_with(&mut self, width: f32, height: f32, measure: &dyn TextMeasure) {
        self.rt.tick(&mut self.page, 0.0);
        self.kept.frame_retained(&mut self.rt, &mut self.page, RectEpx::new(0.0, 0.0, width, height), measure, &mut self.draws, None);
    }

    fn frame(&mut self, width: f32, height: f32) {
        self.frame_with(width, height, &Banners);
    }

    fn id(&self, name: &str) -> NodeId {
        self.page.find(name).unwrap()
    }

    fn rect(&self, name: &str) -> RectEpx {
        self.kept.rects()[self.id(name).index()]
    }

    /// How many plates of this color the frame drew.
    fn plates(&self, rgb: u32) -> usize {
        let color = gogo_ui::Color_Straight_Srgb_4xU8_RGBA::opaque(rgb);
        self.draws.iter().filter(|d| matches!(d, Draw::Quad { color: c, .. } if *c == color)).count()
    }
}

const PAGE: &str = "View v { Column c width=fill, valign=top {
    AdBanner ad width=fill {
        Panel plate width=fill, height=fill, background=#112233FF
        when ad_loaded plate.visibility = gone
    }
    Panel under width=fill, height=20
} }";

/// While the program shows no ads the box takes no room: what is under
/// it sits at the top, and nothing written inside it is drawn.
#[test]
fn the_box_takes_no_room_while_the_program_shows_no_ads() {
    let mut fx = Fx::new(PAGE);
    assert_eq!(fx.page.nodes[fx.id("ad").index()].kind, Kind::AdBanner);
    fx.frame(360.0, 640.0);
    assert_eq!(fx.rect("under").y, Epx(0.0), "no room for the ad: {:?}", fx.rect("ad"));
    assert_eq!(fx.plates(0x112233), 0, "nothing of the box is drawn");

    fx.rt.set_shows_ads(true);
    fx.frame(360.0, 640.0);
    assert_eq!(fx.rect("ad"), RectEpx::new(0.0, 0.0, 360.0, 50.0), "the banner's height for the box's width");
    assert_eq!(fx.rect("under").y, Epx(50.0));
    assert_eq!(fx.rect("plate"), RectEpx::new(0.0, 0.0, 360.0, 50.0), "what is written inside fills the box");
    assert_eq!(fx.plates(0x112233), 1);

    fx.rt.set_shows_ads(false);
    fx.frame(360.0, 640.0);
    assert_eq!(fx.rect("under").y, Epx(0.0), "ads off again: the room is given back");
    assert_eq!(fx.plates(0x112233), 0);
}

/// The height follows the width the box ends up with: a wider window
/// gets the taller banner the ad service names for it.
#[test]
fn the_box_is_as_tall_as_the_banner_for_its_width() {
    let mut fx = Fx::new(PAGE);
    fx.rt.set_shows_ads(true);
    fx.frame(360.0, 640.0);
    assert_eq!(fx.rect("ad").h, Epx(50.0));
    fx.frame(600.0, 640.0);
    assert_eq!(fx.rect("ad"), RectEpx::new(0.0, 0.0, 600.0, 90.0));
    assert_eq!(fx.rect("under").y, Epx(90.0));
}

/// A box with no width written, or `width=hug`, is the standard banner's
/// size; a written width asks for a banner that wide; padding is around
/// the banner.
#[test]
fn a_box_with_no_width_is_the_standard_banner() {
    let mut fx = Fx::new(
        "View v { Layers l width=fill, height=fill {
    AdBanner bare halign=left, valign=top
    AdBanner hugged width=hug, halign=left, valign=bottom
    AdBanner wide width=500, halign=right, valign=top
    AdBanner padded width=fill, padding_top=10, valign=center
    AdBanner inset width=500, padding_left=100, halign=center, valign=bottom
} }",
    );
    fx.rt.set_shows_ads(true);
    fx.frame(800.0, 640.0);
    assert_eq!((fx.rect("bare").w, fx.rect("bare").h), (Epx(320.0), Epx(50.0)));
    assert_eq!((fx.rect("hugged").w, fx.rect("hugged").h), (Epx(320.0), Epx(50.0)));
    assert_eq!((fx.rect("wide").w, fx.rect("wide").h), (Epx(500.0), Epx(90.0)));
    assert_eq!((fx.rect("padded").w, fx.rect("padded").h), (Epx(800.0), Epx(100.0)), "the banner's 90 and the padding's 10");
    assert_eq!((fx.rect("inset").w, fx.rect("inset").h), (Epx(500.0), Epx(50.0)), "500 less 100 of padding: a 400 wide banner, the lower one");
}

/// A host with no ad service answers no size: the box shows, at no
/// height, and nothing breaks.
#[test]
fn a_host_with_no_ad_service_gives_the_box_no_size() {
    let mut fx = Fx::new(PAGE);
    fx.rt.set_shows_ads(true);
    fx.frame_with(360.0, 640.0, &FixedAdvance);
    assert_eq!(fx.rect("ad").h, Epx(0.0));
    assert_eq!(fx.rect("under").y, Epx(0.0));
}

/// `when ad_loaded` in the box's block applies while the host says an ad
/// is loaded in it: the plate the file shows meanwhile goes, the box
/// keeps its room.
#[test]
fn ad_loaded_hides_what_the_file_shows_meanwhile() {
    let mut fx = Fx::new(PAGE);
    fx.rt.set_shows_ads(true);
    fx.frame(360.0, 640.0);
    assert_eq!(fx.plates(0x112233), 1);

    let ad: NodeId = fx.id("ad");
    fx.rt.set_ad_loaded(&fx.page, ad, true);
    fx.frame(360.0, 640.0);
    assert_eq!(fx.plates(0x112233), 0, "the plate is gone under the ad");
    assert_eq!(fx.rect("ad"), RectEpx::new(0.0, 0.0, 360.0, 50.0), "the box keeps the banner's room");
    assert_eq!(fx.rect("under").y, Epx(50.0));

    fx.rt.set_ad_loaded(&fx.page, ad, false);
    fx.frame(360.0, 640.0);
    assert_eq!(fx.plates(0x112233), 1, "the ad failed or went: the plate is back");
}

/// `visibility=space_only` on the box keeps its room and draws nothing
/// of it: for a program that waits before it shows an ad.
#[test]
fn a_box_that_only_holds_its_room_draws_nothing() {
    let mut fx = Fx::new(&PAGE.replace("AdBanner ad width=fill {", "AdBanner ad width=fill, visibility=space_only {"));
    fx.rt.set_shows_ads(true);
    fx.frame(360.0, 640.0);
    assert_eq!(fx.rect("under").y, Epx(50.0), "the room is held");
    assert_eq!(fx.plates(0x112233), 0, "and nothing inside is drawn");
}

/// The ad says the box's height, so no line writes one; `ad_loaded` is
/// the box's own state and no other node's.
#[test]
fn what_the_compiler_refuses() {
    assert_eq!(codes("View v { AdBanner ad width=fill, height=50 }"), vec!["G7022"]);
    assert_eq!(codes("View v { AdBanner ad width=fill, min_height=50 }"), vec!["G7022"]);
    assert_eq!(codes("View v { AdBanner ad 320x50 }"), vec!["G7022"]);
    assert!(codes("View v { AdBanner ad width=fill }").is_empty());
    assert!(!codes("View v { Panel p { Panel plate\n when ad_loaded plate.visibility = gone } }").is_empty(), "`ad_loaded` outside an AdBanner names no state");
}

/// The box is as big as its banner wherever it sits: in a seat that a
/// taller neighbour stretches, in a Row beside a taller box, and alone
/// in a box that would let it fill. What is inside it gets the banner's
/// room and no more.
///
/// Needed because a host shows the banner on the box: a box taller than
/// its banner told the ad service a place taller than the banner.
#[test]
fn the_box_keeps_its_banners_size_in_a_seat_and_beside_a_taller_box() {
    // A seat in a Row is as tall as the Row; its occupant gets all of it.
    let mut in_seat = Fx::new(
        "when screen.landscape { ad.seat = side }\nView v {\n    Row strip halign=left, valign=top, spacing=0 {\n        seat side\n        Rectangle band width=100, height=80, color=#202020FF\n    }\n    AdBanner ad {\n        Rectangle plate color=#404040FF\n    }\n}\n",
    );
    in_seat.rt.set_shows_ads(true);
    in_seat.rt.set_screen(&in_seat.page, gogo_ui::Orientation::Landscape, gogo_ui::ScreenClass::LandscapeSmall);
    in_seat.frame(800.0, 300.0);
    assert_eq!(in_seat.rect("side"), RectEpx::new(0.0, 0.0, 320.0, 80.0), "the seat is as tall as the band beside it");
    assert_eq!(in_seat.rect("ad"), RectEpx::new(0.0, 0.0, 320.0, 50.0), "the box is the standard banner, at the seat's top");
    assert_eq!(in_seat.rect("plate"), RectEpx::new(0.0, 0.0, 320.0, 50.0), "what is inside gets the banner's room");
    // A Row stretches a child with no `valign` to its own height.
    let mut in_row = Fx::new("View v {\n    Row strip halign=left, valign=top, spacing=0 {\n        AdBanner ad\n        Rectangle band width=100, height=80, color=#202020FF\n    }\n}\n");
    in_row.rt.set_shows_ads(true);
    in_row.frame(800.0, 300.0);
    assert_eq!(in_row.rect("ad"), RectEpx::new(0.0, 0.0, 320.0, 50.0));
    assert_eq!(in_row.rect("band"), RectEpx::new(320.0, 0.0, 100.0, 80.0), "the band keeps its place");
    // Alone in a box, with nothing that aligns it: the top, not the whole box.
    let mut alone = Fx::new("View v {\n    AdBanner ad width=fill\n}\n");
    alone.rt.set_shows_ads(true);
    alone.frame(360.0, 600.0);
    assert_eq!(alone.rect("ad"), RectEpx::new(0.0, 0.0, 360.0, 50.0));
    // A Column stretches a child with no `halign` to its own width: with
    // no width written the box stays the standard banner.
    let mut in_column = Fx::new("View v {
    Column strip width=fill, valign=top {
        AdBanner ad
    }
}
");
    in_column.rt.set_shows_ads(true);
    in_column.frame(800.0, 300.0);
    assert_eq!(in_column.rect("ad"), RectEpx::new(0.0, 0.0, 320.0, 50.0));
}
