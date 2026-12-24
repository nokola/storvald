//! The project's work beside its pages (`Hooks`), as compiled TurboDot calls
//! it.
//!
//! Needed so a program with hooks runs in the same compiled loop as one that is
//! its pages alone: that loop knows no type of the project's.
//!
//! Limit: a change goes into a program whose GPU parts are built already, and
//! builds none again: other shaders show at the program's next start.

use std::alloc::Layout;
use std::any::{Any, type_name};
use std::marker::PhantomData;
use std::mem::ManuallyDrop;

use gogo_ui::{Key, Mods};
use gogo_wgpu::UiRenderer;
use rinko_player::Panic;

use super::LiveApp;
use super::code_state::{call_or, drop_project_value, is_panic_caught, panic_of, stop_with};
use super::page_calls::same_bytes;
use super::values::{HeldValue, Place};
use crate::android::{PlatformEvent, PlatformTouch};
use crate::app::App;
use crate::hooks::{Cx, FrameFacts, FrameNumbers, GpuStartCx, GpuStartHooks, Hooks};
use crate::panic::catch_panic;
use crate::start_options::Shot;
#[cfg(feature = "ads")]
use crate::AdEvent;
#[cfg(feature = "billing")]
use crate::PurchaseEvent;
use crate::{NoHooks, Program};

/// The project's hooks, whatever their type, for a state whose type is not
/// known.
trait ProjectHooks: Hooks<LiveApp, GpuStart = LiveGpuStart> {
    /// The hooks' value, for a change that gives its struct other fields
    /// (`live::convert`).
    fn held_value(&mut self) -> HeldValue;
}

/// Makes the project's hooks of a value of their type in a `Box`, whose address
/// it takes and which it frees.
///
/// # Safety
///
/// The address is of a `Box` of the hooks' own type.
#[derive(Clone, Copy)]
pub(crate) struct HooksAround(unsafe fn(*mut u8) -> Box<dyn ProjectHooks>);

impl HooksAround {
    pub(super) fn of<A: App, H: Hooks<A>>() -> HooksAround {
        HooksAround(around::<A, H>)
    }
}

/// The hooks the loop of a live program calls: the project's, whose code may be
/// stopped by a panic (`code_state`), and changes between two frames.
pub struct LiveHooks(ManuallyDrop<Box<dyn ProjectHooks>>);

impl LiveHooks {
    /// The project's `hooks`, for its state `A`.
    pub fn of<A: App, H: Hooks<A>>(hooks: H) -> LiveHooks {
        LiveHooks(ManuallyDrop::new(Box::new(HooksOf::<A, H> { hooks, _state: PhantomData })))
    }

    /// Those of a program that is its pages alone.
    pub fn none() -> LiveHooks {
        LiveHooks::of::<LiveApp, NoHooks>(NoHooks)
    }

    pub(super) fn held_value(&mut self) -> HeldValue {
        self.0.held_value()
    }

    /// Puts the hooks in the box `new` in the place of the ones there. Returns
    /// the address of the old box, for the caller to free: nothing is dropped.
    ///
    /// # Safety
    ///
    /// As `around` says, which is of the hooks' type now.
    pub(super) unsafe fn put(&mut self, around: HooksAround, new: *mut u8) -> *mut u8 {
        // SAFETY: the caller's word.
        let new: Box<dyn ProjectHooks> = unsafe { (around.0)(new) };
        let old: ManuallyDrop<Box<dyn ProjectHooks>> = std::mem::replace(&mut self.0, ManuallyDrop::new(new));
        Box::into_raw(ManuallyDrop::into_inner(old)).cast()
    }
}

impl Drop for LiveHooks {
    fn drop(&mut self) {
        // SAFETY: dropped here alone, once.
        drop_project_value(|| unsafe { ManuallyDrop::drop(&mut self.0) });
    }
}

impl Hooks<LiveApp> for LiveHooks {
    type GpuStart = LiveGpuStart;

    fn gpu_start(&mut self) -> LiveGpuStart {
        call_or(LiveGpuStart::of(NoHooks), || self.0.gpu_start())
    }

    fn started(&mut self, cx: &mut Cx<'_, LiveApp>) {
        call_or((), || self.0.started(cx));
    }

    fn gpu_ready(&mut self, cx: &mut Cx<'_, LiveApp>, parts: Result<AnyParts, Panic>) {
        match parts {
            Ok(_) => call_or((), || self.0.gpu_ready(cx, parts)),
            Err(panic) => stop_with(panic),
        }
    }

    fn first_frame_drawn(&mut self, cx: &mut Cx<'_, LiveApp>) {
        call_or((), || self.0.first_frame_drawn(cx));
    }

    fn platform_events(&mut self, cx: &mut Cx<'_, LiveApp>, events: &[PlatformEvent]) {
        call_or((), || self.0.platform_events(cx, events));
    }

    #[cfg(feature = "ads")]
    fn ad_event(&mut self, cx: &mut Cx<'_, LiveApp>, event: &AdEvent) {
        call_or((), || self.0.ad_event(cx, event));
    }

