//! `turbodot::Loop` for a project whose code is live: a program with an event loop
//! and a device of its own changes while it runs too.

use std::marker::PhantomData;
use std::sync::Arc;

use winit::event_loop::EventLoop;

use super::app::{CallIn, set_functions};
use super::{AppFunctions, InWindow, LiveApp, LiveHooks, hear_rinko, page_calls};
use crate::app::App;
use crate::device::Device;
use crate::hooks::Hooks;
use crate::start_options::StartOptions;
use crate::{Program, Waker, start};

/// The loop of a program that shows itself: as `turbodot::Loop` without the
/// feature `live`, and all it does is done in the loop that was compiled before.
pub struct Loop<A: App, H: Hooks<A>> {
    /// Behind a pointer, so that the project's code knows nothing of what is in it.
    ///
    /// Needed because Rinko makes the project's code: it would make all that drops
    /// a program (see `start_live`).
    compiled: Box<dyn CompiledLoop>,
    _project: PhantomData<fn() -> (A, H)>,
}

impl<A: App, H: Hooks<A>> Loop<A, H> {
    pub fn new(device: Arc<dyn Device>, options: StartOptions, program: Program<A>, hooks: H) -> Loop<A, H> {
        Loop { compiled: compiled_loop(device, options, page_calls::live_program(program), AppFunctions::of::<A>, LiveHooks::of(hooks)), _project: PhantomData }
    }

    pub fn run(self, event_loop: EventLoop<()>) {
        self.compiled.run(event_loop);
    }

    pub fn debug_redraw(&mut self) {
        self.compiled.debug_redraw();
    }

    pub fn debug_touch_sample_count(&self) -> u64 {
        self.compiled.debug_touch_sample_count()
    }

    pub fn debug_is_waiting(&self) -> bool {
        self.compiled.debug_is_waiting()
    }

    pub fn debug_is_idle_piece_due(&self) -> bool {
        self.compiled.debug_is_idle_piece_due()
    }

    pub fn debug_wait_time_reached(&mut self) -> bool {
        self.compiled.debug_wait_time_reached()
    }
}

/// What a `Loop` can be told.
trait CompiledLoop {
    fn run(self: Box<Self>, event_loop: EventLoop<()>);
    fn debug_redraw(&mut self);
    fn debug_touch_sample_count(&self) -> u64;
    fn debug_is_waiting(&self) -> bool;
    fn debug_is_idle_piece_due(&self) -> bool;
    fn debug_wait_time_reached(&mut self) -> bool;
}

struct OwnLoop {
    /// `None` once it runs.
    app: Option<start::Loop<LiveApp, LiveHooks>>,
    waker: Waker,
    functions: fn() -> AppFunctions,
}

const RUNS: &str = "nobody has the loop while it runs";

fn compiled_loop(device: Arc<dyn Device>, options: StartOptions, program: Program<LiveApp>, functions: fn() -> AppFunctions, hooks: LiveHooks) -> Box<dyn CompiledLoop> {
    let _known: CallIn = CallIn::with(functions());
    let waker: Waker = program.waker();
    Box::new(OwnLoop { app: Some(start::Loop::new(device, options, program, hooks)), waker, functions })
}

impl CompiledLoop for OwnLoop {
    fn run(mut self: Box<Self>, event_loop: EventLoop<()>) {
        set_functions(Some((self.functions)()));
        let _until_it_closes: InWindow = InWindow;
        hear_rinko(&self.waker);
        self.app.take().expect(RUNS).run(event_loop);
    }

    fn debug_redraw(&mut self) {
        let _known: CallIn = CallIn::with((self.functions)());
        self.app.as_mut().expect(RUNS).debug_redraw();
    }

    fn debug_touch_sample_count(&self) -> u64 {
        self.app.as_ref().expect(RUNS).debug_touch_sample_count()
    }

    fn debug_is_waiting(&self) -> bool {
        self.app.as_ref().expect(RUNS).debug_is_waiting()
    }

    fn debug_is_idle_piece_due(&self) -> bool {
        self.app.as_ref().expect(RUNS).debug_is_idle_piece_due()
    }

    fn debug_wait_time_reached(&mut self) -> bool {
        let _known: CallIn = CallIn::with((self.functions)());
        self.app.as_mut().expect(RUNS).debug_wait_time_reached()
    }
}

impl Drop for OwnLoop {
    fn drop(&mut self) {
        // One that never ran drops the project's state here.
        if let Some(app) = self.app.take() {
            let _known: CallIn = CallIn::with((self.functions)());
            drop(app);
        }
    }
}
