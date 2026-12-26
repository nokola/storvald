use std::any::Any;
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::sync::Mutex;

use super::*;
use crate::message::DataKind;
use crate::test_code::*;

/// For each test in which something panics: there is one hook that hears of
/// it, and each such test sets its own.
pub static ONE_AT_A_TIME: Mutex<()> = Mutex::new(());

fn call(program: &Program, name: &str) -> i32 {
    call_at(program.function(name).unwrap())
}

pub fn call_at(address: usize) -> i32 {
    // SAFETY: every function of these tests is of this shape.
    let function: extern "C-unwind" fn() -> i32 = unsafe { mem::transmute(address) };
    function()
}

#[test]
fn a_swap_takes_effect_at_the_next_call_and_keeps_the_address() {
    let mut program: Program = Program::new().unwrap();
    let main: Function = Asm::new().call(function("seven")).plus(1).end("main");
    program.apply(change(vec![main, Asm::new().number(7).end("seven")], vec![])).unwrap();
    assert_eq!(call(&program, "main"), 8);

    let addresses = [program.function("main"), program.function("seven")];
    program.apply(change(vec![Asm::new().number(70).end("seven")], vec![])).unwrap();
    assert_eq!(call(&program, "main"), 71);
    assert_eq!([program.function("main"), program.function("seven")], addresses);
}

#[test]
fn a_static_keeps_its_value_until_it_would_begin_with_another() {
    let mut program: Program = Program::new().unwrap();
    let count: Function = Asm::new().add_to(data("COUNT"), 1).load(data("COUNT")).end("count");
    let count_static: Data = made_by("COUNT", DataKind::Static, "init of COUNT");
    program.apply(change(vec![count.clone(), writes("init of COUNT", 5)], vec![count_static.clone()])).unwrap();
    assert_eq!([call(&program, "count"), call(&program, "count")], [6, 7]);

    // All of it again, and the function that makes the value looks different:
    // it still makes 5.
    let init: Function = Asm::new().keep_arg().number(2).plus(3).store_at_kept_arg().end("init of COUNT");
    program.apply(change(vec![count, init], vec![count_static])).unwrap();
    assert_eq!(call(&program, "count"), 8);

    program.apply(change(vec![writes("init of COUNT", 100)], vec![])).unwrap();
    assert_eq!(call(&program, "count"), 101);

    program.apply(Change { kept: vec!["COUNT".into()], ..change(vec![writes("init of COUNT", 200)], vec![]) }).unwrap();
    assert_eq!(call(&program, "count"), 102);
}

#[test]
fn a_static_of_another_size_gets_new_memory_and_its_users_follow() {
    let mut program: Program = Program::new().unwrap();
    let count: Function = Asm::new().add_to(data("COUNT"), 1).load(data("COUNT")).end("count");
    program.apply(change(vec![count, writes("init", 5)], vec![made_by("COUNT", DataKind::Static, "init")])).unwrap();
    assert_eq!(call(&program, "count"), 6);
    let address: usize = program.known.data[&"COUNT".into()].address;

    program.apply(change(vec![], vec![Data { bytes: vec![0; 8].into(), ..made_by("COUNT", DataKind::Static, "init") }])).unwrap();
    assert_ne!(program.known.data[&"COUNT".into()].address, address);
    assert_eq!([call(&program, "count"), call(&program, "count")], [6, 7]);
}

/// `const fn size() -> i32`, `const AREA: i32 = size() + 1`, and a function
/// that reads `AREA`. Only `size` is sent again.
#[test]
fn a_constant_is_made_again_when_a_function_it_calls_changes() {
    let mut program: Program = Program::new().unwrap();
    let init: Function = Asm::new().keep_arg().call(function("size")).plus(1).store_at_kept_arg().end("init of AREA");
    let area: Function = Asm::new().load(data("AREA")).end("area");
    program.apply(change(vec![init, area, Asm::new().number(3).end("size")], vec![made_by("AREA", DataKind::Constant, "init of AREA")])).unwrap();
    assert_eq!([call(&program, "area"), call(&program, "size")], [4, 3]);
    program.apply(change(vec![Asm::new().number(30).end("size")], vec![])).unwrap();
    assert_eq!([call(&program, "area"), call(&program, "size")], [31, 30]);
}

