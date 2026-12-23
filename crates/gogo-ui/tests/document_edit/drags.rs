//! A drag of the mouse in a text that is typed in: where a box puts its
//! carets, and a text that changes while the button is down
//! (docs/todo-richtext.md, RT34 and RT35).

use super::*;

/// `x` across row `row`, which is 25 epx high.
fn at(row: usize, x: f32) -> PointEpx {
    PointEpx::new(x, 25.0 * row as f32 + 12.0)
}

/// The carets of a box in `text`, pressed at one row and `x`, with the mouse at
/// another.
fn boxed(text: &str, mods: Mods, from: (usize, f32), to: (usize, f32)) -> Vec<(i32, i32)> {
    let mut fx: Fx = Fx::new(text);
    fx.mouse(Phase::Down, at(from.0, from.1), 1.0, if mods == ALT_SHIFT { Mods::NONE } else { mods });
    if mods == ALT_SHIFT {
        // From the caret on: Shift goes on from it.
        fx.mouse(Phase::Up, at(from.0, from.1), 0.1, Mods::NONE);
        fx.mouse(Phase::Down, at(from.0, from.1), 1.0, mods);
    }
    fx.mouse(Phase::Move, at(to.0, to.1), 0.1, mods);
    fx.caret_cells()
}

/// A box straight down has its carets under each other wherever in a letter
/// the mouse is, and though the hand moves two points.
///
/// Red when carets jump to the rows' ends.
#[test]
fn a_box_straight_down_is_a_column() {
    let text: String = "abcdefghijklmnopqrst\n".repeat(3);
    for mods in [ALT, ALT_SHIFT] {
        for press in 44..66 {
            for moved in -2..=2 {
                let (press, end): (f32, f32) = (press as f32, (press + moved) as f32);
                let cells: Vec<(i32, i32)> = boxed(&text, mods, (0, press), (2, end));
                assert_eq!(cells.iter().map(|cell| cell.0).collect::<Vec<i32>>(), [0, 1, 2], "{mods:?} from {press} to {end}");
                assert!(cells.iter().all(|cell| cell.1 == cells[0].1), "{mods:?} from {press} to {end}: {cells:?}");
                assert!((cells[0].1 as f32 * 11.0 - end).abs() <= 6.0, "{mods:?} from {press} to {end}: {cells:?}");
            }
        }
    }
}

/// A row that ends before the box has no caret, and one that ends at the box's
/// edge has: a column of words as long as each other is boxed to their ends.
/// Straight down each row has a caret, in a short one at its end.
///
/// Red when a letter typed in a box goes into rows beside it, or a row as wide
/// as the others is left out.
#[test]
fn a_box_leaves_out_the_rows_that_end_before_it() {
    let text: &str = "abcdefghij\nab\n\tefghij\nabcdefghij";
    for mods in [ALT, ALT_SHIFT] {
        assert_eq!(boxed(text, mods, (0, 57.0), (3, 80.0)), [(0, 7), (2, 7), (3, 7)], "{mods:?}, over letters");
        assert_eq!(boxed(text, mods, (3, 80.0), (0, 57.0)), [(0, 5), (2, 5), (3, 5)], "{mods:?}, up and to the left");
        assert_eq!(boxed(text, mods, (0, 57.0), (3, 58.0)), [(0, 5), (1, 2), (2, 5), (3, 5)], "{mods:?}, straight down");
    }
    for past in [-3.0, 0.0, 3.0] {
        assert_eq!(boxed("abc\nabc\nabc", ALT, (0, 11.0), (2, 33.0 + past)), [(0, 3), (1, 3), (2, 3)], "to the rows' ends, {past} past them");
        assert_eq!(boxed("abcdefgh\nabc\nabcdefgh", ALT, (0, 33.0 + past), (2, 55.0)), [(0, 5), (1, 3), (2, 5)], "from the short row's end, {past} past it");
    }
    assert_eq!(boxed("abcdefgh\nabc\nabcdefgh", ALT, (0, 41.0), (2, 55.0)), [(0, 5), (2, 5)], "from nearer to the next letter");
}

/// An edit while the mouse is down, by a key, undo or code, ends the drag: the
/// carets stay where the edit left them until the next press, however the mouse
/// goes on.
///
/// Red when the program stops because the drag starts from a place that is gone,
/// or a hand that shakes after Backspace selects letters, which the next key
/// deletes.
#[test]
fn an_edit_ends_the_drag() {
    type Edit = fn(&mut Fx);
    let edits: [(&str, Edit); 6] = [
        ("Backspace", |fx| fx.key(Key::Backspace, Mods::NONE)),
        ("a letter", |fx| fx.key(Key::Char('漢'), Mods::NONE)),
        ("undo", |fx| {
            fx.key(Key::Char('x'), Mods::NONE);
            fx.key(Key::Char('z'), Mods::CTRL);
        }),
        ("paste", |fx| fx.paste("")),
        ("code edits the text", |fx| {
            let doc: NodeId = fx.doc();
            fx.rt.edit_text(&fx.page, doc, [(SourceByte(0)..SourceByte(5), "")]).expect("a place of the text");
            fx.frame();
        }),
        ("code shows another text", |fx| {
            let doc: NodeId = fx.doc();
            fx.rt.set_text(&mut fx.page, doc, "a");
            fx.frame();
        }),
    ];
    for mods in [Mods::NONE, Mods::SHIFT, ALT, ALT_SHIFT, CTRL_ALT] {
        for (name, edit) in edits {
            let mut fx: Fx = Fx::new("abc\nab");
            fx.click(1, 2, Mods::NONE);
            fx.mouse(Phase::Down, Fx::point(1, 2), 1.0, mods);
            fx.mouse(Phase::Move, Fx::point(0, 1), 0.1, mods);
            edit(&mut fx);
            let left: (Vec<(i32, i32)>, usize) = (fx.caret_cells(), fx.marks().len());
            for letter in [3, 0, 2] {
                fx.mouse(Phase::Move, Fx::point(letter % 2, letter), 0.1, mods);
                assert_eq!((fx.caret_cells(), fx.marks().len()), left, "{name}, {mods:?}");
            }
            fx.mouse(Phase::Up, Fx::point(0, 1), 0.1, mods);
            fx.drag((0, 0), (0, 1), Mods::NONE);
            assert_eq!((fx.caret_cells(), fx.marks().len()), (vec![(0, 1)], usize::from(!fx.source().is_empty())), "{name}, {mods:?}: the next press drags again");
        }
    }
}