    #[cfg(feature = "billing")]
    fn purchase_event(&mut self, cx: &mut Cx<'_, LiveApp>, event: &PurchaseEvent) {
        call_or((), || self.0.purchase_event(cx, event));
    }

    fn touch_sample(&mut self, sample: &PlatformTouch) {
        call_or((), || self.0.touch_sample(sample));
    }

    fn before_pages(&mut self, cx: &mut Cx<'_, LiveApp>, frame: &FrameFacts<'_>) {
        call_or((), || self.0.before_pages(cx, frame));
    }

    fn after_pages(&mut self, cx: &mut Cx<'_, LiveApp>) {
        call_or((), || self.0.after_pages(cx));
    }

    fn frame_drawn(&mut self, cx: &mut Cx<'_, LiveApp>, numbers: &FrameNumbers) {
        call_or((), || self.0.frame_drawn(cx, numbers));
    }

    fn after_program_input(&mut self, cx: &mut Cx<'_, LiveApp>) {
        call_or((), || self.0.after_program_input(cx));
    }

    fn key(&mut self, cx: &mut Cx<'_, LiveApp>, key: Key, mods: Mods) -> bool {
        call_or(false, || self.0.key(cx, key, mods))
    }

    fn back(&mut self, cx: &mut Cx<'_, LiveApp>) {
        call_or((), || self.0.back(cx));
    }

    fn debug_switch(&mut self, cx: &mut Cx<'_, LiveApp>) {
        call_or((), || self.0.debug_switch(cx));
    }

    fn is_four_finger_tap_on(&self, program: &Program<LiveApp>) -> bool {
        call_or(false, || self.0.is_four_finger_tap_on(program))
    }

    fn needs_frames(&self, program: &Program<LiveApp>) -> bool {
        call_or(false, || self.0.needs_frames(program))
    }

    fn is_ready_for_shot(&self, frame: u32, shot: &Shot) -> bool {
        call_or(shot.is_due(frame), || self.0.is_ready_for_shot(frame, shot))
    }
}

/// The project's hooks `H` for its state `A`: the same bytes as an `H`.
#[repr(transparent)]
struct HooksOf<A, H> {
    hooks: H,
    _state: PhantomData<fn(A)>,
}

/// `cx` as the project's own code has it.
fn cx_of<'a, 'b, A: App>(cx: &'a mut Cx<'b, LiveApp>) -> &'a mut Cx<'b, A> {
    // SAFETY: a reference to a `Cx`, which holds the program behind one.
    unsafe { same_bytes(cx) }
}

fn program_of<A: App>(program: &Program<LiveApp>) -> &Program<A> {
    // SAFETY: a reference to a `Program`.
    unsafe { same_bytes(program) }
}

/// `HooksAround`, for the project's own type.
///
/// # Safety
///
/// `hooks` is the address of a `Box<H>`.
unsafe fn around<A: App, H: Hooks<A>>(hooks: *mut u8) -> Box<dyn ProjectHooks> {
    // SAFETY: the caller's word, and a `HooksOf` is the same bytes as its `H`.
    unsafe { Box::from_raw(hooks.cast::<HooksOf<A, H>>()) }
}

impl<A: App, H: Hooks<A>> ProjectHooks for HooksOf<A, H> {
    fn held_value(&mut self) -> HeldValue {
        HeldValue { type_name: type_name::<H>().to_string(), address: (&raw mut self.hooks).cast(), layout: Layout::new::<H>(), place: Place::Hooks(HooksAround::of::<A, H>()) }
    }
}

impl<A: App, H: Hooks<A>> Hooks<LiveApp> for HooksOf<A, H> {
    type GpuStart = LiveGpuStart;

    fn gpu_start(&mut self) -> LiveGpuStart {
        LiveGpuStart::of(self.hooks.gpu_start())
    }

    fn started(&mut self, cx: &mut Cx<'_, LiveApp>) {
        self.hooks.started(cx_of(cx));
    }

    fn gpu_ready(&mut self, cx: &mut Cx<'_, LiveApp>, parts: Result<AnyParts, Panic>) {
        // Others: `gpu_start` panicked, and nobody built the project's.
        if let Some(parts) = parts.ok().and_then(|parts| parts.downcast().ok()) {
            self.hooks.gpu_ready(cx_of(cx), *parts);
        }
    }

    fn first_frame_drawn(&mut self, cx: &mut Cx<'_, LiveApp>) {
        self.hooks.first_frame_drawn(cx_of(cx));
    }

    fn platform_events(&mut self, cx: &mut Cx<'_, LiveApp>, events: &[PlatformEvent]) {
        self.hooks.platform_events(cx_of(cx), events);
    }

    #[cfg(feature = "ads")]
    fn ad_event(&mut self, cx: &mut Cx<'_, LiveApp>, event: &AdEvent) {
        self.hooks.ad_event(cx_of(cx), event);
    }

    #[cfg(feature = "billing")]
    fn purchase_event(&mut self, cx: &mut Cx<'_, LiveApp>, event: &PurchaseEvent) {
        self.hooks.purchase_event(cx_of(cx), event);
    }