/// `size` is sent again, and a function it calls is not: that one calls the
/// system.
#[test]
fn a_constant_is_made_again_with_a_function_that_stays_and_calls_the_system() {
    let mut program: Program = Program::new().unwrap();
    let init: Function = Asm::new().keep_arg().call(function("size")).store_at_kept_arg().end("init of AREA");
    let stays: Function = Asm::new().call(foreign(if cfg!(windows) { "GetCurrentProcessId" } else { "getpid" })).end("process");
    let functions: Vec<Function> = vec![init, stays, Asm::new().call(function("process")).end("size"), Asm::new().load(data("AREA")).end("area")];
    program.apply(change(functions, vec![made_by("AREA", DataKind::Constant, "init of AREA")])).unwrap();
    program.apply(change(vec![Asm::new().call(function("process")).plus(1).end("size")], vec![])).unwrap();
    assert_eq!(call(&program, "area") as u32, std::process::id() + 1);
}

/// `B` is made with `A`, and `C` with `B`; they are sent in the wrong order.
#[test]
fn a_constant_is_made_after_those_it_is_made_with() {
    let mut program: Program = Program::new().unwrap();
    let one_more = |of: &str, name: &str| Asm::new().keep_arg().load(data(of)).plus(1).store_at_kept_arg().end(name);
    let functions: Vec<Function> = vec![writes("init of A", 1), one_more("A", "init of B"), one_more("B", "init of C"), Asm::new().load(data("C")).end("c")];
    let constants = ["C", "A", "B"].map(|name| made_by(name, DataKind::Constant, &format!("init of {name}")));
    program.apply(change(functions, constants.into())).unwrap();
    assert_eq!(call(&program, "c"), 3);
    program.apply(change(vec![writes("init of A", 10)], vec![])).unwrap();
    assert_eq!(call(&program, "c"), 12);
}

/// `ALL` is made with `PAGES`, a static: `static ALL: Pages = Pages { list: PAGES }`.
#[test]
fn a_static_is_made_with_the_new_value_of_another() {
    let _alone = ONE_AT_A_TIME.lock().unwrap_or_else(|why| why.into_inner());
    let mut program: Program = Program::new().unwrap();
    let init_all: Function = Asm::new().keep_arg().load(data("PAGES")).plus(1).store_at_kept_arg().end("init of ALL");
    let reads = |name: &str, end: &str| Asm::new().load(data(name)).end(end);
    let statics = ["ALL", "PAGES"].map(|name| made_by(name, DataKind::Static, &format!("init of {name}")));
    program.apply(change(vec![writes("init of PAGES", 1), init_all, reads("ALL", "all"), reads("PAGES", "pages")], statics.clone().into())).unwrap();
    assert_eq!([call(&program, "all"), call(&program, "pages")], [2, 1]);
    // With the function alone, and with both statics sent again.
    program.apply(change(vec![writes("init of PAGES", 10)], vec![])).unwrap();
    assert_eq!([call(&program, "all"), call(&program, "pages")], [11, 10]);
    program.apply(change(vec![writes("init of PAGES", 20)], statics.into())).unwrap();
    assert_eq!([call(&program, "all"), call(&program, "pages")], [21, 20]);

    // A later value can't be made: none of it is in.
    let bad: Function = Asm::new().keep_arg().load(data("PAGES")).refuse("why", 7).end("init of BAD");
    let why_not: String = program.apply(change(vec![writes("init of PAGES", 30), bad], vec![text("why", "no luck"), made_by("BAD", DataKind::Static, "init of BAD")])).unwrap_err();
    assert!(why_not.starts_with("`BAD` has no value: no luck"), "{why_not}");
    assert_eq!([call(&program, "all"), call(&program, "pages")], [21, 20]);
}

