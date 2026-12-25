//! The project's own hooks in the loop of a live program: they change between
//! two frames, and a panic in one stops the project's code and not the program.

use gogo_ui::{Key, Mods};

use super::*;
use crate::start::Loop;
use crate::hooks::{Cx, GpuStartCx, GpuStartHooks};
use crate::live::hooks::{HooksAround, LiveGpuStart};
use crate::start::tests::{gpu_parts, live_loop, parts_of, press_key};

/// Hooks as the first build of a project has them: a key that no page takes is
/// counted in the state.
struct CountsKeys {
    keys: u32,
    drops: Rc<Cell<u32>>,
}

/// The same after an edit: another field, which moves the others.
struct CountsKeysByName {
    names: Vec<String>,
    keys: u32,
    drops: Rc<Cell<u32>>,
}

impl Hooks<AppState> for CountsKeys {
    type GpuStart = BuildsNumber;

    fn gpu_start(&mut self) -> BuildsNumber {
        BuildsNumber { is_wrong: false }
    }
    fn gpu_ready(&mut self, _cx: &mut Cx<'_, AppState>, parts: u32) {
        self.keys = parts;
    }
    fn key(&mut self, cx: &mut Cx<'_, AppState>, _key: Key, _mods: Mods) -> bool {
        self.keys += 1;
        cx.program.app_mut().presses = self.keys;
        true
    }
    fn needs_frames(&self, program: &Program<AppState>) -> bool {
        program.app().presses == 2
    }
}

impl Hooks<AppState> for CountsKeysByName {
    type GpuStart = BuildsNumber;

    fn gpu_start(&mut self) -> BuildsNumber {
        BuildsNumber { is_wrong: true }
    }
    fn key(&mut self, cx: &mut Cx<'_, AppState>, key: Key, _mods: Mods) -> bool {
        self.names.push(format!("{key:?}"));
        self.keys += 100;
        cx.program.app_mut().presses = self.keys;
        assert!(self.names.len() < 3, "too many keys: {}", self.names.join(" "));
        true
    }
    fn back(&mut self, _cx: &mut Cx<'_, AppState>) {
        panic!("no way back");
    }
}

impl Drop for CountsKeysByName {
    fn drop(&mut self) {
        self.drops.set(self.drops.get() + 1);
    }
}

/// The project's part on the GPU thread.
struct BuildsNumber {
    is_wrong: bool,
}

impl GpuStartHooks for BuildsNumber {
    type Parts = u32;

    fn device_made(&mut self, _device: &wgpu::Device, _adapter_line: &str) {
        assert!(!self.is_wrong, "no such shader");
    }
    fn build_parts(&mut self, _gpu: &GpuStartCx<'_>) -> u32 {
        assert!(!self.is_wrong, "nothing is called after a panic");
        7
    }
}

type LiveLoop = Loop<LiveApp, LiveHooks>;

/// A loop with a program and `CountsKeys`, and the count of dropped hooks.
fn started_with_hooks() -> (LiveLoop, Rc<Cell<u32>>) {
    let drops: Rc<Cell<u32>> = Rc::default();
    let hooks: LiveHooks = LiveHooks::of::<AppState, CountsKeys>(CountsKeys { keys: 0, drops: drops.clone() });
    (live_loop(started::<Dialog>().0, hooks), drops)
}

fn presses(app: &mut LiveLoop) -> u32 {
    as_the_projects(parts_of(app).0).app().presses
}

/// What Rinko does with new code for the hooks, and a struct with other fields.
fn change_hooks(app: &mut LiveLoop, make_new: fn(CountsKeys) -> CountsKeysByName) -> bool {
    let (program, hooks) = parts_of(app);
    let mut has_all: bool = false;
    crate::live::values::take_change(program, hooks, || {
        with_held_values(|values| {
            let hooks = values.iter_mut().find(|value| value.type_name == type_name::<CountsKeys>()).expect("the loop holds the hooks");
            hooks.place = Place::Hooks(HooksAround::of::<AppState, CountsKeysByName>());
        });
        // SAFETY: the type of that name.
        has_all = unsafe { convert(type_name::<CountsKeys>(), make_new) };
        NEW_CODE
    });
    has_all
}

fn with_names(old: CountsKeys) -> CountsKeysByName {
    CountsKeysByName { names: Vec::new(), keys: old.keys, drops: old.drops }
}

