//! When values are dropped, and in which order.

struct Loud(&'static str);

impl Drop for Loud {
    fn drop(&mut self) {
        println!("drop {}", self.0);
    }
}

struct Pair {
    left: Loud,
    right: Loud,
}

struct Outer {
    name: &'static str,
    pair: Pair,
    last: Loud,
}

enum Shape {
    Dot,
    Line(Loud, Loud),
    Named { a: Loud, b: Loud },
}

fn main() {
    println!("-- variables");
    variables();
    println!("-- parameters");
    parameters(Loud("first"), (Loud("tuple a"), Loud("tuple b")), Loud("third"));
    println!("-- shadowed");
    shadowed();
    for asks in [false, true] {
        println!("-- moved_sometimes {asks}");
        moved_sometimes(asks);
        println!("-- set_later {asks}");
        set_later(asks);
        println!("-- parts_moved {asks}");
        parts_moved(asks);
        println!("-- enum_parts {asks}");
        enum_parts(asks, Shape::Line(Loud("x"), Loud("y")));
        enum_parts(asks, Shape::Named { a: Loud("a"), b: Loud("b") });
        enum_parts(asks, Shape::Dot);
        println!("-- box_moved {asks}");
        box_moved(asks);
        println!("-- box_parts {asks}");
        box_parts(asks);
        println!("-- question {asks}");
        println!("{:?}", question(asks).map(|_| "kept").map_err(|why| why.0));
    }
    println!("-- assigned");
    assigned();
    println!("-- nothing_taken");
    nothing_taken();
    println!("-- struct_update");
    struct_update();
    println!("-- loops");
    loops();
    println!("-- in_loop_set_sometimes");
    in_loop_set_sometimes();
    println!("-- arrays");
    arrays();
    println!("-- nested_returns {}", nested_returns(3));
    println!("-- generic");
    generic(Loud("generic"), true);
    generic(Loud("generic"), false);
    generic(5, true);
    println!("-- expressions");
    expressions();
    println!("-- vectors");
    vectors();
    println!("-- swaps");
    swaps();
    println!("-- diverges {}", diverges(Loud("before"), 1));
}

fn variables() {
    let _a = Loud("a");
    let _b = Loud("b");
    {
        let _c = Loud("c");
        println!("inside");
    }
    let _ = Loud("at once");
    let _d = Loud("d");
    drop(_b);
    println!("end");
}

fn parameters(_one: Loud, (_a, _): (Loud, Loud), _: Loud) {
    println!("body");
}

fn shadowed() {
    let x = Loud("old x");
    let x = (Loud("new x"), x.0);
    println!("{} {}", (x.0).0, x.1);
}

fn moved_sometimes(asks: bool) {
    let a = Loud("a");
    let b = Loud("b");
    if asks {
        drop(a);
        println!("dropped a early");
    }
    let c = Loud("c");
    if !asks {
        let _taken = (b, c);
        println!("took b and c");
    }
    println!("end");
}

fn set_later(asks: bool) {
    let late;
    let never: Loud;
    let both;
    if asks {
        late = Loud("late");
        both = Loud("both, yes");
        println!("{}", late.0);
    } else {
        both = Loud("both, no");
    }
    println!("{}", both.0);
    if asks && !asks {
        never = Loud("never");
        println!("{}", never.0);
    }
}

fn parts_moved(asks: bool) {
    let outer = Outer {
        name: "outer",
        pair: Pair { left: Loud("left"), right: Loud("right") },
        last: Loud("last"),
    };
    if asks {
        drop(outer.pair.right);
    } else {
        drop(outer.last);
    }
    println!("end of {}", outer.name);
}

fn enum_parts(asks: bool, shape: Shape) {
    match shape {
        Shape::Line(first, _) if asks => println!("line {}", first.0),
        Shape::Line(_, second) => println!("line, second {}", second.0),
        Shape::Named { b, .. } => println!("named {}", b.0),
        Shape::Dot => println!("dot"),
    }
    println!("end");
}

fn box_moved(asks: bool) {
    let boxed = Box::new(Loud("boxed"));
    if asks {
        let out: Loud = *boxed;
        println!("out {}", out.0);
    }
    println!("end");
}

fn box_parts(asks: bool) {
    let boxed = Box::new(Pair { left: Loud("left"), right: Loud("right") });
    if asks {
        let left = boxed.left;
        println!("{}", left.0);
    }
    println!("end");
}

fn question(asks: bool) -> Result<Loud, Loud> {
    let _before = Loud("before");
    let got: Loud = answer(asks)?;
    let _after = Loud("after");
    Ok(got)
}

fn answer(asks: bool) -> Result<Loud, Loud> {
    if asks { Ok(Loud("ok")) } else { Err(Loud("err")) }
}

fn assigned() {
    let mut a = Loud("a1");
    a = Loud("a2");
    println!("set once");
    a = Loud(if a.0 == "a2" { "a3" } else { "wrong" });
    let mut pair = Pair { left: Loud("l1"), right: Loud("r1") };
    pair.left = Loud("l2");
    drop(pair.right);
    println!("right is gone");
    pair.right = Loud("r2");
    let (mut x, mut y) = (Loud("x"), Loud("y"));
    (x, y) = (y, x);
    println!("{} {} {}", a.0, x.0, y.0);
    (x, _) = (Loud("x again"), Loud("nowhere"));
    println!("{}", x.0);
}

fn nothing_taken() {
    let a = Loud("a");
    let _ = a;
    println!("a is still {}", a.0);
    let pair = (Loud("p"), Loud("q"));
    let (_, q) = pair;
    println!("took {}", q.0);
    match pair.0 {
        _ => println!("looked at p"),
    }
}

fn struct_update() {
    let base = Pair { left: Loud("base left"), right: Loud("base right") };
    let new = Pair { left: Loud("new left"), ..base };
    println!("{} {}", new.left.0, new.right.0);
    println!("{}", base.left.0);
    let whole = Pair { left: Loud("w"), ..Pair { left: Loud("lost"), right: Loud("kept") } };
    println!("{}", whole.right.0);
}

fn loops() {
    let names = ["zero", "one", "two", "three", "four"];
    let mut count = 0;
    let found = loop {
        let item = Loud(names[count]);
        count += 1;
        if count == 1 {
            continue;
        }
        let _inner = Loud("inner");
        if count == 3 {
            break item;
        }
        println!("round {}", item.0);
    };
    println!("found {}", found.0);
    'outer: for name in names {
        let _outer = Loud(name);
        for other in names {
            let _inside = Loud(other);
            if other == "one" {
                continue 'outer;
            }
            if name == "two" {
                break 'outer;
            }
        }
    }
    while let Some(item) = (count < 5).then(|| Loud("while")) {
        count += 1;
        println!("{} {count}", item.0);
    }
}