/// `KEY` is the address of a function that reads `COPY`, which is made of
/// `KEY`: a `thread_local!` whose value uses it in its own `Drop`.
#[test]
fn a_constant_does_not_wait_for_what_a_function_uses_that_it_only_names() {
    let mut program: Program = Program::new().unwrap();
    let init_key: Function = Asm::new().keep_arg().store_address_at_kept_arg(function("copy")).end("init of KEY");
    let init_copy: Function = Asm::new().keep_arg().load(data("KEY")).store_at_kept_arg().end("init of COPY");
    let key: Data = Data { bytes: vec![0; 8].into(), align: 8, ..made_by("KEY", DataKind::Constant, "init of KEY") };
    let functions: Vec<Function> = vec![init_key, init_copy, Asm::new().load(data("COPY")).end("copy")];
    program.apply(change(functions, vec![key, made_by("COPY", DataKind::Constant, "init of COPY")])).unwrap();
    assert_eq!(call(&program, "copy"), program.function("copy").unwrap() as i32);
}

#[test]
fn a_table_is_written_over_in_place() {
    let mut program: Program = Program::new().unwrap();
    let functions: Vec<Function> = vec![Asm::new().call_first_of(data("table")).end("main"), Asm::new().number(1).end("one"), Asm::new().number(2).end("two")];
    program.apply(change(functions, vec![table("table", &[function("one")])])).unwrap();
    assert_eq!(call(&program, "main"), 1);
    let address: usize = program.known.data[&"table".into()].address;

    program.apply(change(vec![], vec![table("table", &[function("two"), function("one")])])).unwrap();
    assert_eq!(call(&program, "main"), 2);
    assert_eq!(program.known.data[&"table".into()].address, address);

    let too_long: Vec<Target> = vec![function("one"); 40];
    let why_not: String = program.apply(change(vec![], vec![table("table", &too_long)])).unwrap_err();
    assert_eq!(why_not, "`table` has too many new functions: start the program again");
    assert_eq!(call(&program, "main"), 2);
}

#[test]
fn a_refused_change_changes_nothing() {
    let _alone = ONE_AT_A_TIME.lock().unwrap_or_else(|why| why.into_inner());
    let mut program: Program = Program::new().unwrap();
    let main: Function = Asm::new().call(function("seven")).end("main");
    let seven_static: Data = made_by("SEVEN", DataKind::Static, "init");
    program.apply(change(vec![main, writes("init", 7), Asm::new().load(data("SEVEN")).end("seven")], vec![seven_static, table("table", &[function("seven")])])).unwrap();

    // Each time with changes that could go in, and one that can't.
    let refused = |program: &mut Program, bad: Function, data: Vec<Data>| program.apply(change(vec![Asm::new().number(8).end("seven"), writes("init", 9), bad], data)).unwrap_err();
    let calls = |to: Target| Asm::new().call(to).end("new");
    assert_eq!(refused(&mut program, calls(function("nowhere")), vec![]), "there is no live function `nowhere`");
    assert_eq!(refused(&mut program, calls(data("NOTHING")), vec![]), "there is no live data `NOTHING`");
    assert_eq!(refused(&mut program, calls(Target::Compiled("_RNvC1a1b".into())), vec![]), "there is no compiled function or static `_RNvC1a1b`");
    assert_eq!(refused(&mut program, calls(Target::ForeignStatic("no_such_static".into())), vec![]), "there is no static in the system's libraries `no_such_static`");

    static REPORTED: Mutex<Vec<Panic>> = Mutex::new(Vec::new());
    crate::panics::watch(|panic| REPORTED.lock().unwrap().push(panic));
    let panics: Function = Asm::new().refuse("why", 7).end("init of BAD");
    let bad: Vec<Data> = vec![text("why", "no luck"), made_by("BAD", DataKind::Constant, "init of BAD"), table("table", &[function("main")])];
    assert_eq!(refused(&mut program, panics, bad), "`BAD` has no value: no luck (init of BAD.rs:11)");
    assert!(!REPORTED.lock().unwrap().iter().any(|panic| panic.message == "no luck"), "a value that can't be made is no panic of the program");

    assert_eq!(call(&program, "main"), 7);
    assert_eq!(program.known.functions.len(), 3);
    assert_eq!((program.function("new"), program.function("init of BAD")), (None, None));
    // SAFETY: the table has one word, the function's address.
    let in_table: usize = unsafe { *ptr::with_exposed_provenance::<usize>(program.known.data[&"table".into()].address) };
    assert_eq!(Some(in_table), program.function("seven"));
}

