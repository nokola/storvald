// What each of std's macros and functions says when it panics, and where.

macro_rules! first_of {
    ($list:expr, $from:expr) => {
        $list[$from..].iter().next().unwrap()
    };
}

macro_rules! as_is {
    ($($what:tt)*) => { $($what)* };
}

fn says(name: &str, work: fn(u32)) {
    print!("{name}: ");
    _ = std::panic::catch_unwind(|| work(std::hint::black_box(5)));
}

fn main() {
    std::panic::set_hook(Box::new(|info| println!("{}:{} {}", info.location().unwrap().line(), info.location().unwrap().column(), info.payload_as_str().unwrap())));
    says("assert", |n| assert!(n == 1 + 1));
    says("assert with a comma", |n| assert!(n < 2,));
    says("assert of a panic", |n| assert!(if n == 5 { panic!() } else { true }));
    says("assert with a text", |n| assert!(n == 2, "a text"));
    says("assert with a number", |n| assert!(n == 2, "not {n}"));
    says("debug_assert", |n| debug_assert!(matches!(n, 1 | 2)));
    says("assert_eq", |n| assert_eq!(n, 1));
    says("assert_ne", |n| assert_ne!(n, 5, "why {}", n));
    says("panic", |_| panic!());
    says("panic with a text", |_| panic!("a text"));
    says("panic with a number", |n| panic!("a text and {n}"));
    says("unreachable", |_| unreachable!());
    says("unreachable with a number", |n| unreachable!("with {}", n));
    says("todo", |_| todo!());
    says("todo with a text", |_| todo!("a text"));
    says("unimplemented", |_| unimplemented!());
    says("unimplemented with a number", |n| unimplemented!("with {n}"));
    says("unwrap", |n| _ = n.checked_sub(9).unwrap());
    says("expect", |n| _ = n.checked_sub(9).expect("a number"));
    says("unwrap an error", |n| _ = Err::<u32, u32>(n).unwrap());
    says("index", |n| println!("{}", [1, 2][n as usize]));
    says("add", |n| println!("{}", n + u32::MAX));
    says("divide", |n| println!("{}", 1 / (n - 5)));
    says("shift", |n| println!("{}", 1u32 << (n * 8)));
    says("negate", |n| println!("{}", -(i32::MIN + n as i32 - 5)));
    says("a sum put into a local", |n| {
        let mut left = n;
        left = left - 6;
        println!("{left}");
    });
    says("a product put into a field", |n| {
        let mut both = (n, n);
        both.1 = both.0 * u32::MAX;
        println!("{both:?}");
    });
    says("a division put into an item", |n| {
        let mut list = [1, 2];
        list[n as usize - 5] = 3 / (n - 5);
        println!("{list:?}");
    });
    says("a negated number put into a local", |n| {
        let mut number = i32::MIN + n as i32;
        number = -(number - 5);
        println!("{number}");
    });
    says("slice", |n| println!("{:?}", &[1, 2, 3][n as usize..]));
    says("slice of text", |n| println!("{}", &"añb"[n as usize - 3..]));
    says("slice in a macro", |n| println!("{}", first_of!([1, 2, 3], n as usize)));
    says("empty in a macro", |n| println!("{}", first_of!([1, 2, 3, 4, 5], n as usize)));
    says("on lines of their own", |n| {
        as_is!(
            println!(
                "{:?}",
                [n, 2]
                    .iter()
                    .find(|one| **one > 9)
                    .unwrap()
            )
        )
    });
    says("two in a row", |n| println!("{}", n.checked_add(1).unwrap().checked_sub(9).unwrap()));
    says("borrow", |n| {
        let cell = std::cell::RefCell::new(n);
        let _first = cell.borrow_mut();
        println!("{}", cell.borrow());
    });
}
