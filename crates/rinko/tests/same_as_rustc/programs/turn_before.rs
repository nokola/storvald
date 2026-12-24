// What a turn of a loop has left is taken, a new value is put there, and only
// then the old one is asked about. The two never are one.

use std::hint::black_box;

#[derive(Clone, Copy, Debug, PartialEq)]
struct Seen {
    word: Option<&'static str>,
    at: usize,
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum Step {
    Start,
    Went(u32, u32),
    Stood(u32),
}

fn replaced(all: &[u64]) -> u32 {
    let (mut last, mut news) = (None, 0);
    for one in all {
        if last.replace(*one) != Some(*one) {
            news += 1;
        }
    }
    news
}

fn by_index(all: &[u64; 3]) -> u32 {
    let mut last: Option<u64> = None;
    let (mut news, mut at) = (0, 0);
    while at < 3 {
        let one = all[at];
        if std::mem::replace(&mut last, Some(one)) != Some(one) {
            news += 1;
        }
        at += 1;
    }
    news
}

fn copied(all: &[&'static str]) -> Vec<Option<usize>> {
    let mut last: Option<&str> = None;
    let mut lengths = Vec::new();
    for one in all {
        let old = last;
        last = Some(one);
        lengths.push(old.map(|old| old.len()));
    }
    lengths
}

fn two_turns(all: &[u64]) -> (u32, u32) {
    let (mut last, mut before) = (None, None);
    let (mut one_ago, mut two_ago) = (0, 0);
    for one in all {
        let older = before;
        before = last;
        last = Some(*one);
        one_ago += u32::from(before == last);
        two_ago += u32::from(older == last);
    }
    (one_ago, two_ago)
}

fn of_a_struct(all: &[&'static str]) -> usize {
    let mut last = Seen { word: None, at: 0 };
    let mut sum = 0;
    for (at, one) in all.iter().enumerate() {
        let old = last;
        last = Seen { word: Some(one), at };
        if old.word == last.word {
            sum += 100 + old.at;
        } else if let Some(word) = old.word {
            sum += word.len();
        }
    }
    sum
}

fn of_an_enum(all: &[u64]) -> Vec<u32> {
    let mut last = Step::Start;
    let mut seen = Vec::new();
    for one in all {
        let old = last;
        last = if one % 2 == 0 { Step::Stood(*one as u32) } else { Step::Went(*one as u32, 1) };
        seen.push(match old {
            Step::Start => 1000,
            Step::Went(x, y) => x * 10 + y,
            Step::Stood(x) => x * 100,
        });
    }
    seen
}

/// The last value goes out of the loop, and the one before it too.
fn after_the_loop(all: &[u64]) -> (Option<u64>, Option<u64>) {
    let (mut last, mut old) = (None, None);
    for one in all {
        old = last;
        last = Some(*one);
        if *one == 9 {
            break;
        }
    }
    (old, last)
}

fn sometimes(all: &[u64]) -> u64 {
    let mut last: Option<u64> = None;
    let mut sum = 0;
    for one in all {
        let old = last;
        if one % 3 != 0 {
            last = Some(*one);
        }
        if let Some(old) = old {
            sum = sum * 7 + old;
        }
    }
    sum
}

/// The inner loop leaves something for the next turn of the outer one.
fn in_two_loops(all: &[u64]) -> u64 {
    let mut last: Option<u64> = None;
    let mut sum = 0;
    for one in all {
        let old = last;
        for more in 0..one % 3 {
            last = Some(one + more);
        }
        sum = sum * 5 + old.unwrap_or(2);
    }
    sum
}

fn main() {
    let numbers: &[u64] = black_box(&[1, 2, 2, 3, 3, 3, 4, 3, 4, 9, 9, 5]);
    let words: &[&'static str] = black_box(&["one", "three", "three", "", "", "seven", "one"]);
    println!("{} {}", replaced(numbers), replaced(&[]));
    println!("{} {}", by_index(black_box(&[1, 2, 2])), by_index(black_box(&[0, 0, 0])));
    println!("{:?}", copied(words));
    println!("{:?}", two_turns(numbers));
    println!("{} {}", of_a_struct(words), of_a_struct(&words[1..3]));
    println!("{:?}", of_an_enum(numbers));
    println!("{:?} {:?}", after_the_loop(numbers), after_the_loop(&numbers[..1]));
    println!("{} {}", sometimes(numbers), in_two_loops(numbers));
}