#[test]
fn a_panic_passes_live_code_and_is_caught_above_it() {
    let _alone = ONE_AT_A_TIME.lock().unwrap_or_else(|why| why.into_inner());
    let mut program: Program = Program::new().unwrap();
    let functions: Vec<Function> = vec![Asm::new().call(function("middle")).end("outer"), Asm::new().call(function("inner")).end("middle"), Asm::new().refuse("why", 9).end("inner")];
    program.apply(change(functions, vec![text("why", "it's empty")])).unwrap();
    // A later version is a later entry in the system's table.
    program.apply(change(vec![Asm::new().plus(1).call(function("inner")).end("middle")], vec![])).unwrap();

    static REPORTED: Mutex<Vec<Panic>> = Mutex::new(Vec::new());
    crate::panics::watch(|panic| REPORTED.lock().unwrap().push(panic));
    let caught = catch_unwind(AssertUnwindSafe(|| call(&program, "outer"))).unwrap_err();
    assert_eq!(caught.downcast_ref::<String>().unwrap(), "it's empt");

    let reported: Vec<Panic> = mem::take(&mut REPORTED.lock().unwrap());
    let panic: &Panic = reported.iter().find(|panic| panic.message == "it's empt").unwrap();
    assert_eq!((panic.file.as_str(), panic.line), ("inner.rs", 11));
    let calls: Vec<(&str, &str, u32)> = panic.calls.iter().map(|(name, file, line)| (name.as_str(), file.as_str(), *line)).collect();
    assert_eq!(calls, [("inner", "inner.rs", 11), ("middle", "middle.rs", 11), ("outer", "outer.rs", 11)]);
}

/// `outer` keeps two numbers on its stack and hands the address of a pair, 9
/// and 3, to `inner`, which holds the second of it. Each drop appends its number to `DROPPED`. A 0
/// stands for a value that is not there.
#[test]
fn a_panic_drops_what_the_functions_on_its_way_hold() {
    let _alone = ONE_AT_A_TIME.lock().unwrap_or_else(|why| why.into_inner());
    let mut program: Program = Program::new().unwrap();
    let outer = |second: i32| {
        let holds: Asm = Asm::new().keep(1, 32).keep(second, 36).call(function("nothing")).then_drops("drop", 36, None, None);
        holds.first_arg_is_address_of("THREE").call(function("inner")).then_drops("drop", 32, None, None).then_drops("drop", 36, None, Some(36)).end("outer")
    };
    let inner: Function = Asm::new().keep_arg().refuse("why", 3).then_drops("drop", 32, Some(4), None).end("inner");
    let functions: Vec<Function> = vec![outer(2), inner, Asm::new().end("nothing"), Asm::new().keep_arg().append_to("DROPPED").end("drop"), Asm::new().load(data("DROPPED")).end("dropped")];
    let [three, dropped] = [([9, 3], "THREE"), ([0, 0], "DROPPED")].map(|(values, name)| Data { bytes: values.map(i32::to_ne_bytes).concat().into(), init: None, ..made_by(name, DataKind::Static, "") });
    program.apply(change(functions, vec![three, dropped, text("why", "why")])).unwrap();
    crate::panics::watch(|_| ());
    catch_unwind(AssertUnwindSafe(|| call(&program, "outer"))).unwrap_err();
    assert_eq!(call(&program, "dropped"), 321);

    program.apply(change(vec![outer(0), Asm::new().keep_arg().append_to("DROPPED").append_to("DROPPED").end("drop")], vec![])).unwrap();
    catch_unwind(AssertUnwindSafe(|| call(&program, "outer"))).unwrap_err();
    assert_eq!(call(&program, "dropped"), 3_213_311);
}

