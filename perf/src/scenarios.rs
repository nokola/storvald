//! What is measured: one function a scenario. Each sets the program up,
//! then runs one step inside `counted`.
//!
//! One scenario a process (`storvald-perf run <name>`): what an earlier
//! scenario left warm would change the next one's counts.

use turbodot::Program;
use turbodot::gogo::syntax::LineState;
use turbodot::gogo::{self, Key, Mods, NodeId, Phase, RectEpx, SourceByte, Syntax};

use crate::AppState;
use crate::counts::{Counts, counted};
use crate::pages::{CodePage, ControlsPage, DockPage, FieldPage, FirstPage, ListPage, PanesPage, megabyte_of_code, quarters_of_code};
use crate::ui::{self, code_page, controls_page, dock_page, field_page, first_page, list_page, panes_page};
use turbodot::gogo::{Epx, PointEpx, SizeEpx};

/// One measured step of the program.
pub struct Scenario {
    /// Its name in every row and file.
    pub name: &'static str,
    /// What is counted, as the results page says it.
    pub what: &'static str,
    /// Sets up, runs the counted part, returns its counts.
    pub run: fn() -> Counts,
}

/// Every scenario, in the order the results page lists them.
pub const SCENARIOS: &[Scenario] = &[
    Scenario { name: "compile_controls_page", what: "gogo compiles the controls page's file", run: compile_controls_page },
    Scenario { name: "start_program", what: "program is made and runs its first frame", run: start_program },
    Scenario { name: "open_controls_page", what: "tap that opens the controls page: page is made", run: open_controls_page },
    Scenario { name: "first_frame_of_controls_page", what: "first frame of the controls page: its first layout", run: first_frame_of_controls_page },
    Scenario { name: "open_list_page", what: "tap that opens the list page: page and its 100 rows are made", run: open_list_page },
    Scenario { name: "first_frame_of_list_page", what: "first frame of the list page: its first layout", run: first_frame_of_list_page },
    Scenario { name: "open_list_page_again", what: "same tap, at page's second open", run: open_list_page_again },
    Scenario { name: "first_frame_of_list_page_again", what: "first frame of the list page at its second open", run: first_frame_of_list_page_again },
    Scenario { name: "draw_list_of_list_page", what: "draw list of the list page, walked whole", run: draw_list_of_list_page },
    Scenario { name: "still_frame", what: "frame of the controls page while nothing changes", run: still_frame },
    Scenario { name: "mouse_move", what: "mouse moves onto another row of the controls page, and the frame after", run: mouse_move },
    Scenario { name: "scroll_step", what: "finger pans the list one step, and the frame after", run: scroll_step },
    Scenario { name: "slider_drag_step", what: "finger drags a slider one step, and the frame after", run: slider_drag_step },
    Scenario { name: "splitter_drag_step", what: "mouse drags the bar between 100 rows and a text one step, and the frame after", run: splitter_drag_step },
    Scenario { name: "dock_bar_step", what: "mouse drags the bar between a Dock's 100 rows and its open texts one step, and the frame after", run: dock_bar_step },
    Scenario { name: "dock_drag_step", what: "mouse drags a pane's tab one step over another group: the tint moves, and the frame after", run: dock_drag_step },
    Scenario { name: "dock_drop", what: "pane is dropped in another group of a Dock, and the frame after", run: dock_drop },
    Scenario { name: "text_change", what: "code writes a new text to one label, and the frame after", run: text_change },
    Scenario { name: "open_code_page", what: "page opens a megabyte of code to type in: it is read and colored, and its first frame", run: open_code_page },
    Scenario { name: "letter_typed", what: "letter is typed into the middle of that code, and the frame after", run: letter_typed },
    Scenario { name: "line_typed", what: "Enter is pressed there, and the frame after", run: line_typed },
    Scenario { name: "long_line_letter_typed", what: "letter is typed into the middle of a megabyte of JSON that is one line, and the frame after", run: long_line_letter_typed },
    Scenario { name: "many_carets_down", what: "Down with a caret at each of 28,000 places of that line, and the frame after", run: many_carets_down },
    Scenario { name: "field_letter_typed", what: "letter is typed into a field of 2 KB in many lines, and the frame after", run: field_letter_typed },
    Scenario { name: "color_code", what: "a megabyte of code gets its words' colors, a quarter each of Rust, C#, JSON and Markdown", run: color_code },
    Scenario { name: "slide_frame", what: "frame while the controls page slides in", run: slide_frame },
    Scenario { name: "leave_and_come_back", what: "controls page leaves and first page comes back, to the end of both anims", run: leave_and_come_back },
];

