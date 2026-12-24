//! `impl`s that rust-analyzer does not find by itself: a second and a third of
//! one trait, and those inside a `const _`.

use std::ops::Range;

#[derive(Clone, Copy, Debug)]
struct Width(f32);

fn starred(sizes: &[Width], is_star: &[bool]) -> f32 {
    sizes.iter().zip(is_star).filter(|(_, is)| **is).map(|(size, _)| size.0).sum()
}

fn zips() {
    let sizes = [Width(1.5), Width(2.0), Width(4.0)];
    println!("{}", starred(&sizes, &[true, false, true]));
    let names = vec!["a".to_string(), "b".to_string()];
    let both: Vec<(String, usize)> = names.iter().zip(&[1usize, 2]).map(|(name, n)| (name.clone(), *n)).collect();
    println!("{both:?}");
    for (at, (a, b)) in sizes.iter().zip(sizes.iter().skip(1)).enumerate() {
        println!("{at} {a:?} {b:?}");
    }
    let mut out = [0.0f32; 3];
    out.iter_mut().zip(&sizes).for_each(|(to, from)| *to = from.0 * 2.0);
    println!("{out:?}");
}

fn fuses() {
    let parts: [Option<Range<usize>>; 2] = [None, Some(3..7)];
    println!("{:?}", parts.into_iter().flatten().find(|part| part.contains(&4)));
    let list = vec![vec![1, 2], vec![], vec![3]];
    println!("{:?}", list.iter().flatten().position(|n| *n == 3));
    println!("{:?}", list.iter().flat_map(|one| one.iter().map(|n| n * 2)).find(|n| *n > 2));
    let mut fused = list.iter().fuse();
    println!("{}", fused.try_fold(0, |sum, one| Some(sum + one.len())).unwrap());
}

/// As `bitflags!` writes it.
struct Flags(<Flags as Public>::Inner);

trait Public {
    type Inner;
}

const _: () = {
    #[derive(Clone, Copy, PartialEq, Debug)]
    struct Bits(u8);

    impl Public for Flags {
        type Inner = Loud;
    }

    pub struct Loud(Bits);

    impl PartialEq for Loud {
        fn eq(&self, other: &Loud) -> bool {
            self.0 == other.0
        }
    }

    impl Drop for Loud {
        fn drop(&mut self) {
            println!("drops {:?}", self.0);
        }
    }

    impl Flags {
        fn new(bits: u8) -> Flags {
            Flags(Loud(Bits(bits)))
        }
    }
};

fn main() {
    zips();
    fuses();
    println!("{}", Flags::new(3).0 == Flags::new(3).0);
}