#[test]
fn a_broken_list_of_drops_refuses_the_change() {
    let mut program: Program = Program::new().unwrap();
    let drops = |to: &str| Asm::new().call(function("main")).then_drops(to, 32, None, None).end("main");
    assert_eq!(program.apply(change(vec![drops("nowhere")], vec![])).unwrap_err(), "there is no live function `nowhere`");
    let mut broken: Function = drops("main");
    broken.at_panic.drops[0].then = Some(0);
    assert_eq!(program.apply(change(vec![broken.clone()], vec![])).unwrap_err(), "the list of what a panic drops is broken");
    broken.at_panic.calls.clear();
    assert_eq!(program.apply(change(vec![broken], vec![])).unwrap_err(), "a list of drops that no call needs");
}

type Payload = Box<dyn Any + Send>;

/// The way of a panic that live code catches: `rinko_catch` calls live code,
/// then a live function with what it caught, which that one hands to
/// `rinko_caught`.
#[test]
fn live_code_catches_with_the_players_own_functions() {
    let _alone = ONE_AT_A_TIME.lock().unwrap_or_else(|why| why.into_inner());
    unsafe fn caught(to: *mut Option<Payload>, payload: *mut u8) {
        let take: usize = crate::helpers::find("rinko_caught").unwrap().address;
        // SAFETY: that is the helper's shape, and `to` is the test's.
        unsafe { *to = Some(mem::transmute::<usize, unsafe fn(*mut u8) -> Payload>(take)(payload)) };
    }

    let mut program: Program = Program::new().unwrap();
    program.apply(change(vec![Asm::new().refuse("why", 2).end("main"), Asm::new().number(3).end("three")], vec![text("why", "no")])).unwrap();
    // SAFETY: that is the helper's shape.
    let catch: unsafe extern "C-unwind" fn(usize, *mut Option<Payload>, usize) -> i32 = unsafe { mem::transmute(crate::helpers::find("rinko_catch").unwrap().address) };
    let caught: usize = caught as *const () as usize;
    let mut payload: Option<Payload> = None;
    // SAFETY: neither live function looks at its argument.
    assert_eq!(unsafe { catch(program.function("three").unwrap(), &mut payload, caught) }, 0);
    assert!(payload.is_none());
    // SAFETY: as above.
    assert_eq!(unsafe { catch(program.function("main").unwrap(), &mut payload, caught) }, 1);
    assert_eq!(payload.unwrap().downcast_ref::<String>().unwrap(), "no");
    assert!(!std::thread::panicking());
}

/// `std::panic::set_hook` and `take_hook` in live code.
#[test]
fn the_programs_own_hook_runs_beside_the_players() {
    let _alone = ONE_AT_A_TIME.lock().unwrap_or_else(|why| why.into_inner());
    static HEARD: Mutex<Vec<&str>> = Mutex::new(Vec::new());
    let heard_after_a_panic = || {
        catch_unwind(|| panic!("for the hooks")).unwrap_err();
        mem::take(&mut *HEARD.lock().unwrap())
    };
    crate::panics::watch(|_| HEARD.lock().unwrap().push("player"));
    crate::panics::rinko_set_hook(Box::new(|_| HEARD.lock().unwrap().push("program")));
    assert_eq!(heard_after_a_panic(), ["player", "program"]);
    // What most programs do: their own, then the one from before.
    let before = crate::panics::rinko_take_hook();
    crate::panics::rinko_set_hook(Box::new(move |info| {
        HEARD.lock().unwrap().push("new");
        before(info);
    }));
    assert_eq!(heard_after_a_panic(), ["player", "new", "program"]);
    drop(crate::panics::rinko_take_hook());
    assert_eq!(heard_after_a_panic(), ["player"]);
}

