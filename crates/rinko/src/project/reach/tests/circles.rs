//! Functions that call each other in circles, some of them small enough to be
//! copied.

mod tables;

use std::fmt;
use std::rc::Rc;

fn is_even(number: u32) -> bool {
    number == 0 || is_odd(number - 1)
}

fn is_odd(number: u32) -> bool {
    number != 0 && is_even(number - 1)
}

fn first(number: u32) -> u32 {
    if number < 3 { number } else { second(number - 1) + 1 }
}

fn second(number: u32) -> u32 {
    if number < 3 { number } else { third(number - 1) + 2 }
}

fn third(number: u32) -> u32 {
    if number < 3 { number } else { first(number - 1) + 3 }
}

#[derive(Clone, Debug)]
enum Sum {
    Number(i64),
    Less(Box<Sum>),
    All(Vec<Sum>),
    Times(Rc<Sum>, Rc<Sum>),
}

struct Reader<'a> {
    text: &'a [u8],
    at: usize,
}

impl Reader<'_> {
    fn next_is(&mut self, wanted: u8) -> bool {
        let is: bool = self.text.get(self.at) == Some(&wanted);
        self.at += usize::from(is);
        is
    }

    fn sum(&mut self) -> Result<Sum, String> {
        let mut all: Vec<Sum> = vec![self.product()?];
        while self.next_is(b'+') {
            all.push(self.product()?);
        }
        Ok(if all.len() == 1 { all.remove(0) } else { Sum::All(all) })
    }

    fn product(&mut self) -> Result<Sum, String> {
        let mut found: Sum = self.one()?;
        while self.next_is(b'*') {
            found = Sum::Times(Rc::new(found), Rc::new(self.one()?));
        }
        Ok(found)
    }

    fn one(&mut self) -> Result<Sum, String> {
        if self.next_is(b'-') {
            return Ok(Sum::Less(Box::new(self.one()?)));
        }
        if self.next_is(b'(') {
            let found: Sum = self.sum()?;
            return self.next_is(b')').then_some(found).ok_or_else(|| format!("no `)` at {}", self.at));
        }
        let start: usize = self.at;
        while self.text.get(self.at).is_some_and(u8::is_ascii_digit) {
            self.at += 1;
        }
        std::str::from_utf8(&self.text[start..self.at]).unwrap().parse().map(Sum::Number).map_err(|why| why.to_string())
    }
}

impl Sum {
    fn value(&self) -> i64 {
        match self {
            Sum::Number(number) => *number,
            Sum::Less(of) => -of.value(),
            Sum::All(all) => all.iter().map(|one| one.value()).sum(),
            Sum::Times(one, other) => product_of(one, other),
        }
    }

    fn count(&self) -> usize {
        let mut count: usize = 1;
        self.each(&mut |one| count += one.count());
        count
    }

    fn each(&self, each: &mut impl FnMut(&Sum)) {
        match self {
            Sum::Number(_) => {}
            Sum::Less(of) => each(of),
            Sum::All(all) => all.iter().for_each(|one| each(one)),
            Sum::Times(one, other) => [one, other].into_iter().for_each(|one| each(one)),
        }
    }
}

fn product_of(one: &Sum, other: &Sum) -> i64 {
    match one.value() {
        0 => 0,
        value => value * other.value(),
    }
}

impl fmt::Display for Sum {
    fn fmt(&self, to: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Sum::Number(number) => write!(to, "{number}"),
            Sum::Less(of) => write!(to, "-{of}"),
            Sum::All(all) => all.iter().enumerate().try_for_each(|(at, one)| write!(to, "{}{one}", if at == 0 { "" } else { " + " })),
            Sum::Times(one, other) => write!(to, "({one}) * ({other})"),
        }
    }
}

/// One of a circle that prints: a call of the others may take long.
fn down(depth: u32, path: &mut Vec<u32>) -> usize {
    path.push(depth);
    let found: usize = if depth == 0 { path.len() } else { each_below(depth, path) };
    path.pop();
    found
}

fn each_below(depth: u32, path: &mut Vec<u32>) -> usize {
    (0..depth.min(2)).map(|less| down(depth - 1 - less.min(depth - 1), path)).sum::<usize>() + told(depth, path)
}

fn told(depth: u32, path: &mut Vec<u32>) -> usize {
    if depth > 3 {
        println!("{path:?}");
        return down(depth - 3, path);
    }
    1
}

fn main() {
    println!("{} {} {}", is_even(10), is_odd(7), (0..9).filter(|number| is_even(*number)).count());
    println!("{} {} {}", first(20), second(21), third(22));
    for text in ["1+2*3", "-(4+5)*-6+(7)", "2*(3+4", "", "0*(1+1)"] {
        match (Reader { text: text.as_bytes(), at: 0 }).sum() {
            Ok(sum) => println!("{sum} = {} with {} parts, {:?}", sum.value(), sum.count(), sum.clone()),
            Err(why) => println!("{text}: {why}"),
        }
    }
    println!("{}", down(5, &mut Vec::new()));
    println!("{} {}", tables::weight(tables::PAGES[0].1), tables::KEYS[1].1);
}