/// Scenario of that name, if there is one.
pub fn find(name: &str) -> Option<&'static Scenario> {
    SCENARIOS.iter().find(|scenario| scenario.name == name)
}

/// Size pages are laid out for, in epx: a phone held upright.
const SIZE_EPX: SizeEpx = SizeEpx::new(480.0, 800.0);
const FRAME_SECONDS: f32 = 0.016;

const FIRST: first_page::Names = first_page::NAMES;
const CONTROLS: controls_page::Names = controls_page::NAMES;
const LIST: list_page::Names = list_page::NAMES;
const PANES: panes_page::Names = panes_page::NAMES;
const DOCK: dock_page::Names = dock_page::NAMES;
const CODE: code_page::Names = code_page::NAMES;
const FIELD: field_page::Names = field_page::NAMES;

/// One frame, 16 ms after the last.
fn frame(program: &mut Program<AppState>) {
    program.frame(SIZE_EPX, FRAME_SECONDS);
}

/// Frames until no page is on its way in or out, and one more.
fn let_the_slides_end(program: &mut Program<AppState>) {
    for _ in 0..120 {
        frame(program);
        if !program.is_page_arriving_or_leaving() {
            frame(program);
            return;
        }
    }
    panic!("a page is still on its way after two seconds");
}

/// Program on its first page, after three frames.
fn started() -> Program<AppState> {
    let mut program: Program<AppState> = Program::new(&ui::BUILT, AppState::default(), FirstPage).expect("the pages can be shown");
    for _ in 0..3 {
        frame(&mut program);
    }
    program
}

/// Taps `button` of the first page and waits for the page it opens.
fn open(program: &mut Program<AppState>, button: NodeId, t: f64) {
    program.tap(button, t);
    let_the_slides_end(program);
}

/// Goes back and waits for the page under to be in place.
fn close(program: &mut Program<AppState>) {
    assert!(program.back(), "a page is open over the first page");
    let_the_slides_end(program);
}

fn compile_controls_page() -> Counts {
    let files = |name: &str| -> Option<String> {
        match name {
            "look.gogo" => Some(include_str!("../ui/look.gogo").to_string()),
            "sliding_page.gogo" => Some(include_str!("../ui/sliding_page.gogo").to_string()),
            _ => None,
        }
    };
    let mut node_count: usize = 0;
    let counts: Counts = counted(|| {
        let compiled = gogo::compile(include_str!("../ui/controls_page.gogo"), &files);
        assert!(!gogo::has_errors(&compiled.diags), "{:?}", compiled.diags);
        node_count = compiled.page.nodes.len();
    });
    assert!(node_count > 100, "the controls page is a page of many nodes: {node_count}");
    counts
}

fn start_program() -> Counts {
    let mut program: Option<Program<AppState>> = None;
    let counts: Counts = counted(|| {
        let mut made: Program<AppState> = Program::new(&ui::BUILT, AppState::default(), FirstPage).expect("the pages can be shown");
        frame(&mut made);
        program = Some(made);
    });
    assert_eq!(program.expect("made above").depth(), 1);
    counts
}

fn open_controls_page() -> Counts {
    let mut program: Program<AppState> = started();
    let counts: Counts = counted(|| program.tap(FIRST.open_controls, 1.0));
    assert!(program.page::<ControlsPage>().is_some(), "the tap opened the controls page");
    counts
}

fn first_frame_of_controls_page() -> Counts {
    let mut program: Program<AppState> = started();
    program.tap(FIRST.open_controls, 1.0);
    let counts: Counts = counted(|| frame(&mut program));
    assert!(counts.nodes_placed > 100, "the first frame lays the page out: {counts:?}");
    counts
}

