//! Every kind of pattern, and which arm it takes.

#[derive(Debug, Clone, PartialEq)]
enum Token {
    Number(i64),
    Word(String),
    Pair(Box<Token>, Box<Token>),
    Point { x: i32, y: i32 },
    End,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Level {
    Low = 1,
    Middle = 5,
    High = 250,
}

const LIMIT: i32 = 10;
const NAME: &str = "special";
const ORIGIN: (i32, i32) = (0, 0);
const BEST: Level = Level::High;

struct Deep {
    parts: (Option<i32>, [u8; 3]),
    name: String,
}

fn main() {
    set_as_parts();
    for number in [-5, 0, 1, 2, 3, 7, 9, 10, 11, 100, i32::MAX] {
        println!("{number}: {} {}", numbers(number), overlapping(number));
    }
    for letter in ['a', 'q', 'z', 'A', '5', '_', 'é'] {
        println!("{letter}: {}", letters(letter));
    }
    for text in ["one", "two", "special", "", "other"] {
        println!("{text}: {}", texts(text));
    }
    for bytes in [&b"GET /"[..], b"PUT", b"", b"P"] {
        println!("{}", byte_texts(bytes));
    }
    for slice in [&[][..], &[1], &[1, 2], &[1, 2, 3], &[9, 2, 3, 9], &[0, 1, 2, 3, 4]] {
        println!("{slice:?}: {} {}", slices(slice), middle(slice));
    }
    let tokens = [
        Token::Number(5),
        Token::Number(-3),
        Token::Word("if".into()),
        Token::Word("name".into()),
        Token::Pair(Box::new(Token::Number(1)), Box::new(Token::End)),
        Token::Pair(Box::new(Token::Word("a".into())), Box::new(Token::Number(2))),
        Token::Point { x: 0, y: 7 },
        Token::Point { x: 3, y: 3 },
        Token::End,
    ];
    for token in &tokens {
        println!("{token:?}: {} {}", by_reference(token), by_value(token.clone()));
    }
    for level in [Level::Low, Level::Middle, Level::High] {
        println!("{level:?}: {}", levels(level));
    }
    println!("{} {}", tuples((1, "x"), Some(2)), tuples((0, "y"), None));
    println!("{:?}", bindings(Some((3, 4))));
    println!("{}", floats(0.5) + &floats(1.0) + &floats(f64::NAN));
    println!("{}", either(Ok(5)) + either(Err(6)));
    println!("{}", guards(Some(4), 4) + &guards(Some(4), 5) + &guards(None, 0));
    let deep = Deep { parts: (Some(4), [1, 2, 3]), name: "deep".into() };
    println!("{}", deep_parts(&deep));
    println!("{}", origin((0, 0)) + &origin((0, 1)));
    let mut changed = (1, Some(String::from("text")));
    change(&mut changed);
    println!("{changed:?}");
    println!("{:?} {:?}", let_else(&["a", "b"]), let_else(&["a"]));
    println!("{}", arrays([1, 2, 3, 4]));
    println!("{}", nested_or(Some(Ok(1))) + nested_or(Some(Err(2))) + nested_or(None));
    parameters((1, 2), [3, 4], &5);
    println!("{}", references(&&5) + references(&&6));
    println!("{}", moved_by_guard(Some(String::from("long enough")), 5) + &moved_by_guard(Some("no".into()), 5));
}

fn numbers(number: i32) -> &'static str {
    match number {
        i32::MIN..=-1 => "negative",
        0 => "zero",
        1 | 2 => "one or two",
        3..LIMIT => "few",
        LIMIT => "limit",
        11.. => "many",
    }
}

fn overlapping(number: i32) -> u8 {
    match number {
        5..=10 => 1,
        7 => 2,
        1..=100 if number % 2 == 0 => 3,
        100 => 4,
        n if n < 0 => 5,
        _ => 6,
    }
}

fn letters(letter: char) -> &'static str {
    match letter {
        'a'..='m' => "first half",
        'n'..='z' => "second half",
        'A'..='Z' => "big",
        '0'..='9' => "digit",
        '_' | '-' => "line",
        _ => "other",
    }
}

fn texts(text: &str) -> u32 {
    match text {
        "one" => 1,
        "two" => 2,
        NAME => 3,
        "" => 0,
        _ => 9,
    }
}

fn byte_texts(bytes: &[u8]) -> &'static str {
    match bytes {
        b"PUT" => "put",
        [b'G', b'E', b'T', rest @ ..] if rest.len() == 2 => "get and two",
        [] => "nothing",
        [_] => "one byte",
        _ => "more",
    }
}

fn slices(slice: &[i32]) -> i32 {
    match slice {
        [] => 0,
        [one] => *one,
        [first, second] => first * 10 + second,
        [9, .., 9] => 99,
        [first, .., last] => first + last,
    }
}

