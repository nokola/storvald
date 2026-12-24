//@ then: type Item = u32; => type Item = u64;
//@ then: "a plain cat" => "a cat"
//@ then: impl Speak for Dog {} => impl Speak for Dog { fn speak(&self) -> String { "a dog".into() } }
//@ then: type Item = u64; => type Item = String;
//@ then: struct Cat; => #[derive(Clone)] struct Cat;
//! What edits outside of functions change in functions that stay as they are.

use std::fmt::Debug;

trait HasItem {
    type Item: Default + Debug;
}

struct Bat;

impl HasItem for Bat {
    type Item = u32;
}

struct Pair<T: HasItem> {
    first: T::Item,
    is_set: bool,
    second: T::Item,
}

fn pair<T: HasItem>() -> Pair<T> {
    Pair { first: Default::default(), is_set: true, second: Default::default() }
}

fn show<T: HasItem>(pair: &Pair<T>) {
    println!("{:?} {} {:?}, {} bytes", pair.first, pair.is_set, pair.second, size_of::<Pair<T>>());
}

fn type_of_item() -> &'static str {
    let item = <Bat as HasItem>::Item::default();
    std::any::type_name_of_val(&item)
}

fn size_of_item() -> usize {
    let item = <Bat as HasItem>::Item::default();
    size_of_val(&item)
}

trait Speak {
    fn speak(&self) -> String {
        "nothing".into()
    }
}

struct Cat;
struct Dog;

impl Speak for Cat {
    fn speak(&self) -> String {
        "a plain cat".into()
    }
}

impl Speak for Dog {}

fn all_speak() -> String {
    let all: [&dyn Speak; 2] = [&Cat, &Dog];
    all.iter().map(|one| one.speak()).collect::<Vec<_>>().join(", ") + " and " + &Dog.speak()
}

/// `&Cat` as long as a `Cat` has no `clone` of its own.
fn size_of_clone() -> usize {
    let cat = &Cat;
    #[allow(noop_method_call)]
    let copy = cat.clone();
    size_of_val(&copy)
}

fn main() {
    show(&pair::<Bat>());
    println!("{} {}", type_of_item(), size_of_item());
    println!("{}, {}", all_speak(), size_of_clone());
}