#[test]
fn each_thread_has_its_own_copy_of_a_thread_local() {
    let mut program: Program = Program::new().unwrap();
    // `add dword [rax], 1` and `mov eax, [rax]` on the address it gives.
    let count: Function = Asm::new().first_arg_is_address_of("COPY").call(foreign("rinko_thread_local")).bytes(&[0x83, 0x00, 0x01, 0x8b, 0x00]).end("count");
    let mut copy: Data = table("COPY", &[function("fill"), function("fill"), function("fill")]);
    copy.kind = DataKind::ThreadLocal;
    copy.links.drain(..2);
    copy.bytes = [4_u64, 4, 0].map(u64::to_ne_bytes).concat().into();
    program.apply(change(vec![count, writes("fill", 50)], vec![copy])).unwrap();
    assert_eq!([call(&program, "count"), call(&program, "count")], [51, 52]);
    let count: usize = program.function("count").unwrap();
    assert_eq!(std::thread::spawn(move || call_at(count)).join().unwrap(), 51);
    assert_eq!(call(&program, "count"), 53);
}

/// `value` reads the constant `VALUE`, which is another in each change. A
/// thread stays in the first version of `other` all the time, and a hundred
/// functions never change.
#[test]
fn a_thousand_changes_take_no_more_memory_than_a_few() {
    let _alone = ONE_AT_A_TIME.lock().unwrap_or_else(|why| why.into_inner());
    let mut program: Program = Program::new().unwrap();
    let constant: Data = made_by("VALUE", DataKind::Constant, "init of VALUE");
    let value = |plus: i8| Asm::new().load(data("VALUE")).plus(plus).end("value");
    let numbers = ["TURNS", "IS_OVER"].map(|name| Data { init: None, ..made_by(name, DataKind::Static, "") });
    let mut functions: Vec<Function> = (0..100).map(|number| Asm::new().number(number).end(&format!("number {number}"))).collect();
    functions.extend([value(0), writes("init of VALUE", 0), Asm::new().loop_until_over().end("other"), Asm::new().add_to(data("IS_OVER"), 1).end("end other")]);
    functions.push(Asm::new().call(function("inner")).end("outer"));
    functions.push(Asm::new().refuse("why", 3).end("inner"));
    program.apply(change(functions, [constant, text("why", "why")].into_iter().chain(numbers).collect())).unwrap();
    let other: usize = program.function("other").unwrap();
    let other = std::thread::spawn(move || call_at(other));

    let mut code_bytes: Vec<usize> = Vec::new();
    let data_before: usize = program.memory.data_bytes();
    for number in 1..=1000 {
        let of_other: Function = Asm::new().number(number).end("other");
        program.apply(change(vec![value((number % 2) as i8), writes("init of VALUE", number), of_other], vec![])).unwrap();
        assert_eq!([call(&program, "value"), call(&program, "other")], [number + number % 2, number]);
        code_bytes.push(program.regions.size_bytes());
    }
    if crate::threads::CAN_LOOK {
        // Not after each change: a stack can hold an old address for a while,
        // and its region waits for a later change.
        assert!(code_bytes.chunks(100).all(|some| some.iter().min() <= Some(&(6 << 16))), "{code_bytes:?}");
    }
    // 4 bytes for each value: an address of it can be anywhere.
    assert!(program.memory.data_bytes() - data_before <= 4 * 1000 + 32);

    for number in 0..100 {
        assert_eq!(call(&program, &format!("number {number}")), number);
    }
    // The thread comes back out of code that was replaced a thousand times.
    call(&program, "end other");
    other.join().unwrap();
    // The system's tables fit what lies there now.
    static REPORTED: Mutex<Vec<Panic>> = Mutex::new(Vec::new());
    crate::panics::watch(|panic| REPORTED.lock().unwrap().push(panic));
    catch_unwind(AssertUnwindSafe(|| call(&program, "outer"))).unwrap_err();
    let names: Vec<String> = REPORTED.lock().unwrap().iter().flat_map(|panic| &panic.calls).map(|(name, ..)| name.clone()).collect();
    assert_eq!(names, ["inner", "outer"]);
}

