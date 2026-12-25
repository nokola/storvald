//! Of two macros with one name, a call means the last one before it.

macro_rules! number {
    () => {
        1
    };
}

fn first() -> i32 {
    number!()
}

macro_rules! number {
    () => {
        2
    };
}

fn second() -> i32 {
    number!()
}

macro_rules! say {
    ($text:expr) => {
        println!("first {}", $text);
    };
}

fn said() {
    say!("one");
}

macro_rules! say {
    ($text:expr) => {
        println!("second {}", $text);
    };
}

/// The expansion has a variable, and a macro that names it.
macro_rules! counted {
    ($start:expr) => {
        let count: i32 = $start;
        macro_rules! next {
            () => {
                count + 1
            };
        }
        println!("{}", next!());
    };
}

fn main() {
    println!("{} {}", first(), second());
    said();
    say!("two");
    println!("{}", number!());
    macro_rules! number {
        () => {
            3
        };
    }
    println!("{}", number!());
    macro_rules! number {
        () => {
            4
        };
    }
    println!("{} {}", number!(), { number!() });
    counted!(10);
    counted!(20);
}

macro_rules! number {
    () => {
        5
    };
}

#[allow(dead_code)]
fn last() -> i32 {
    number!()
}
