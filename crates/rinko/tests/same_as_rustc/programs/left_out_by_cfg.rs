//! What a `cfg` takes out of a list, also when the list goes through a macro.

trait Say {
    fn say(&self) -> &'static str;
}

struct One;
struct Two;

impl Say for One {
    fn say(&self) -> &'static str {
        "one"
    }
}

impl Say for Two {
    fn say(&self) -> &'static str {
        "two"
    }
}

macro_rules! call {
    ($called:ident, $($given:expr),+) => {
        $called($($given),+)
    };
}

fn sum(one: u32, two: u32) -> u32 {
    one * 10 + two
}

fn main() {
    let all: Vec<Box<dyn Say>> = vec![#[cfg(any())] Box::new(Three), Box::new(One), #[cfg(all())] Box::new(Two), #[cfg(any())] Box::new(Three)];
    println!("{} {:?}", all.len(), all.iter().map(|one| one.say()).collect::<Vec<_>>());
    println!("{:?}", [#[cfg(any())] 1, 2, #[cfg(all())] 3]);
    println!("{}", call!(sum, #[cfg(any())] "none", 1, #[cfg(all())] 2));
}