/// The project's hooks hear the loop, and their new code goes on with what they
/// hold, also when their struct has other fields. A panic in one stops the
/// code: no hook is called after it, and what they hold is dropped once.
#[test]
fn hooks_go_on_with_new_code_and_stop_at_a_panic() {
    let (mut app, drops) = started_with_hooks();
    press_key(&mut app, Key::Char('a'));
    press_key(&mut app, Key::Char('b'));
    assert_eq!(presses(&mut app), 2);
    let (program, hooks) = parts_of(&mut app);
    assert!(hooks.needs_frames(program));

    assert!(change_hooks(&mut app, with_names));
    press_key(&mut app, Key::Char('c'));
    assert_eq!(presses(&mut app), 102);
    let (program, hooks) = parts_of(&mut app);
    assert!(!hooks.needs_frames(program));

    press_key(&mut app, Key::Char('d'));
    press_key(&mut app, Key::Char('e'));
    assert!(is_code_stopped());
    press_key(&mut app, Key::Char('f'));
    press_key(&mut app, Key::Escape);
    app.debug_redraw();
    frame(parts_of(&mut app).0);
    assert_eq!((presses(&mut app), drops.get()), (302, 0));
    assert!(panic_words(parts_of(&mut app).0).is_some_and(|words| words[1] == "too many keys: Char('c') Char('d') Char('e')"));
    drop(app);
    assert_eq!(drops.get(), 1);
}

/// Hooks that a change could not keep are gone: no call reaches them, and the
/// program's end does not drop what is no more.
#[test]
fn lost_hooks_are_not_called_and_not_dropped() {
    let (mut app, drops) = started_with_hooks();
    assert!(!change_hooks(&mut app, |old| panic!("no names for {} keys", old.keys)));
    press_key(&mut app, Key::Char('a'));
    assert!(is_code_stopped());
    drop(app);
    assert_eq!(drops.get(), 0);
}

/// What the project builds on the GPU's thread comes to its hooks. A panic
/// there comes to them in its place: the GPU starts, the box says why, and
/// nothing more of the project's is called on that thread.
#[test]
fn gpu_parts_or_the_panic_that_made_none_reach_the_hooks() {
    let (mut app, _) = started_with_hooks();
    let mut gpu_start: LiveGpuStart = parts_of(&mut app).1.gpu_start();
    let Some(parts) = gpu_parts(&mut gpu_start) else { return };
    assert!(parts.is_ok());
    crate::start::tests::hand_gpu_parts(&mut app, parts);
    press_key(&mut app, Key::Char('a'));
    assert_eq!(presses(&mut app), 8, "the hooks began at 7");

    assert!(change_hooks(&mut app, with_names));
    let mut gpu_start: LiveGpuStart = parts_of(&mut app).1.gpu_start();
    let parts = gpu_parts(&mut gpu_start).expect("the GPU started before");
    assert!(!is_code_stopped(), "the panic is on its way");
    crate::start::tests::hand_gpu_parts(&mut app, parts);
    assert!(is_code_stopped());
    assert_eq!(take_panic().map(|panic| panic.message).as_deref(), Some("no such shader"));
}

/// The functions of the trait `name` in `file`, in their order.
fn functions_of<'a>(file: &'a str, name: &str) -> Vec<&'a str> {
    let the_trait: &str = file.split_once(&format!("pub trait {name}")).and_then(|(_, rest)| rest.split("\n}\n").next()).expect("the trait");
    the_trait.lines().filter_map(|line| line.strip_prefix("    fn ")?.split('(').next()).collect()
}

/// Each hook reaches the project through two steps, `LiveHooks` and `HooksOf`.
///
/// Needed because a hook has a body of its own: one that is left out would do
/// nothing, and nothing would say so.
#[test]
fn every_hook_reaches_the_project() {
    let hooks: &str = include_str!("../../hooks.rs");
    let live: &str = include_str!("../hooks.rs");
    let of_hooks: Vec<&str> = functions_of(hooks, "Hooks<A: App>");
    let on_gpu_thread: Vec<&str> = functions_of(hooks, "GpuStartHooks");
    assert!(of_hooks.len() >= 18 && on_gpu_thread.len() >= 5, "not all are found: {of_hooks:?} {on_gpu_thread:?}");
    for hook in of_hooks {
        assert!(live.contains(&format!("self.0.{hook}(")) && live.contains(&format!("self.hooks.{hook}(")), "`Hooks::{hook}` does not reach the project");
    }
    for hook in on_gpu_thread {
        assert!(live.contains(&format!("| hooks.{hook}(")) && live.contains(&format!("self.0.{hook}(")), "`GpuStartHooks::{hook}` does not reach the project");
    }
}