fn open_list_page() -> Counts {
    let mut program: Program<AppState> = started();
    let counts: Counts = counted(|| program.tap(FIRST.open_list, 1.0));
    assert!(program.page::<ListPage>().is_some(), "the tap opened the list page");
    counts
}

fn first_frame_of_list_page() -> Counts {
    let mut program: Program<AppState> = started();
    program.tap(FIRST.open_list, 1.0);
    let counts: Counts = counted(|| frame(&mut program));
    assert!(counts.nodes_placed > 300, "the first frame lays the page and its rows out: {counts:?}");
    counts
}

fn open_list_page_again() -> Counts {
    let mut program: Program<AppState> = started();
    open(&mut program, FIRST.open_list, 1.0);
    close(&mut program);
    let counts: Counts = counted(|| program.tap(FIRST.open_list, 2.0));
    assert!(program.page::<ListPage>().is_some(), "the tap opened the list page");
    counts
}

fn first_frame_of_list_page_again() -> Counts {
    let mut program: Program<AppState> = started();
    open(&mut program, FIRST.open_list, 1.0);
    close(&mut program);
    program.tap(FIRST.open_list, 2.0);
    let counts: Counts = counted(|| frame(&mut program));
    assert!(counts.nodes_placed > 300, "the first frame lays the page and its rows out: {counts:?}");
    counts
}

fn draw_list_of_list_page() -> Counts {
    let mut program: Program<AppState> = started();
    open(&mut program, FIRST.open_list, 1.0);
    let mut command_count: usize = 0;
    let counts: Counts = counted(|| command_count = gogo::draw(&program.ui().page, program.ui().kept.frame()).len());
    assert!(command_count > 50, "the walk gives the page's draw commands: {command_count}");
    counts
}

fn still_frame() -> Counts {
    let mut program: Program<AppState> = started();
    open(&mut program, FIRST.open_controls, 1.0);
    counted(|| frame(&mut program))
}

fn mouse_move() -> Counts {
    /// From one row of the controls page to the next, in epx.
    const ROW_STEP_EPX: Epx = Epx(52.0);
    let mut program: Program<AppState> = started();
    open(&mut program, FIRST.open_controls, 1.0);
    let slider: RectEpx = program.ui().layout().expect("laid out").rect(CONTROLS.first_slider);
    let at: PointEpx = slider.center();
    // Two moves ahead of the counted one: first ones make gogo's list of
    // state changes long enough, once.
    for row in 0..2 {
        assert!(program.hover(PointEpx { x: at.x, y: at.y + ROW_STEP_EPX * row as f32 }), "the mouse is over the page");
        frame(&mut program);
        frame(&mut program);
    }
    counted(|| {
        program.hover(PointEpx { x: at.x, y: at.y + ROW_STEP_EPX * 2.0 });
        frame(&mut program);
    })
}

fn scroll_step() -> Counts {
    /// How far the finger moves each step, in epx.
    const PAN_STEP_EPX: Epx = Epx(12.0);
    let mut program: Program<AppState> = started();
    open(&mut program, FIRST.open_list, 1.0);
    let list: RectEpx = program.ui().layout().expect("laid out").rect(LIST.row_list);
    let (x, bottom): (Epx, Epx) = (list.x + list.w / 2.0, list.y + list.h - Epx(40.0));
    let mut t: f64 = 3.0;
    program.touch(Phase::Down, PointEpx { x, y: bottom }, t);
    let mut step = |program: &mut Program<AppState>, index: u32| {
        t += FRAME_SECONDS as f64;
        program.touch(Phase::Move, PointEpx { x, y: bottom - PAN_STEP_EPX * index as f32 }, t);
        frame(program);
    };
    for index in 1..=5 {
        step(&mut program, index);
    }
    let before: Epx = program.ui().scroll_of(LIST.row_list).y;
    let counts: Counts = counted(|| step(&mut program, 6));
    let after: Epx = program.ui().scroll_of(LIST.row_list).y;
    assert!(after > before, "the counted step moved the rows: {before} to {after}");
    counts
}

