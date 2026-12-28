//! The project's types as TurboDot's own ones, and back, where the project's
//! code calls into TurboDot.
//!
//! Needed so a generic function of TurboDot's (`Program::new`,
//! `Host::with_page`) that the project calls with its own types does its work
//! in compiled code: Rinko then makes a few lines from source in place of half
//! the crate, and a panic on the way puts back what was taken out.

use std::mem::ManuallyDrop;
use std::path::PathBuf;

use super::LiveApp;
use super::app::{CallIn, with_no_functions};
use crate::app::{App, AppHost};
use crate::page::{Host, PageObject, Request, call_as};
use crate::pages::PageId;
use crate::{Built, Program, Waker};

/// `from`, taken as a `To`: a `Program<AppState>` as a `Program<LiveApp>`.
///
/// # Safety
///
/// `From` and `To` are one type for two states, and that type holds its state
/// behind a pointer (each one used here is in a test of `same_layout!`). Or
/// they are functions that take such types.
pub(super) unsafe fn same_bytes<From, To>(from: From) -> To {
    let from: ManuallyDrop<From> = ManuallyDrop::new(from);
    assert!(size_of::<From>() == size_of::<To>() && align_of::<From>() == align_of::<To>(), "one type is the same bytes for each state");
    // SAFETY: the same bytes, by the caller's word, and `from` is not used or
    // dropped after this.
    unsafe { std::ptr::read((&raw const from).cast::<To>()) }
}

/// `program`, with its state's type forgotten.
pub(super) fn live_program<A: App>(program: Program<A>) -> Program<LiveApp> {
    // SAFETY: `Program` holds its state in a `Box`.
    unsafe { same_bytes(program) }
}

/// `live_program`, for a program that is used and not taken.
pub(crate) fn live_program_mut<A: App>(program: &mut Program<A>) -> &mut Program<LiveApp> {
    // SAFETY: a reference to a `Program`.
    unsafe { same_bytes(program) }
}

/// `live_program_mut`, for a program that is only read.
pub(crate) fn live_program_ref<A: App>(program: &Program<A>) -> &Program<LiveApp> {
    // SAFETY: a reference to a `Program`.
    unsafe { same_bytes(program) }
}

/// `Program::on_first_page` for the project's state, in compiled code.
pub(crate) fn program_on<A: App>(built: &'static Built, app: Box<A>, first: Box<dyn PageObject<A>>, page_folder: Option<PathBuf>, waker: Waker) -> Program<A> {
    // SAFETY: a box, a box of a page, and a `Program`: `same_bytes`' own cases.
    unsafe { same_bytes(live_program_on(built, same_bytes(app), same_bytes(first), page_folder, waker)) }
}

fn live_program_on(built: &'static Built, app: Box<LiveApp>, first: Box<dyn PageObject<LiveApp>>, page_folder: Option<PathBuf>, waker: Waker) -> Program<LiveApp> {
    with_no_functions(|| Program::on_first_page(built, app, first, page_folder, waker))
}

/// A call into a live page. Returns whether the page is of the type it is for.
type LiveCall<'a> = dyn FnMut(&mut dyn PageObject<LiveApp>, &mut Host<'_, LiveApp>) -> bool + 'a;

/// `call` for a page of any type and with TurboDot's own state type. Runs once.
fn live_call<A: 'static, P: 'static>(call: impl FnOnce(&mut P, &mut Host<'_, A>)) -> impl FnMut(&mut dyn PageObject<LiveApp>, &mut Host<'_, LiveApp>) -> bool {
    let mut call = Some(call_as::<A, P>(call));
    move |page, host| {
        // SAFETY: references to a page and to a `Host`, which holds the state
        // behind pointers.
        let (page, host): (&mut dyn PageObject<A>, &mut Host<'_, A>) = unsafe { (same_bytes(page), same_bytes(host)) };
        call.take().is_some_and(|call| call(page, host))
    }
}

/// `Host::call_other_page` for the project's state, in compiled code.
pub(crate) fn call_other_page<A: 'static, P: 'static>(host: &mut Host<'_, A>, id: PageId, call: impl FnOnce(&mut P, &mut Host<'_, A>)) -> bool {
    // SAFETY: a reference to a `Host`.
    call_other_live_page(unsafe { same_bytes(host) }, id, &mut live_call(call))
}

fn call_other_live_page(host: &mut Host<'_, LiveApp>, id: PageId, call: &mut LiveCall<'_>) -> bool {
    host.call_other_object(id, call)
}

/// `AppHost::call_page` for the project's state, in compiled code.
pub(crate) fn call_page_from_app<A: 'static, P: 'static>(host: &mut AppHost<'_, A>, id: PageId, call: impl FnOnce(&mut P, &mut Host<'_, A>)) -> bool {
    // SAFETY: a reference to an `AppHost`.
    call_live_page_from_app(unsafe { same_bytes(host) }, id, &mut live_call(call))
}

fn call_live_page_from_app(host: &mut AppHost<'_, LiveApp>, id: PageId, call: &mut LiveCall<'_>) -> bool {
    host.call_object(id, call)
}

/// `Program::call_page_as` for the project's state, in compiled code.
pub(crate) fn call_page_from_program<A: App, P: 'static>(program: &mut Program<A>, id: PageId, call: impl FnOnce(&mut P, &mut Host<'_, A>)) -> bool {
    let _call: CallIn = CallIn::from::<A>();
    call_live_page_from_program(live_program_mut(program), id, &mut live_call(call))
}

fn call_live_page_from_program(program: &mut Program<LiveApp>, id: PageId, call: &mut LiveCall<'_>) -> bool {
    program.call_object(id, call)
}

/// `Program::carry_out` for the project's state, in compiled code.
pub(crate) fn carry_out<A: App>(program: &mut Program<A>, request: Request<A>) {
    let _call: CallIn = CallIn::from::<A>();
    // SAFETY: a `Request`, which holds pages in boxes.
    carry_out_live(live_program_mut(program), unsafe { same_bytes(request) });
}

fn carry_out_live(program: &mut Program<LiveApp>, request: Request<LiveApp>) {
    program.carry_out_body(request);
}

/// Drops all of `program` but its state, in compiled code.
///
/// WARNING: for `Program`'s own `drop` alone: nothing may use the program
/// afterwards.
pub(crate) fn drop_own_parts<A>(program: &mut Program<A>) {
    // SAFETY: a reference to a `Program`.
    drop_own_parts_of_live(unsafe { same_bytes(program) });
}

fn drop_own_parts_of_live(program: &mut Program<LiveApp>) {
    // SAFETY: the program is being dropped, once.
    unsafe { program.drop_own_parts() };
}