fn in_loop_set_sometimes() {
    for round in 0..4 {
        let item;
        if round % 2 == 0 {
            item = Loud("even");
            println!("{} {round}", item.0);
        }
        let other = Loud("other");
        if round == 1 {
            drop(other);
            continue;
        }
        println!("end of {round}");
    }
}

fn arrays() {
    let all = [Loud("1"), Loud("2"), Loud("3"), Loud("4")];
    let [first, _, .., last] = all;
    println!("{} {}", first.0, last.0);
    drop(first);
    let [_a, rest @ ..] = [Loud("a"), Loud("b"), Loud("c")];
    println!("{}", rest.len());
    let nested = [[Loud("00"), Loud("01")], [Loud("10"), Loud("11")]];
    let [[_, x], _] = nested;
    println!("{}", x.0);
}

fn nested_returns(count: i32) -> i32 {
    let _a = Loud("a");
    if count > 0 {
        let _b = Loud("b");
        for round in 0.. {
            let _c = Loud("c");
            if round == count {
                return round * 2;
            }
        }
    }
    0
}

fn generic<T>(value: T, keeps: bool) -> Option<T> {
    let held = Some(value);
    if keeps { held } else { None }
}

fn expressions() {
    let length = Loud("temporary").0.len() + Loud("second").0.len();
    println!("{length}");
    let _kept = (Loud("t1"), Loud("t2")).0;
    println!("kept t1");
    let _nested = Some(Loud("in some")).map(|loud| Pair { left: loud, right: Loud("added") });
    let text = match Loud("matched").0 {
        "matched" => "yes",
        _ => "no",
    };
    println!("{text}");
}

fn vectors() {
    let mut all = vec![Loud("v0"), Loud("v1"), Loud("v2")];
    let taken = all.remove(1);
    println!("{}", taken.0);
    all[0] = Loud("new v0");
    for item in all {
        println!("item {}", item.0);
        if item.0 == "new v0" {
            continue;
        }
        println!("last");
    }
}

fn swaps() {
    let mut a = Some(Loud("a"));
    let b = a.take();
    println!("{} {}", a.is_none(), b.is_some());
    a = Some(Loud("a again"));
    if let Some(inner) = a {
        println!("{}", inner.0);
    }
    let mut c = Loud("c");
    let old = std::mem::replace(&mut c, Loud("new c"));
    println!("{} {}", old.0, c.0);
}

fn diverges(loud: Loud, count: i32) -> i32 {
    let kept = loud;
    let value = 'block: {
        if count == 1 {
            let _in_block = Loud("in block");
            break 'block 10;
        }
        drop(kept);
        return 5;
    };
    println!("{}", kept.0);
    value
}