fn slider_drag_step() -> Counts {
    /// How far the finger moves each step, in epx.
    const DRAG_STEP_EPX: Epx = Epx(8.0);
    let mut program: Program<AppState> = started();
    open(&mut program, FIRST.open_controls, 1.0);
    let slider: RectEpx = program.ui().layout().expect("laid out").rect(CONTROLS.first_slider);
    let (left, y): (Epx, Epx) = (slider.x + Epx(20.0), slider.y + slider.h / 2.0);
    let mut t: f64 = 3.0;
    program.touch(Phase::Down, PointEpx { x: left, y }, t);
    let mut step = |program: &mut Program<AppState>, index: u32| {
        t += FRAME_SECONDS as f64;
        program.touch(Phase::Move, PointEpx { x: left + DRAG_STEP_EPX * index as f32, y }, t);
        frame(program);
    };
    for index in 1..=5 {
        step(&mut program, index);
    }
    let before: u32 = program.app().slider_change_count;
    let counts: Counts = counted(|| step(&mut program, 6));
    assert_eq!(program.app().slider_change_count, before + 1, "the counted step moved the slider");
    counts
}

fn splitter_drag_step() -> Counts {
    /// How far the mouse moves each step, in epx.
    const DRAG_STEP_EPX: Epx = Epx(8.0);
    let mut program: Program<AppState> = started();
    program.go(PanesPage);
    let_the_slides_end(&mut program);
    let bar: RectEpx = program.ui().layout().expect("laid out").rect(PANES.bar);
    let y: Epx = bar.center().y;
    let mut t: f64 = 3.0;
    program.touch(Phase::Down, PointEpx { x: bar.x, y }, t);
    let mut step = |program: &mut Program<AppState>, index: u32| {
        t += FRAME_SECONDS as f64;
        program.touch(Phase::Move, PointEpx { x: bar.x + DRAG_STEP_EPX * index as f32, y }, t);
        frame(program);
    };
    for index in 1..=5 {
        step(&mut program, index);
    }
    let counts: Counts = counted(|| step(&mut program, 6));
    assert_eq!(program.ui().layout().expect("laid out").rect(PANES.bar).x, bar.x + DRAG_STEP_EPX * 6.0, "the counted step moved the bar");
    counts
}

fn dock_bar_step() -> Counts {
    /// How far the mouse moves each step, in epx.
    const DRAG_STEP_EPX: Epx = Epx(8.0);
    let mut program: Program<AppState> = started();
    program.go(DockPage);
    let_the_slides_end(&mut program);
    let width_of = |program: &Program<AppState>| -> Epx { program.ui().layout().expect("laid out").rect(DOCK.files).w };
    let files: RectEpx = program.ui().layout().expect("laid out").rect(DOCK.files);
    let (x, y): (Epx, Epx) = (files.x + files.w, files.center().y);
    let mut t: f64 = 3.0;
    program.touch(Phase::Down, PointEpx { x, y }, t);
    let mut step = |program: &mut Program<AppState>, index: u32| {
        t += FRAME_SECONDS as f64;
        program.touch(Phase::Move, PointEpx { x: x + DRAG_STEP_EPX * index as f32, y }, t);
        frame(program);
    };
    for index in 1..=5 {
        step(&mut program, index);
    }
    let counts: Counts = counted(|| step(&mut program, 6));
    assert_eq!(width_of(&program), files.w + DRAG_STEP_EPX * 6.0, "the counted step moved the bar");
    counts
}

/// The program with the dock page open, and the middles of two panes: of the
/// open text and of the files.
fn on_the_dock_page() -> (Program<AppState>, [PointEpx; 2]) {
    let mut program: Program<AppState> = started();
    program.go(DockPage);
    let_the_slides_end(&mut program);
    let layout = program.ui().layout().expect("laid out");
    let (files, notes): (RectEpx, RectEpx) = (layout.rect(DOCK.files), layout.rect(DOCK.notes));
    let between: Epx = files.right() + (notes.x - files.right()) / 2.0;
    let places: [PointEpx; 2] = [PointEpx { x: between, y: files.center().y }, files.center()];
    (program, places)
}

/// The middle of the tab of the dock page's notes, wherever it is.
fn tab_of_notes(program: &Program<AppState>) -> PointEpx {
    let page = &program.ui().page;
    let tab = page.children(DOCK.notes).find(|child| page.nodes[*child].kind == turbodot::gogo::page::Kind::Tab).expect("a pane has its tab");
    program.ui().layout().expect("laid out").rect(tab).center()
}

