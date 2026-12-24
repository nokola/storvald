//! What closures take along, how they are called, and when that is dropped.

use std::collections::BTreeMap;

struct Loud(&'static str);

impl Drop for Loud {
    fn drop(&mut self) {
        println!("drop {}", self.0);
    }
}

struct State {
    count: i32,
    name: String,
    parts: (Loud, Loud),
}

fn main() {
    println!("-- by_reference {}", by_reference());
    println!("-- by_change {:?}", by_change());
    println!("-- by_value");
    by_value();
    println!("-- fields");
    fields();
    println!("-- nested {}", nested(2));
    println!("-- calls");
    calls();
    println!("-- returned {}", adder(3)(4) + boxed(5)(6));
    println!("-- pointers {}", pointers());
    println!("-- parameters {}", parameters());
    println!("-- generic {}", generic(|n| n * 2, 4) + generic(double, 5));
    println!("-- iterators {:?}", iterators());
    println!("-- dropped_unused");
    dropped_unused();
    println!("-- recursive {}", recursive(&|n| n + 1, 3));
    println!("-- moved_out");
    moved_out();
    println!("-- sorted {:?}", sorted());
    println!("-- early {:?} {:?}", early(&[1, 2, 3]), early(&[1, -2, 3]));
    println!("-- in_match {}", in_match(Some(3)));
    println!("-- captured_by_pattern");
    captured_by_pattern();
}

fn by_reference() -> i32 {
    let base = 10;
    let add = |n: i32| n + base;
    add(1) + add(2) + base
}

fn by_change() -> (i32, Vec<i32>) {
    let mut count = 0;
    let mut seen = Vec::new();
    let mut note = |n| {
        count += n;
        seen.push(n);
    };
    note(1);
    note(5);
    count += 100;
    (count, seen)
}

fn by_value() {
    let loud = Loud("taken");
    let run = move || println!("runs with {}", loud.0);
    run();
    run();
    println!("before the closure ends");
    drop(run);
    let once = Loud("once");
    let give = || once;
    let back = give();
    println!("{} is back", back.0);
}

fn fields() {
    let mut state = State { count: 1, name: "state".into(), parts: (Loud("part 0"), Loud("part 1")) };
    let name = &state.name;
    let mut grow = || state.count += 1;
    grow();
    grow();
    println!("{name}");
    let take = move || drop(state.parts.0);
    println!("{} {}", state.count, state.parts.1.0);
    take();
    println!("end");
}

fn nested(factor: i32) -> i32 {
    let mut total = 0;
    let mut outer = |n: i32| {
        let mut inner = |m: i32| {
            total += m * factor;
            total
        };
        inner(n) + inner(n + 1)
    };
    let sum = outer(1) + outer(2);
    sum * 1000 + total
}

fn calls() {
    fn run_twice(mut run: impl FnMut() -> usize) -> usize {
        run() + run()
    }
    fn run_once(run: impl FnOnce(Loud, &str) -> Loud) {
        let back = run(Loud("argument"), "text");
        println!("got {}", back.0);
    }
    let mut lengths = vec![3, 4];
    println!("{}", run_twice(|| lengths.pop().unwrap_or(0)));
    let kept = Loud("kept");
    run_once(|loud, text| {
        println!("{} {text} {}", loud.0, kept.0);
        kept
    });
    let all: Vec<Box<dyn Fn(i32) -> i32>> = vec![Box::new(|n| n + 1), Box::new(double), Box::new(move |n| n * lengths.len() as i32)];
    println!("{:?}", all.iter().map(|run| run(10)).collect::<Vec<_>>());
    let mut change: Box<dyn FnMut(&str)> = Box::new({
        let mut before = String::new();
        move |text| {
            before.push_str(text);
            println!("{before}");
        }
    });
    change("a");
    change("b");
    let once: Box<dyn FnOnce() -> Loud> = Box::new(|| Loud("from a box"));
    println!("{}", once().0);
}

fn adder(n: i32) -> impl Fn(i32) -> i32 {
    move |m| n + m
}

fn boxed(n: i32) -> Box<dyn Fn(i32) -> i32> {
    if n > 100 { Box::new(|m| m) } else { Box::new(move |m| n * m) }
}

fn double(n: i32) -> i32 {
    n * 2
}

fn pointers() -> i32 {
    let all: [fn(i32) -> i32; 3] = [double, |n| n - 1, i32::abs];
    let some: Option<fn(i64) -> Option<i64>> = Some(Some);
    all.iter().map(|run| run(-7)).sum::<i32>() + some.and_then(|run| run(1000)).unwrap_or(0) as i32
}

fn parameters() -> i32 {
    let run = |(a, b): (i32, i32), [c, ..]: [i32; 3], &d: &i32| a * 1000 + b * 100 + c * 10 + d;
    run((1, 2), [3, 0, 0], &4)
}

fn generic<F: Fn(i32) -> i32>(run: F, n: i32) -> i32 {
    let again = &run;
    again(n) + run(1)
}

fn iterators() -> (Vec<String>, i32, BTreeMap<usize, Vec<&'static str>>) {
    let names = ["one", "two", "three", "four"];
    let least = 4;
    let long = names.iter().filter(|name| name.len() >= least).map(|name| name.to_uppercase()).collect();
    let mut by_length: BTreeMap<usize, Vec<&'static str>> = BTreeMap::new();
    names.iter().for_each(|name| by_length.entry(name.len()).or_default().push(name));
    let sum = (1..=4).flat_map(|n| (0..n).map(move |m| n * m)).fold(0, |sum, n| sum + n);
    (long, sum, by_length)
}

fn dropped_unused() {
    let a = Loud("a");
    let b = Loud("b");
    let _run = move || {
        let _ = &b;
        println!("never runs");
    };
    println!("{} is still here", a.0);
}

fn recursive(run: &dyn Fn(i32) -> i32, times: i32) -> i32 {
    if times == 0 { 0 } else { recursive(&|n| run(run(n)), times - 1) + run(times) }
}

fn moved_out() {
    let state = State { count: 1, name: "s".into(), parts: (Loud("p0"), Loud("p1")) };
    let run = || {
        let (first, _) = state.parts;
        println!("{} {}", first.0, state.count);
    };
    run();
    println!("{}", state.name);
}

fn sorted() -> Vec<(i32, &'static str)> {
    let mut all = vec![(3, "c"), (1, "a"), (2, "b"), (1, "z")];
    all.sort_by(|a, b| a.0.cmp(&b.0).then_with(|| b.1.cmp(a.1)));
    all.retain(|(n, _)| *n != 3);
    all
}

fn early(numbers: &[i32]) -> Result<i32, String> {
    let check = |n: i32| -> Result<i32, String> {
        if n < 0 {
            return Err(format!("{n} is negative"));
        }
        Ok(n * 2)
    };
    let mut sum = 0;
    for &number in numbers {
        sum += check(number)?;
    }
    Ok(sum)
}

fn in_match(value: Option<i32>) -> i32 {
    let run = match value {
        Some(n) => Box::new(move || n) as Box<dyn Fn() -> i32>,
        None => Box::new(|| -1),
    };
    run() + value.map_or_else(|| 0, |n| n * 10)
}

fn captured_by_pattern() {
    let pair = (Loud("left"), Loud("right"));
    let look = || {
        let _ = pair.0;
        let (_, right) = &pair;
        println!("{}", right.0);
    };
    look();
    let give = || {
        let (left, _) = pair;
        left
    };
    println!("{}", give().0);
}