    fn touch_sample(&mut self, sample: &PlatformTouch) {
        self.hooks.touch_sample(sample);
    }

    fn before_pages(&mut self, cx: &mut Cx<'_, LiveApp>, frame: &FrameFacts<'_>) {
        self.hooks.before_pages(cx_of(cx), frame);
    }

    fn after_pages(&mut self, cx: &mut Cx<'_, LiveApp>) {
        self.hooks.after_pages(cx_of(cx));
    }

    fn frame_drawn(&mut self, cx: &mut Cx<'_, LiveApp>, numbers: &FrameNumbers) {
        self.hooks.frame_drawn(cx_of(cx), numbers);
    }

    fn after_program_input(&mut self, cx: &mut Cx<'_, LiveApp>) {
        self.hooks.after_program_input(cx_of(cx));
    }

    fn key(&mut self, cx: &mut Cx<'_, LiveApp>, key: Key, mods: Mods) -> bool {
        self.hooks.key(cx_of(cx), key, mods)
    }

    fn back(&mut self, cx: &mut Cx<'_, LiveApp>) {
        self.hooks.back(cx_of(cx));
    }

    fn debug_switch(&mut self, cx: &mut Cx<'_, LiveApp>) {
        self.hooks.debug_switch(cx_of(cx));
    }

    fn is_four_finger_tap_on(&self, program: &Program<LiveApp>) -> bool {
        self.hooks.is_four_finger_tap_on(program_of(program))
    }

    fn needs_frames(&self, program: &Program<LiveApp>) -> bool {
        self.hooks.needs_frames(program_of(program))
    }

    fn is_ready_for_shot(&self, frame: u32, shot: &Shot) -> bool {
        self.hooks.is_ready_for_shot(frame, shot)
    }
}

/// The project's GPU parts, whatever their type.
type AnyParts = Box<dyn Any + Send>;

/// The project's work on the GPU thread, whatever its type.
///
/// A panic in it reaches the main thread in place of the parts, which stops the
/// project's code there: the GPU still starts, for the pages.
pub struct LiveGpuStart {
    hooks: Box<dyn GpuStartHooks<Parts = AnyParts>>,
    /// Whether a panic is caught. Kept here because only the program's own
    /// thread knows (`code_state`).
    is_panic_caught: bool,
    /// The first panic. Nothing of the project's is called after it.
    panic: Option<Panic>,
}

impl LiveGpuStart {
    fn of<G: GpuStartHooks>(hooks: G) -> LiveGpuStart {
        LiveGpuStart { hooks: Box::new(GpuStartOf(hooks)), is_panic_caught: is_panic_caught(), panic: None }
    }

    /// Calls the project's hooks. `None` for one that panicked, now or before.
    fn call<R>(&mut self, call: impl FnOnce(&mut dyn GpuStartHooks<Parts = AnyParts>) -> R) -> Option<R> {
        if !self.is_panic_caught {
            return Some(call(&mut *self.hooks));
        }
        if self.panic.is_some() {
            return None;
        }
        let result = catch_panic(|| call(&mut *self.hooks));
        result.map_err(|said| self.panic = Some(panic_of(&*said))).ok()
    }
}

impl GpuStartHooks for LiveGpuStart {
    type Parts = Result<AnyParts, Panic>;

    fn thread_started(&mut self) {
        self.call(|hooks| hooks.thread_started());
    }

    fn check_adapter(&mut self, adapter: &wgpu::Adapter) -> Result<(), String> {
        self.call(|hooks| hooks.check_adapter(adapter)).unwrap_or(Ok(()))
    }

    fn device_made(&mut self, device: &wgpu::Device, adapter_line: &str) {
        self.call(|hooks| hooks.device_made(device, adapter_line));
    }

    fn renderer_made(&mut self, renderer: &mut UiRenderer) {
        self.call(|hooks| hooks.renderer_made(renderer));
    }

    fn build_parts(&mut self, gpu: &GpuStartCx<'_>) -> Result<AnyParts, Panic> {
        let parts: Option<AnyParts> = self.call(|hooks| hooks.build_parts(gpu));
        // Taken: a second start of the GPU, on GL, tries them all again.
        parts.ok_or_else(|| self.panic.take().unwrap_or_default())
    }
}

/// The project's `GpuStartHooks`, with its parts' type forgotten.
struct GpuStartOf<G>(G);

impl<G: GpuStartHooks> GpuStartHooks for GpuStartOf<G> {
    type Parts = AnyParts;

    fn thread_started(&mut self) {
        self.0.thread_started();
    }

    fn check_adapter(&mut self, adapter: &wgpu::Adapter) -> Result<(), String> {
        self.0.check_adapter(adapter)
    }

    fn device_made(&mut self, device: &wgpu::Device, adapter_line: &str) {
        self.0.device_made(device, adapter_line);
    }

    fn renderer_made(&mut self, renderer: &mut UiRenderer) {
        self.0.renderer_made(renderer);
    }

    fn build_parts(&mut self, gpu: &GpuStartCx<'_>) -> AnyParts {
        Box::new(self.0.build_parts(gpu))
    }
}
