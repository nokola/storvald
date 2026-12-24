//@ then: const BY: i32 = 3; => const BY: i32 = 6;
//! Functions of `core::arch` that take a constant: a call may have it among
//! the arguments, and the function has it as a generic parameter.

const BY: i32 = 3;

struct Table;

impl Table {
    const ROW: i32 = 1;
}

#[cfg(target_arch = "x86_64")]
mod vectors {
    use std::arch::x86_64::*;

    use super::{BY, Table};

    const fn order(first: i32, second: i32, third: i32, fourth: i32) -> i32 {
        first | second << 2 | third << 4 | fourth << 6
    }

    fn numbers(vector: __m128i) -> [i32; 4] {
        unsafe { std::mem::transmute(vector) }
    }

    fn shifted<const N: i32>(vector: __m128i) -> __m128i {
        unsafe { _mm_slli_epi32(vector, N) }
    }

    pub fn run() {
        const HERE: i32 = 2;
        unsafe {
            let all: __m128i = _mm_setr_epi32(10, 20, 30, 40);
            println!("{:?}", numbers(_mm_shuffle_epi32(all, 5)));
            println!("{:?}", numbers(_mm_shuffle_epi32::<5>(all)));
            println!("{:?}", numbers(_mm_shuffle_epi32(all, order(3, 2, 1, 0))));
            println!("{:?}", numbers(_mm_shuffle_epi32(all, { 1 + 2 * 4 })));
            println!("{:?}", numbers(_mm_shuffle_epi32(all, { 9 })));
            println!("{:?}", numbers(_mm_slli_epi32(all, BY)));
            println!("{:?}", numbers(_mm_slli_epi32(all, HERE)));
            println!("{:?}", numbers(_mm_srli_epi32(all, Table::ROW)));
            println!("{:?} {:?}", numbers(shifted::<1>(all)), numbers(shifted::<4>(all)));
            println!("{:?}", numbers(_mm_insert_epi16(all, 7, 3)));
            println!("{}", _mm_extract_epi16(_mm_slli_epi16(all, 4), BY - 1));
        }
    }
}

#[cfg(target_arch = "aarch64")]
mod vectors {
    use std::arch::aarch64::*;

    use super::{BY, Table};

    const fn next(lane: i32) -> i32 {
        lane + 1
    }

    fn numbers(vector: uint32x4_t) -> [u32; 4] {
        unsafe { std::mem::transmute(vector) }
    }

    fn shifted<const N: i32>(vector: uint32x4_t) -> uint32x4_t {
        unsafe { vshlq_n_u32(vector, N) }
    }

    pub fn run() {
        const HERE: i32 = 2;
        unsafe {
            let all: uint32x4_t = vld1q_u32([10, 20, 30, 40].as_ptr());
            let others: uint32x4_t = vld1q_u32([50, 60, 70, 80].as_ptr());
            println!("{:?}", numbers(vextq_u32(all, others, 3)));
            println!("{:?}", numbers(vextq_u32::<3>(all, others)));
            // Two of them, and an argument between them.
            println!("{:?}", numbers(vcopyq_laneq_u32(all, 1, others, next(1))));
            println!("{:?}", numbers(vshlq_n_u32(all, BY)));
            println!("{:?}", numbers(vshlq_n_u32(all, HERE)));
            println!("{:?}", numbers(vshrq_n_u32(all, Table::ROW)));
            println!("{:?} {:?}", numbers(shifted::<1>(all)), numbers(shifted::<4>(all)));
            println!("{}", vgetq_lane_u16(vreinterpretq_u16_u32(all), BY - 1));
        }
    }
}

fn main() {
    vectors::run();
}