fn middle(slice: &[i32]) -> usize {
    match slice {
        [_, inner @ .., _] => inner.len(),
        [rest @ ..] => 100 + rest.len(),
    }
}

fn by_reference(token: &Token) -> String {
    match token {
        Token::Number(number @ 0..) => format!("plus {number}"),
        Token::Number(number) => format!("minus {}", -number),
        Token::Word(word) if word == "if" => "keyword".into(),
        Token::Word(word) => format!("word of {}", word.len()),
        Token::Pair(left, right) => format!("({}, {})", by_reference(left), by_reference(right)),
        Token::Point { x: 0, y } => format!("on the edge at {y}"),
        &Token::Point { x, y } => format!("{x} {y}"),
        Token::End => "end".into(),
    }
}

fn by_value(token: Token) -> String {
    match token {
        Token::Word(word) => word,
        Token::Pair(left, _) => by_value(*left),
        whole @ (Token::Number(_) | Token::End) => format!("{whole:?}"),
        Token::Point { x, .. } => x.to_string(),
    }
}

fn levels(level: Level) -> i32 {
    let same = match level {
        BEST => 100,
        Level::Low | Level::Middle => 0,
        Level::High => 1,
    };
    same + level as i32
}

fn tuples(pair: (i32, &str), more: Option<i32>) -> i32 {
    match (pair, more) {
        ((1, "x"), Some(n)) => n,
        ((_, "x"), _) => -1,
        ((n, _), None) => n - 100,
        (_, Some(_)) => -2,
    }
}

fn bindings(value: Option<(i32, i32)>) -> (i32, i32) {
    match value {
        Some(pair @ (a, _)) if a > 2 => (pair.1, a),
        Some((a @ 1..=2, b)) => (a, b),
        Some(pair) => pair,
        None => (0, 0),
    }
}

fn floats(value: f64) -> String {
    match value {
        0.5 => "half ".into(),
        0.9..=1.5 => "about one ".into(),
        _ => "no number".into(),
    }
}

fn either(value: Result<i32, i32>) -> i32 {
    let (Ok(n) | Err(n)) = value;
    n * if value.is_ok() { 1 } else { 10 }
}

fn guards(value: Option<i32>, wanted: i32) -> String {
    match value {
        Some(n) if n == wanted => "same ".into(),
        Some(n) if n > 100 || { println!("asked {n}"); false } => "big ".into(),
        Some(_) => "other ".into(),
        None => "none".into(),
    }
}

fn deep_parts(deep: &Deep) -> String {
    let Deep { parts: (Some(number), [first, .., last]), name } = deep else { return String::new() };
    format!("{number} {first} {last} {name}")
}

fn origin(point: (i32, i32)) -> String {
    match point {
        ORIGIN => "origin ".into(),
        (x, y) => format!("{x},{y}"),
    }
}

fn change((number, text): &mut (i32, Option<String>)) {
    *number += 1;
    if let Some(text) = text {
        text.push_str(" and more");
    }
    match number {
        2 => *number = 20,
        other => *other = 0,
    }
}

fn let_else<'a>(parts: &[&'a str]) -> Option<(&'a str, &'a str)> {
    let &[a, b] = parts else { return None };
    Some((b, a))
}

fn arrays(all: [i32; 4]) -> i32 {
    let [a, .., d] = all;
    let [_, rest @ ..] = &all;
    match all {
        [1, x, ..] if x > 5 => 0,
        [_, _, tail @ ..] => a * 1000 + d * 100 + rest.len() as i32 * 10 + tail[0],
    }
}

fn nested_or(value: Option<Result<i32, i32>>) -> i32 {
    match value {
        Some(Ok(n @ (1 | 2)) | Err(n @ (2 | 3))) => n * 10,
        Some(Ok(_) | Err(_)) => 1,
        None => 1000,
    }
}

fn parameters((a, b): (i32, i32), [c, _]: [i32; 2], &d: &i32) {
    println!("{a} {b} {c} {d}");
}

fn references(value: &&i32) -> i32 {
    match value {
        5 => 50,
        &&other => other,
    }
}

fn moved_by_guard(value: Option<String>, least: usize) -> String {
    match value {
        Some(text) if text.len() > least => text + "! ",
        Some(text) => text,
        None => String::new(),
    }
}

/// `(a, b) = …` for a reference too, not only for numbers.
fn set_as_parts() {
    let (mut above, mut above_len) = ("", 0);
    for line in ["fn", "let a", "if"] {
        println!("{above:?} {above_len} {}", &above[..above_len]);
        (above, above_len) = (line, line.len());
    }
    let mut numbers = [1, 2, 3];
    let (mut first, mut rest): (&mut i32, &mut [i32]) = numbers.split_first_mut().unwrap();
    *first += 10;
    (first, rest) = rest.split_first_mut().unwrap();
    *first += 20;
    rest[0] += 30;
    println!("{numbers:?}");
}
