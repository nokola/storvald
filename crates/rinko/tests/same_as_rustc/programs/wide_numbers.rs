//! Numbers of 128 bits from and to floats: C's functions do that, and each system
//! hands them such a number in another way.

use std::hint::black_box;

fn main() {
    for number in [0, 1, -1, 1 << 24, (1 << 53) + 1, -(1 << 64), 1 << 100, i128::MAX, i128::MIN, i128::MIN + 1] {
        let number: i128 = black_box(number);
        println!("{number}: {:e} {:e}, and back {} {}", number as f32, number as f64, number as f32 as i128, number as f64 as i128);
        let positive: u128 = number as u128;
        println!("{positive}: {:e} {:e}, and back {} {}", positive as f32, positive as f64, positive as f32 as u128, positive as f64 as u128);
    }
    for number in [0.0, -0.9, 1.5, -2.5, 1e20, -1e38, 1e39, f64::MAX, f64::MIN, f64::INFINITY, f64::NEG_INFINITY, f64::NAN] {
        let number: f64 = black_box(number);
        println!("{number:e}: {} {} {} {}", number as i128, number as u128, number as f32 as i128, number as f32 as u128);
    }
}
