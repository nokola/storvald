//! Two language additions of 2026-09-06 (user): `text_fit=stretch` /
//! `text_flip=` on a Label (one glyph pulled over the box — the text
//! page's speech bubbles), and the 3D turnstile: a `tap_pulse` turns the
//! node about its left edge and the draw walk wraps it in a `TurnPush`
//! with the WP7 camera (`swing_focal`); an anim turns a node about its
//! pivot with `rotate.y` and `rotate.x`.
use gogo_ui::draw::{Draw, draw, swing_focal};
use gogo_ui::KeptFrame;
use gogo_ui::layout::{FixedAdvance, RectEpx};
use gogo_ui::page::NO_STR;
use gogo_ui::runtime::{Runtime, resolve, TAP_PULSE_ANGLE_DEG, TAP_PULSE_BACK_SEC, TAP_PULSE_OUT_SEC};
use gogo_ui::{Finish, Page, compile, has_errors};
use gogo_ui::Epx;

fn ok(src: &str) -> Page {
    let c = compile(src, &|_| None);
    assert!(!has_errors(&c.diags), "{:#?}", c.diags);
    c.page
}

fn messages(src: &str) -> String {
    compile(src, &|_| None).diags.iter().map(|d| format!("{} {}\n", d.code, d.message)).collect()
}

fn draws(page: &Page, rt: &Runtime) -> (Vec<Draw>, Vec<RectEpx>) {
    let f = KeptFrame::fresh(page, resolve(page, rt), RectEpx::new(0.0, 0.0, 400.0, 300.0), &FixedAdvance);
    let rects = f.rects();
    (draw(page, f.frame()), rects.to_vec())
}

/// A stretched Label draws ONE `TextStretch` over its rect, the flip
/// as spelled, and no ordinary text.
#[test]
fn a_stretched_label_draws_one_glyph_over_its_box() {
    let page = ok("View v { Label bubble text=\"0\", font=\"bubbles\", text_fit=stretch, text_flip=horizontal, width=200, height=100, font_color=#FF0000FF }");
    let rt = Runtime::new(&page);
    let (d, rects) = draws(&page, &rt);
    let b = page.find("bubble").unwrap();
    let stretched: Vec<&Draw> = d.iter().filter(|x| matches!(x, Draw::TextStretch { .. })).collect();
    assert_eq!(stretched.len(), 1, "{d:?}");
    let Draw::TextStretch { rect, text, font, flip, color, .. } = stretched[0] else { unreachable!() };
    assert_eq!(*rect, rects[b]);
    assert_eq!(page.str(*text), "0");
    assert_eq!(page.str(*font), "bubbles");
    assert_eq!(*flip, (true, false));
    assert_eq!(color.0, [255, 0, 0, 255]);
    assert!(!d.iter().any(|x| matches!(x, Draw::Text { .. })), "stretched text is not also drawn as text");
    // No clip, though the Label has a written size: the glyph fills the
    // rect, and a clip would cut a turned bubble along its unturned rect.
    assert!(!d.iter().any(|x| matches!(x, Draw::ClipPush(_))), "a stretched Label does not clip: {d:?}");
    let page_plain = ok("View v { Label l text=\"0\", width=200, height=100 }");
    let (d_plain, _) = draws(&page_plain, &Runtime::new(&page_plain));
    assert!(d_plain.iter().any(|x| matches!(x, Draw::ClipPush(_))), "a Label of plain text with a written size still clips: {d_plain:?}");

    // `text_flip=` alone (fit unset) changes nothing: text stays text.
    let page = ok("View v { Label l text=\"0\", text_flip=both, width=200, height=100 }");
    let rt = Runtime::new(&page);
    let (d, _) = draws(&page, &rt);
    assert!(d.iter().any(|x| matches!(x, Draw::Text { .. })) && !d.iter().any(|x| matches!(x, Draw::TextStretch { .. })));
    // The four flip words.
    for (word, want) in [("none", (false, false)), ("vertical", (false, true)), ("both", (true, true))] {
        let page = ok(&format!("View v {{ Label l text=\"0\", text_fit=stretch, text_flip={word}, width=10, height=10 }}"));
        let rt = Runtime::new(&page);
        let (d, _) = draws(&page, &rt);
        let Some(Draw::TextStretch { flip, font, .. }) = d.iter().find(|x| matches!(x, Draw::TextStretch { .. })) else { panic!("{d:?}") };
        assert_eq!(*flip, want, "{word}");
        assert_eq!(*font, NO_STR, "no font named: the default face");
    }
}

/// The words are closed sets, and a Label's alone.
#[test]
fn text_fit_words_are_closed_and_label_only() {
    let m = messages("View v { Label l text=\"0\", text_fit=squash }");
    assert!(m.contains("G0057") && m.contains("none/stretch"), "{m}");
    let m = messages("View v { Label l text=\"0\", text_fit=stretch, text_flip=sideways }");
    assert!(m.contains("G0057") && m.contains("horizontal/vertical/both"), "{m}");
    let m = messages("View v { Panel p text_fit=stretch }");
    assert!(m.contains("stretches a Label's one glyph"), "{m}");
    let m = messages("View v { Button b text=\"0\", text_flip=both }");
    assert!(m.contains("stretches a Label's one glyph"), "{m}");
}

