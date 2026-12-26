//@ edition: 2015
// What only code before edition 2021 has.

/// `std` is in the crate's root there.
macro_rules! size {
    ($of:ty) => {
        $crate::std::mem::size_of::<$of>()
    };
}

mod inner {
    pub fn sizes() -> usize {
        size!(u16) + ::std::mem::size_of::<u8>()
    }
}

fn kind(of: char) -> &'static str {
    match of {
        'A'...'Z' | 'a'...'z' => "letter",
        '0'...'9' => "digit",
        _ => "other",
    }
}

fn main() {
    println!("{} {}", inner::sizes(), size!(u32));
    println!("{} {} {}", kind('B'), kind('7'), kind('_'));
}