fn dock_drag_step() -> Counts {
    let (mut program, [texts, files]) = on_the_dock_page();
    let tab: PointEpx = tab_of_notes(&program);
    program.touch(Phase::Down, tab, 3.0);
    for (index, at) in [texts, files, texts].into_iter().enumerate() {
        program.touch(Phase::Move, at, 3.1 + index as f64);
        frame(&mut program);
    }
    counted(|| {
        program.touch(Phase::Move, files, 7.0);
        frame(&mut program);
    })
}

fn dock_drop() -> Counts {
    let (mut program, [texts, files]) = on_the_dock_page();
    let drop_at = |program: &mut Program<AppState>, to: PointEpx, t: f64| {
        let from: PointEpx = tab_of_notes(program);
        program.touch(Phase::Down, from, t);
        program.touch(Phase::Move, to, t + 0.1);
        frame(program);
        program.touch(Phase::Up, to, t + 0.2);
        frame(program);
    };
    for (index, to) in [texts, files, texts, files, texts].into_iter().enumerate() {
        drop_at(&mut program, to, 3.0 + index as f64);
    }
    let from: PointEpx = tab_of_notes(&program);
    program.touch(Phase::Down, from, 9.0);
    program.touch(Phase::Move, files, 9.1);
    frame(&mut program);
    let counts: Counts = counted(|| {
        program.touch(Phase::Up, files, 9.2);
        frame(&mut program);
    });
    let layout = program.ui().layout().expect("laid out");
    assert_eq!(layout.rect(DOCK.notes).x, Epx::ZERO, "the counted lift moved the pane to the files' group");
    counts
}

fn text_change() -> Counts {
    let mut program: Program<AppState> = started();
    open(&mut program, FIRST.open_controls, 1.0);
    program.ui_mut().set_text(CONTROLS.first_value, "41");
    frame(&mut program);
    let counts: Counts = counted(|| {
        program.ui_mut().set_text(CONTROLS.first_value, "42");
        frame(&mut program);
    });
    assert_eq!(program.ui().text_of(CONTROLS.first_value), Some("42"));
    counts
}

/// How long the code page's file is now.
fn code_len(program: &Program<AppState>) -> usize {
    program.ui().source_of(CODE.file).expect("the page's code").len()
}

fn open_code_page() -> Counts {
    let code: String = megabyte_of_code();
    let len: usize = code.len();
    let mut program: Program<AppState> = started();
    let counts: Counts = counted(|| {
        program.go(CodePage { code });
        frame(&mut program);
    });
    assert_eq!(code_len(&program), len);
    counts
}

/// The code page with the caret in the middle of `code`, after `keys`: the
/// first ones make what a text that is typed in has. With it how long the code
/// is.
fn typing_program(code: String, keys: [Key; 5]) -> (Program<AppState>, usize) {
    let mut program: Program<AppState> = started();
    program.go(CodePage { code });
    let_the_slides_end(&mut program);
    let at: PointEpx = program.ui().layout().expect("laid out").rect(CODE.file).center();
    program.touch(Phase::Down, at, 3.0);
    program.touch(Phase::Up, at, 3.1);
    frame(&mut program);
    let middle: SourceByte = SourceByte(code_len(&program) / 2);
    program.ui_mut().runtime.select_places(CODE.file, middle..middle);
    frame(&mut program);
    for key in keys {
        program.key(key, Mods::NONE);
        frame(&mut program);
    }
    assert_eq!(program.app().edit_count, 5, "the page heard each key");
    let len: usize = code_len(&program);
    (program, len)
}

/// Letters and lines.
const LETTERS_AND_LINES: [Key; 5] = [Key::Char('a'), Key::Enter, Key::Char('b'), Key::Enter, Key::Char('c')];

fn letter_typed() -> Counts {
    typed_letter(typing_program(megabyte_of_code(), LETTERS_AND_LINES))
}

fn long_line_letter_typed() -> Counts {
    typed_letter(long_line_program())
}

