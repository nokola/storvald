//! A type that a macro is given is complete: `<` after it is a comparison, and
//! `<<` a shift. And `stringify!` in the type of a constant.

macro_rules! scale {
    ($number:ty, $bits:ty, $shift:expr) => {
        1.0 / ((1 as $bits << $shift) as $number)
    };
}

macro_rules! is_less {
    ($value:expr, $as:ty, $than:expr) => {
        $value as $as < $than
    };
}

struct Named<const N: usize>([u8; N]);

impl<const N: usize> Named<N> {
    const fn new(name: &str) -> Named<N> {
        assert!(name.len() == N);
        Named([0; N])
    }
}

macro_rules! length_of_name {
    ($($part:ident).+) => {{
        const NAME: Named<{ stringify!($($part).+).len() }> = Named::new(stringify!($($part).+));
        NAME.0.len()
    }};
}

const TEXT: [u8; stringify!(a+b ,c).len()] = [1; stringify!(a+b ,c).len()];

fn main() {
    println!("{} {}", scale!(f32, u32, 24), scale!(f64, u64, 53));
    println!("{} {}", is_less!(300i32, u8, 45), is_less!(300i32, u16, 45));
    println!("{} {}", length_of_name!(method), length_of_name!(http.request.method));
    println!("{}", TEXT.len());
}
