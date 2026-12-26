//! `include_bytes!` where the length of its file counts.

/// Read as larger numbers, which need such an address.
#[repr(C, align(16))]
struct Aligned<T: ?Sized>(T);

static ALIGNED: &Aligned<[u8]> = &Aligned(*include_bytes!("short.bin"));

const LENGTH: usize = include_bytes!("short.bin").len();
const WHOLE: [u8; LENGTH] = *include_bytes!("short.bin");
const SLICE: &[u8] = &*include_bytes!("short.bin");
const START: &[u8] = include_bytes!("short.bin").first_chunk::<4>().unwrap().as_slice();

/// `!` is 33.
static AS_LONG_AS_ITS_FIRST_BYTE: [u8; include_bytes!("short.bin")[0] as usize] = [1; 33];

struct Shaders {
    all: &'static [u8],
    half: [u8; LENGTH / 2],
}

fn sum(bytes: &[u8]) -> u32 {
    bytes.iter().map(|byte| *byte as u32).sum()
}

fn main() {
    println!("{} {}", sum(&ALIGNED.0), &ALIGNED.0 as *const [u8] as *const u8 as usize % 16);
    println!("{LENGTH} {} {} {START:?}", sum(&WHOLE), sum(SLICE));
    println!("{}", AS_LONG_AS_ITS_FIRST_BYTE.len());

    let (long, short) = (include_bytes!("long.bin"), include_bytes!("short.bin"));
    println!("{} {} {} {}", long.len(), short.len(), sum(long), sum(short));
    println!("{} {}", include_bytes!("short.bin")[1], sum(&include_bytes!("long.bin")[..9]));

    let shaders = Shaders { all: include_bytes!("long.bin"), half: *short.first_chunk().unwrap() };
    println!("{} {} {}", shaders.all.len(), shaders.half.len(), sum(&shaders.half));
    let mut spaces: usize = 0;
    for byte in include_bytes!("long.bin") {
        spaces += (*byte == b' ') as usize;
    }
    println!("{spaces} {}", short.to_vec().len());
}
