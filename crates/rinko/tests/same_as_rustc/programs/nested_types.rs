//! Types in each other, deeper than rust-analyzer's trait solver goes by itself. Those of
//! `wgpu` are so: whether the outermost is `Sync` is a question about all of them.
#![recursion_limit = "256"]

struct Inside<T>(T);
type By4<T> = Inside<Inside<Inside<Inside<T>>>>;
type By16<T> = By4<By4<By4<By4<T>>>>;
type By64<T> = By16<By16<By16<By16<T>>>>;
type By192 = By64<By64<By64<u8>>>;

trait Shared {
    fn size(&self) -> usize;
}

impl<T: Sync> Shared for T {
    fn size(&self) -> usize {
        std::mem::size_of::<T>()
    }
}

trait Sent {
    fn sent(self) -> usize;
}

impl<T: Send + 'static> Sent for T {
    fn sent(self) -> usize {
        std::thread::spawn(move || size_of_val(&self)).join().unwrap()
    }
}

fn made() -> By192 {
    // SAFETY: each type has the bytes of the one in it.
    unsafe { std::mem::transmute(7u8) }
}

static ONE: std::sync::LazyLock<By192> = std::sync::LazyLock::new(made);

fn main() {
    let deep: By192 = made();
    println!("{} {}", deep.size(), ONE.size());
    let shown: &(dyn Shared + Sync) = &deep;
    println!("{}", std::thread::scope(|scope| scope.spawn(|| shown.size()).join().unwrap()));
    println!("{}", deep.sent());
}
