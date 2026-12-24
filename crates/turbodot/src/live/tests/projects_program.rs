//! A program the project's own code holds, as its tests do: a
//! `Program<AppState>` whose functions work in compiled TurboDot (`door!`).

use super::*;

/// A page that counts how often it was dropped.
struct CountsDrops(Rc<Cell<u32>>);

impl Drop for CountsDrops {
    fn drop(&mut self) {
        self.0.set(self.0.get() + 1);
    }
}

impl Page<LargerState> for CountsDrops {
    const PAGE: &'static BuiltPage = &PAGE;
    const KIND: PageKind = PageKind::Fullscreen;
    type Handler = Pressed;

    fn handle(&mut self, host: &mut Host<'_, LargerState>, _event: PageEvent<'_, Pressed>) {
        host.app.presses += 1000;
    }
}

fn larger_program(state_drops: &Rc<Cell<u32>>, page_drops: &Rc<Cell<u32>>) -> Program<LargerState> {
    let app = LargerState { presses: 0, drops: state_drops.clone(), names: std::array::from_fn(|_| "ab".to_string()) };
    Program::new(&ui::BUILT, app, CountsDrops(page_drops.clone())).expect("the test page can be shown")
}

/// The state's functions are called and its pages hear a press, with nobody who
/// told TurboDot of the state before.
#[test]
fn a_test_of_the_project_calls_its_program() {
    let (state_drops, page_drops) = (Rc::<Cell<u32>>::default(), Rc::<Cell<u32>>::default());
    let mut program: Program<LargerState> = larger_program(&state_drops, &page_drops);
    program.frame(SIZE, 0.016);
    assert_eq!(program.app().presses, 18, "`App::frame` ran");
    program.tap(NAMES.grid, 1.0);
    assert!(program.app().presses >= 1018);
    program.go(CountsDrops(page_drops.clone()));
    assert_eq!(program.depth(), 2);
    assert!(program.back());
    assert!(crate::live::functions().is_none(), "for the time of a call only");

    drop(program);
    assert_eq!((page_drops.get(), state_drops.get()), (2, 10), "two pages and the state, each once");
}

/// A page that runs a program of its own in each frame.
struct RunsAnother;

impl Code for RunsAnother {
    type Handler = Pressed;
    fn frame(host: &mut Host<'_, AppState>) {
        let mut other: Program<LargerState> = larger_program(&Rc::default(), &Rc::default());
        other.frame(SIZE, 0.016);
        host.app.presses += other.app().presses;
    }
}

/// A call into another program leaves the one that runs with the functions of
/// its own state.
#[test]
fn a_program_inside_a_call_of_another_has_its_own_state() {
    let (mut program, _) = started::<RunsAnother>();
    set_functions(Some(AppFunctions { focus_lost: |_host| hear("focus_lost"), ..AppFunctions::of::<AppState>() }));
    frame(&mut program);
    assert_eq!(as_the_projects(&mut program).app().presses, 3 * 18);
    program.focus_lost();
    assert_eq!(HEARD.take(), ["focus_lost"]);
}

/// A part of `Program` that compiled TurboDot shall drop, and does not, would
/// stay in memory, and nothing would say so.
#[test]
fn each_part_of_a_program_is_dropped() {
    let program: &str = include_str!("../../program.rs");
    let fields: &str = program.split("pub struct Program<A = ()> {").nth(1).and_then(|rest| rest.split("\n}\n").next()).expect("the struct");
    let parts: Vec<&str> = fields.lines().filter(|line| line.contains(": Own<")).filter_map(|line| line.trim().trim_start_matches("pub(crate) ").split(':').next()).collect();
    assert!(parts.len() > 10, "{parts:?}");
    let drops: &str = include_str!("../../program/live_change.rs");
    for part in parts {
        assert!(drops.contains(&format!("ManuallyDrop::drop({part});")), "`{part}` is not in `drop_own_parts`");
    }
}
