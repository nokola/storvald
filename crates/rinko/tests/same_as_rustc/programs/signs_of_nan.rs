// `f64::NAN` is `0.0 / 0.0`. Worked out ahead that has no minus sign, while
// the processor's own division gives it one.

use std::hint::black_box;

const OWN: f64 = 0.0 / 0.0;
const OF_ENDLESS: f32 = f32::INFINITY - f32::INFINITY;
const TIMES: f64 = f64::INFINITY * 0.0;
const REST: f64 = 1.0 % 0.0;
const TURNED: f64 = -OWN;
const ADDED: u64 = (f64::NAN + 1.0).to_bits();
const CALLED: f64 = over(0.0, 0.0);
static KEPT: [f32; 2] = [f32::NAN, -f32::NAN];

const fn over(a: f64, b: f64) -> f64 {
    a / b
}

fn main() {
    println!("{} {} {} {}", f32::NAN.is_sign_negative(), f64::NAN.is_sign_negative(), (-f32::NAN).is_sign_negative(), (-f64::NAN).is_sign_negative());
    println!("{:x} {:x} {:x} {:x}", f32::NAN.to_bits(), f64::NAN.to_bits(), KEPT[0].to_bits(), KEPT[1].to_bits());
    println!("{:x} {:x} {:x} {:x} {:x} {:x} {:x}", OWN.to_bits(), OF_ENDLESS.to_bits(), TIMES.to_bits(), REST.to_bits(), TURNED.to_bits(), ADDED, CALLED.to_bits());
    let mut list: [f64; 4] = [2.0, f64::NAN, -1.0, f64::INFINITY];
    list.sort_by(f64::total_cmp);
    println!("{list:?}");
    // What nobody can know ahead stays the processor's.
    println!("{:x} {:x}", (black_box(0.0f64) / black_box(0.0)).to_bits(), (black_box(0.0f32) * black_box(f32::INFINITY)).to_bits());
}
