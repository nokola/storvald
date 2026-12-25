// The steps of this have a loop with two ways into it. Only one of them is
// there, which shows when machine code is made: the list has two items at first.

/// The loop starts with the question of the one inside: its first turn has
/// nothing else to do.
#[inline(never)]
fn two_at_first(x: u32) -> u32 {
    let mut sum: u32 = 1;
    let mut left: Vec<u32> = vec![x, 7];
    let mut last: Option<u32> = None;
    for turn in 0..3u32 {
        if turn > 7 {
            last = Some(x);
        }
        while let Some(one) = left.pop() {
            sum = sum.wrapping_mul(17) ^ one;
        }
        if let Some(last) = last {
            sum = sum.wrapping_mul(31) ^ last;
        }
    }
    sum.wrapping_mul(31).wrapping_add(x * 3)
}

fn main() {
    for x in [0, 1, 1000] {
        println!("{}", two_at_first(x));
    }
}
