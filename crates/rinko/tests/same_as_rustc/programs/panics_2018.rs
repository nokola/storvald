//@ edition: 2018
// Before edition 2021 `panic!` and `assert!` with one text and nothing else
// do not look at the braces in it.

macro_rules! fail {
    ($($text:tt)*) => {
        panic!($($text)*)
    };
}

/// A name in braces that nothing has.
fn no_such_name() {
    panic!("{nothing}");
}

fn tried(run: impl FnOnce() + std::panic::UnwindSafe) {
    let message = std::panic::catch_unwind(run).unwrap_err();
    println!("{:?} {:?}", message.downcast_ref::<&str>(), message.downcast_ref::<String>());
}

fn main() {
    std::panic::set_hook(Box::new(|info| print!("{}: ", info.location().unwrap().line())));
    let foo: u32 = std::env::args().count() as u32 + 4;
    tried(no_such_name);
    tried(move || panic!("{foo}"));
    tried(move || panic!("{foo} \"{{\n",));
    tried(|| panic!(r#"{} "{{""#));
    tried(|| panic!("plain"));
    tried(|| panic!());
    tried(move || panic!("{} {foo}", 1));
    tried(move || panic!("{}", foo));
    tried(|| fail!("{foo}"));
    tried(move || fail!("{foo} {}", 2));
    tried(move || assert!(foo == 6, "{foo}"));
    tried(move || assert!(foo == 6, "{foo} {}", foo));
    tried(move || assert!(foo == 6));
    tried(move || debug_assert!(foo == 6, "{foo}"));
    tried(move || assert_eq!(foo, 6, "{foo}"));
    tried(move || unimplemented!("{foo}"));
    if foo == 7 {
        std::process::exit(9);
    }
}