/// A place that code selects shows its caret though the text becomes another
/// one before the next frame, and one inside a letter shows at that letter's
/// start.
///
/// Red when the program stops at that frame.
#[test]
fn a_place_code_selects_may_be_gone_at_the_next_frame() {
    for wraps in [false, true] {
        let new = || -> (Fx, NodeId) {
            let fx: Fx = if wraps { Fx::folded_at("a漢字 b\nabc", 9) } else { Fx::at("a漢字 b\nabc", 9) };
            let doc: NodeId = fx.doc();
            (fx, doc)
        };
        let (mut fx, doc) = new();
        fx.rt.select_places(doc, SourceByte(2)..SourceByte(2));
        fx.frame();
        assert_eq!(fx.caret_cells(), [(0, 1)], "wrap={wraps}: before the letter");

        let (mut fx, doc) = new();
        fx.rt.select_places(doc, SourceByte(1)..SourceByte(1));
        fx.rt.set_text(&mut fx.page, doc, "漢");
        fx.frame();
        assert_eq!(fx.lines(), ["漢"], "wrap={wraps}");

        let (mut fx, doc) = new();
        fx.rt.select_places(doc, SourceByte(4)..SourceByte(4));
        fx.rt.edit_text(&fx.page, doc, [(SourceByte(0)..SourceByte(1), "é")]).expect("a place of the text");
        fx.frame();
        assert_eq!(fx.caret_cells(), [(0, 1)], "wrap={wraps}: byte 4 is inside the second letter now");
    }
}

/// The mouse, keys and code in any order: each frame shows its carets at letters
/// of the text there is.
///
/// Red when an order of them stops the program.
#[test]
fn the_mouse_the_keys_and_code_in_any_order() {
    let mut random: u64 = 0x9E37_79B9_7F4A_7C15;
    let mut below = |end: usize| -> usize {
        random = random.wrapping_mul(6_364_136_223_846_793_005).wrapping_add(1_442_695_040_888_963_407);
        (random >> 33) as usize % end
    };
    for run in 0..400 {
        let text: &str = ["abc\nab", "alpha beta\n漢字 x\n\n🙂end\nlast", "one\ttwo\nthree four five six seven eight nine ten eleven twelve\nx"][below(3)];
        let mut fx: Fx = if below(2) == 0 { Fx::at(text, 0) } else { Fx::folded_at(text, 0) };
        let doc: NodeId = fx.doc();
        let mut steps: Vec<String> = vec![format!("run {run}, {text:?}")];
        let mut held: Option<Mods> = None;
        for _ in 0..14 {
            let (what, point): (usize, PointEpx) = (below(12), PointEpx::new(below(200) as f32, below(130) as f32));
            steps.push(format!("{what} at {}, {}, {held:?}", point.x.0, point.y.0));
            let place: SourceByte = SourceByte(fx.source().floor_char_boundary(below(fx.source().len() + 1)));
            match (what, held) {
                (0..=2, None) => {
                    let mods: Mods = [Mods::NONE, Mods::SHIFT, ALT, ALT_SHIFT, CTRL_ALT][below(5)];
                    fx.mouse(Phase::Down, point, [1.0, 0.1][below(2)], mods);
                    held = Some(mods);
                }
                (0..=5, Some(mods)) => fx.mouse(Phase::Move, point, 0.05, mods),
                (6, Some(mods)) => {
                    fx.mouse(Phase::Up, point, 0.05, mods);
                    held = None;
                }
                (7, _) => fx.key(Key::Backspace, Mods::NONE),
                (8, _) => fx.key([Key::Char('漢'), Key::Enter, Key::Delete, Key::Tab][below(4)], Mods::NONE),
                (9, _) => fx.key(Key::Char(['z', 'y', 'a'][below(3)]), Mods::CTRL),
                (10, _) => fx.rt.edit_text(&fx.page, doc, [(SourceByte(0)..place, "é")]).unwrap_or_else(|error| panic!("{error:?}: {steps:?}")),
                (11, _) => {
                    fx.rt.select_places(doc, place..place);
                    if below(2) == 0 {
                        fx.rt.set_text(&mut fx.page, doc, ["", "a", "漢\nb"][below(3)]);
                    }
                }
                _ => fx.frame(),
            }
            if below(2) == 0 {
                fx.frame();
                let rows: i32 = fx.lines().len() as i32;
                assert!(fx.caret_cells().iter().all(|cell| (-1..=rows).contains(&cell.0)), "{:?} of {rows} rows: {steps:?}", fx.caret_cells());
            }
        }
    }
}