/// Its statics begin with their first values again.
#[test]
fn another_program_can_have_all_code_there_is() {
    let _alone = ONE_AT_A_TIME.lock().unwrap_or_else(|why| why.into_inner());
    let mut first: Program = Program::new().unwrap();
    let main: Function = Asm::new().call(function("seven")).end("main");
    first.apply(change(vec![main, writes("init", 7), Asm::new().load(data("SEVEN")).end("seven")], vec![made_by("SEVEN", DataKind::Static, "init"), table("table", &[function("seven")])])).unwrap();
    first.apply(change(vec![writes("init", 8)], vec![])).unwrap();
    first.apply(change(vec![Asm::new().number(9).end("nine")], vec![])).unwrap();
    assert_eq!((call(&first, "main"), first.change_count()), (8, 3));

    let mut second: Program = Program::new().unwrap();
    second.apply(first.whole()).unwrap();
    assert_eq!((call(&second, "main"), call(&second, "nine"), second.change_count()), (8, 9, 1));
}

/// Two that call the same one have the same stand-in.
#[test]
fn a_c_function_that_is_nowhere_stops_only_who_calls_it() {
    let _alone = ONE_AT_A_TIME.lock().unwrap_or_else(|why| why.into_inner());
    static REPORTED: Mutex<Vec<Panic>> = Mutex::new(Vec::new());
    crate::panics::watch(|panic| REPORTED.lock().unwrap().push(panic));
    let mut program: Program = Program::new().unwrap();
    let calls = |c_function: &str, name: &str| Asm::new().call(foreign(c_function)).end(name);
    program.apply(change(vec![Asm::new().number(7).end("seven"), calls("no_such_call", "one"), calls("no_such_call", "two"), calls("nor_this", "three")], vec![])).unwrap();
    assert_eq!(call(&program, "seven"), 7);

    for (name, c_function) in [("one", "no_such_call"), ("two", "no_such_call"), ("three", "nor_this")] {
        catch_unwind(AssertUnwindSafe(|| call(&program, name))).unwrap_err();
        let panic: Panic = REPORTED.lock().unwrap().pop().unwrap();
        assert_eq!((panic.file, panic.line), (format!("{name}.rs"), 11));
        // Behind it are the libraries that did not load: another test asks for
        // one.
        assert_eq!(panic.message.lines().next(), Some(crate::missing::text(c_function).as_str()));
    }
}

#[test]
#[cfg(windows)]
fn a_library_is_loaded_for_live_code_that_links_to_it() {
    let _alone = ONE_AT_A_TIME.lock().unwrap_or_else(|why| why.into_inner());
    let mut program: Program = Program::new().unwrap();
    let check = |libraries: Vec<Name>| change(vec![Function { libraries, ..Asm::new().call(foreign("WinHttpCheckPlatform")).end("check") }], vec![]);
    assert_eq!(crate::links::find_foreign("WinHttpCheckPlatform", &[]), None);

    program.apply(check(vec!["no_such_library.dll".into()])).unwrap();
    let panic: Box<dyn Any + Send> = catch_unwind(AssertUnwindSafe(|| call(&program, "check"))).unwrap_err();
    let text: &String = panic.downcast_ref().unwrap();
    assert!(text.contains("`WinHttpCheckPlatform`\nthe system did not load `no_such_library.dll`: "), "{text}");

    program.apply(check(vec!["no_such_library.dll".into(), "winhttp.dll".into()])).unwrap();
    assert_eq!(call(&program, "check"), 1);
}

/// The system's libraries are too far away for a 4-byte distance.
#[test]
fn a_call_reaches_the_systems_libraries() {
    let mut program: Program = Program::new().unwrap();
    let name: &str = if cfg!(windows) { "GetCurrentProcessId" } else { "getpid" };
    program.apply(change(vec![Asm::new().call(foreign(name)).end("process")], vec![])).unwrap();
    assert_eq!(call(&program, "process") as u32, std::process::id());
}