/// The code page with a megabyte of JSON that is one line, typed in.
fn long_line_program() -> (Program<AppState>, usize) {
    let mut json: String = "[".to_string();
    for index in 0..28_000 {
        json.push_str(&format!("{{\"total\":{index},\"of\":[1,22,\"x\"]}},"));
    }
    typing_program(json, ['a', 'b', 'c', 'e', 'f'].map(Key::Char))
}

fn many_carets_down() -> Counts {
    let (mut program, _) = long_line_program();
    let word: usize = program.ui().source_of(CODE.file).and_then(|code| code.find("total")).expect("a word of the line");
    program.ui_mut().runtime.select_places(CODE.file, SourceByte(word)..SourceByte(word + "total".len()));
    frame(&mut program);
    program.key(Key::Char('l'), Mods { ctrl: true, shift: true, ..Mods::NONE });
    frame(&mut program);
    let carets = |program: &Program<AppState>| program.ui().runtime.selection_start(CODE.file);
    let before: Option<SourceByte> = carets(&program);
    let counts: Counts = counted(|| {
        program.key(Key::Down, Mods::NONE);
        frame(&mut program);
    });
    assert_ne!(carets(&program), before, "they moved");
    counts
}

/// One letter more in `program`, whose code is `len` long.
fn typed_letter((mut program, len): (Program<AppState>, usize)) -> Counts {
    let counts: Counts = counted(|| {
        program.key(Key::Char('d'), Mods::NONE);
        frame(&mut program);
    });
    assert_eq!(code_len(&program), len + 1);
    counts
}

fn line_typed() -> Counts {
    let (mut program, len): (Program<AppState>, usize) = typing_program(megabyte_of_code(), LETTERS_AND_LINES);
    let counts: Counts = counted(|| {
        program.key(Key::Enter, Mods::NONE);
        frame(&mut program);
    });
    assert!(code_len(&program) > len, "a line end, and the spaces before the caret");
    counts
}

fn field_letter_typed() -> Counts {
    let mut program: Program<AppState> = started();
    program.go(FieldPage);
    let_the_slides_end(&mut program);
    let at: PointEpx = program.ui().layout().expect("laid out").rect(FIELD.prompt).center();
    program.touch(Phase::Down, at, 3.0);
    program.touch(Phase::Up, at, 3.1);
    program.paste(&"A line of words, as one writes to ask for something.\n".repeat(40));
    frame(&mut program);
    // The first keys make what a field that is typed in has.
    for letter in "some words".chars() {
        program.key(Key::Char(letter), Mods::NONE);
        frame(&mut program);
    }
    let counts: Counts = counted(|| {
        program.key(Key::Char('d'), Mods::NONE);
        frame(&mut program);
    });
    assert_eq!(program.app().edit_count, 12, "the page heard the paste and each letter");
    counts
}

fn color_code() -> Counts {
    let quarters: [(Syntax, String); 4] = quarters_of_code();
    let mut word_count: usize = 0;
    let counts: Counts = counted(|| {
        for (syntax, code) in &quarters {
            let mut state: LineState = LineState::default();
            for line in code.lines() {
                syntax.words(line, &mut state, |_, _, _| word_count += 1);
            }
        }
    });
    assert!(word_count > 80_000, "words of all four have colors: {word_count}");
    counts
}

fn slide_frame() -> Counts {
    let mut program: Program<AppState> = started();
    program.tap(FIRST.open_controls, 1.0);
    frame(&mut program);
    frame(&mut program);
    assert!(program.is_page_arriving_or_leaving(), "the page is on its way in");
    let counts: Counts = counted(|| frame(&mut program));
    assert!(program.is_page_arriving_or_leaving(), "and still is after the counted frame");
    counts
}

fn leave_and_come_back() -> Counts {
    let mut program: Program<AppState> = started();
    // Two rounds ahead of the counted one: first ones make the engine's
    // and gogo's lists long enough, once.
    for round in 0..3 {
        open(&mut program, FIRST.open_controls, 1.0 + round as f64);
        if round < 2 {
            close(&mut program);
        }
    }
    let counts: Counts = counted(|| close(&mut program));
    assert_eq!(program.depth(), 1, "the first page is back");
    counts
}