/// A completed tap's turnstile is a `SwingPush` about the node's left
/// edge with the WP7 camera on its center, wrapping the node's own
/// draws, gone once the swing settles.
#[test]
fn a_tap_pulse_swings_the_box_in_3d() {
    let page = ok("View v { Button b tap_pulse=true, width=200, height=50, margin_left=20, margin_top=30, halign=left, valign=top, background=#FF0000FF }");
    let mut page = page;
    let mut rt = Runtime::new(&page);
    let b = page.find("b").unwrap();
    let (d, rects) = draws(&page, &rt);
    assert!(!d.iter().any(|x| matches!(x, Draw::TurnPush { .. })), "flat at rest");
    rt.tap_pulse(b);
    rt.tick(&mut page, TAP_PULSE_OUT_SEC);
    let (d, _) = draws(&page, &rt);
    let r = rects[b];
    let push = d.iter().position(|x| matches!(x, Draw::TurnPush { .. })).expect("a TurnPush");
    let pop = d.iter().position(|x| matches!(x, Draw::TurnPop)).expect("a TurnPop");
    let Draw::TurnPush { rotate_x, rotate_y: angle, hinge_x: pivot_x, eye_x: cx, eye_y: cy, focal, is_clip_turned, .. } = d[push] else { unreachable!() };
    assert!(rotate_x == 0.0 && !is_clip_turned, "about the vertical line alone, and no clip turns with it");
    assert!((angle - TAP_PULSE_ANGLE_DEG).abs() < 1e-3, "{angle}");
    assert_eq!((pivot_x, cx, cy), (r.x, r.x + r.w / 2.0, r.y + r.h / 2.0), "hinge on the left edge, camera on the center");
    assert!((focal - swing_focal(r.h)).abs() < Epx(1e-4));
    // Silverlight's camera: half the height over tan(28.5°).
    assert!((swing_focal(Epx(50.0)) - Epx(25.0 / (28.5f32).to_radians().tan())).abs() < Epx(1e-3));
    assert!(push < pop, "the push wraps the node's draws");
    assert!(d[push + 1..pop].iter().any(|x| matches!(x, Draw::Quad { color, .. } if color.0 == [255, 0, 0, 255])), "the plate is inside the swing: {d:?}");
    rt.tick(&mut page, TAP_PULSE_BACK_SEC + 0.01);
    let (d, _) = draws(&page, &rt);
    assert!(!d.iter().any(|x| matches!(x, Draw::TurnPush { .. })), "settled flat: no push");
}

/// An anim turns a box in 3D about its pivot: `rotate.y` about the
/// vertical line through it, `rotate.x` about the horizontal one. The
/// camera is in front of the box's center, as far as its longer side
/// asks.
///
/// Red when the hinge is not the box's `pivot=`, or `rotate.x` is lost.
#[test]
fn an_anim_turns_a_box_about_its_pivot() {
    let src = "anim turn {\n box.rotate.y from=0, to=90, duration=1, easing=linear\n and box.rotate.x from=0, to=40, duration=1, easing=linear\n}\nView v { Rectangle box width=200, height=100, pivot=0x0.5, halign=left, valign=top, color=#FFFFFFFF }\n";
    let mut page = ok(src);
    let mut rt = Runtime::new(&page);
    let turn = page.intern_lookup("turn");
    rt.play_id(&page, turn, Finish::Nothing);
    rt.tick(&mut page, 0.5);
    let (d, rects) = draws(&page, &rt);
    let r = rects[page.find("box").unwrap()];
    let Some(Draw::TurnPush { rotate_x, rotate_y, hinge_x, hinge_y, eye_x, eye_y, focal, is_clip_turned }) = d.iter().find(|x| matches!(x, Draw::TurnPush { .. })).copied() else { panic!("no turn: {d:?}") };
    assert!((rotate_y - 45.0).abs() < 1e-3 && (rotate_x - 20.0).abs() < 1e-3, "{rotate_y} {rotate_x}");
    assert_eq!((hinge_x, hinge_y), (r.x, r.y + r.h / 2.0), "the hinge is the box's pivot, the middle of its left edge");
    assert_eq!((eye_x, eye_y), (r.x + r.w / 2.0, r.y + r.h / 2.0), "the camera is in front of the box's center");
    assert!((focal - swing_focal(r.w)).abs() < Epx(1e-3) && !is_clip_turned, "by its longer side: {focal:?}");
}

/// `swing` is no word of an anim any more: the line says what to write.
#[test]
fn swing_names_rotate_y_as_what_to_write() {
    let c = gogo_ui::compile("anim turn {\n box.swing from=0, to=90, duration=1\n}\nView v { Rectangle box width=100, height=100 }\n", &|_| None);
    assert!(c.diags.iter().any(|d| d.code == "G0063" && d.message.contains("`rotate.y`") && d.message.contains("pivot=0x0.5")), "{:#?}", c.diags);
}
