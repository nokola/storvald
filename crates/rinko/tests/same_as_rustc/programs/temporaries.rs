//! How long the values in between live, by the rules of edition 2024.

use std::cell::RefCell;

struct Loud(&'static str);

impl Drop for Loud {
    fn drop(&mut self) {
        println!("drop {}", self.0);
    }
}

impl Loud {
    fn get(&self) -> Option<&str> {
        (self.0 != "none").then_some(self.0)
    }

    fn itself(&self) -> &Loud {
        self
    }
}

struct Holder<'a> {
    inner: &'a Loud,
    other: Loud,
}

fn make(name: &'static str) -> Loud {
    println!("make {name}");
    Loud(name)
}

fn is_long(loud: &Loud) -> bool {
    loud.0.len() > 3
}

fn main() {
    println!("-- extended");
    extended();
    println!("-- if_let");
    if_let("some");
    if_let("none");
    println!("-- while_let");
    while_let();
    println!("-- match_on");
    match_on();
    println!("-- conditions");
    conditions();
    println!("-- tail {}", tail());
    println!("-- tail_of_block");
    tail_of_block();
    println!("-- statements");
    statements();
    println!("-- let_else {}", let_else("some"));
    println!("-- let_else {}", let_else("none"));
    println!("-- chains");
    chains("some", "more");
    chains("some", "none");
    chains("none", "some");
    println!("-- logic {}", logic());
    println!("-- cells {}", cells());
    println!("-- arguments");
    arguments();
    println!("-- arm_values");
    arm_values(1);
    arm_values(2);
}

fn extended() {
    let a = &make("a");
    let b = make("b").itself().0;
    let c = &make("c").0;
    let holder = Holder { inner: &make("inner"), other: make("other") };
    let array = [&make("item 0"), &make("item 1")];
    let some = Some(&make("in some"));
    let ref by_ref = make("by ref");
    let block = {
        let _inside = make("inside");
        &make("tail of block")
    };
    let chosen = if a.0 == "a" { &make("chosen") } else { &make("not chosen") };
    println!("{} {b} {c} {} {}", a.0, holder.inner.0, holder.other.0);
    println!("{} {} {} {}", array[1].0, some.map_or("", |loud| loud.0), by_ref.0, block.0);
    println!("{}", chosen.0);
}

fn if_let(name: &'static str) {
    if let Some(text) = make(name).get() {
        println!("then {text}");
    } else {
        println!("else");
    }
    println!("after");
    let length = if let Some(text) = make(name).get() { text.len() } else { 0 };
    println!("{length}");
}

fn while_let() {
    let names = ["one", "two", "none"];
    let mut index = 0;
    while let Some(text) = make(names[index]).get() {
        println!("round {text}");
        index += 1;
    }
    println!("after");
}

fn match_on() {
    match make("matched").get() {
        Some(text) if text.len() == make("in guard").0.len() => println!("same length"),
        Some(text) => println!("some {text}"),
        None => println!("none"),
    }
    let length = match make("value").itself() {
        loud => loud.0.len(),
    };
    println!("{length}");
}

fn conditions() {
    if is_long(&make("long one")) {
        println!("it is long");
    }
    if is_long(&make("yes")) || is_long(&make("second")) {
        println!("one is long");
    }
    let mut count = 0;
    while !is_long(&make(["no", "not", "long now"][count])) {
        count += 1;
        println!("round {count}");
    }
}

fn tail() -> usize {
    let _local = make("local");
    make("tail").itself().0.len()
}

fn tail_of_block() {
    let length = {
        let _inner = make("inner");
        make("block tail").0.len()
    };
    println!("{length}");
    println!("{}", { make("in arguments").0.len() });
}

fn statements() {
    make("alone");
    println!("next");
    let _ = make("under");
    println!("next");
    let _ = &make("kept until the end");
    make("x").itself().itself();
    println!("end");
}

fn let_else(name: &'static str) -> usize {
    let Some(text) = make(name).get().map(str::len) else {
        println!("else");
        return 0;
    };
    println!("goes on");
    text
}

fn chains(one: &'static str, two: &'static str) {
    if let Some(a) = make(one).get()
        && let Some(b) = make(two).get()
        && a.len() <= b.len()
    {
        println!("both {a} {b}");
    } else {
        println!("not both");
    }
}

fn logic() -> bool {
    let answer = is_long(&make("abc")) && is_long(&make("never made"));
    println!("{answer}");
    is_long(&make("abc")) || is_long(&make("made"))
}

fn cells() -> usize {
    let cell = RefCell::new(vec![1, 2, 3]);
    let first = cell.borrow()[0];
    cell.borrow_mut().push(first);
    let last = cell.borrow().last().copied();
    if let Some(last) = last {
        cell.borrow_mut().push(last);
    }
    cell.borrow().len()
}

fn arguments() {
    fn two(a: &Loud, b: Loud, c: &str) -> usize {
        println!("called {} {} {c}", a.0, b.0);
        c.len()
    }
    let length = two(&make("a"), make("b"), make("c").0);
    println!("{length}");
    two(&make("d"), make("e"), &format!("{}!", make("f").0));
}

fn arm_values(which: i32) {
    let length = match which {
        1 => make("arm one").0.len(),
        _ => {
            let kept = make("kept");
            make("arm two").itself().0.len() + kept.0.len()
        }
    };
    println!("{length}");
}
