//! What a project's own code does with `std` on an ordinary day: iterators,
//! collections, text, numbers, files' paths, threads. Each line that comes out
//! uses other functions of `std`, which Rinko makes from their source.

use std::collections::{BTreeMap, BTreeSet, BinaryHeap, HashMap, HashSet, VecDeque};
use std::fmt;
use std::ops::ControlFlow;
use std::rc::Rc;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex, OnceLock, RwLock, mpsc};
use std::time::Duration;

trait Page {
    fn has_bar(&self) -> bool;
}

struct Home(bool);

impl Page for Home {
    fn has_bar(&self) -> bool {
        self.0
    }
}

fn iterators() {
    let pages: Vec<Option<Box<dyn Page>>> = vec![None, Some(Box::new(Home(false))), Some(Box::new(Home(true)))];
    println!("{:?}", pages.iter().map(|page| page.as_ref().map(|page| page.has_bar())).collect::<Vec<_>>());
    let numbers = [3, 1, 4, 1, 5, 9, 2, 6, 5, 3];
    println!("{:?} {:?} {:?}", numbers.iter().max(), numbers.iter().min_by_key(|x| (**x - 4i32).abs()), numbers.iter().rposition(|x| *x == 5));
    println!("{:?}", numbers.iter().skip(2).step_by(3).collect::<Vec<_>>());
    println!("{:?}", numbers.iter().chain(&[7, 8]).rev().take(4).collect::<Vec<_>>());
    println!("{:?}", numbers.iter().skip_while(|x| **x != 5).take_while(|x| **x != 3).copied().collect::<Vec<i32>>());
    println!("{:?}", numbers.chunks(3).map(|part| part.iter().sum::<i32>()).collect::<Vec<_>>());
    println!("{:?}", numbers.windows(2).filter(|pair| pair[0] < pair[1]).count());
    println!("{:?}", numbers.iter().scan(0, |sum, x| { *sum += x; Some(*sum) }).collect::<Vec<_>>());
    println!("{:?}", numbers.iter().flat_map(|x| 0..*x % 3).collect::<Vec<_>>());
    println!("{:?}", numbers.iter().enumerate().filter_map(|(at, x)| (x % 2 == 0).then_some(at)).collect::<Vec<_>>());
    let (left, right): (Vec<i32>, String) = numbers.iter().copied().zip("abcdefghij".chars()).unzip();
    println!("{left:?} {right}");
    println!("{:?}", numbers.iter().partition::<Vec<i32>, _>(|x| **x > 3));
    println!("{:?} {:?}", numbers.iter().try_fold(0i8, |sum, x| sum.checked_add(*x as i8 * 9)), numbers.iter().product::<i32>());
    println!("{:?}", numbers.iter().map(|x| x.to_string()).reduce(|a, b| a + "-" + &b));
    let mut peek = numbers.iter().peekable();
    while let Some(x) = peek.next_if(|x| **x < 5) {
        print!("{x} ");
    }
    println!("then {:?} {:?}", peek.peek().copied(), peek.last());
    println!("{:?}", ["1", "2", "x"].iter().map(|text| text.parse::<u8>()).collect::<Result<Vec<_>, _>>().map_err(|why| why.to_string()));
    println!("{:?}", [Some(1), Some(2)].into_iter().sum::<Option<i32>>());
    println!("{:?} {}", (1..=4).rev().map(|x| x * x).collect::<VecDeque<_>>(), (1..10).cmp(1..9) as i32);
    println!("{:?}", std::iter::successors(Some(1u32), |x| x.checked_mul(10)).last());
    println!("{:?}", std::iter::repeat_with(|| 2).take(3).chain(std::iter::once(9)).cycle().skip(2).take(5).collect::<Vec<_>>());
    println!("{:?}", numbers.iter().is_sorted_by_key(|x| -*x));
    println!("{:?}", numbers.iter().inspect(|_| {}).max_by(|a, b| a.cmp(b)).into_iter().fuse().size_hint());
    println!("{} {}", pages.iter().flatten().any(|page| page.has_bar()), pages.iter().flatten().all(|page| page.has_bar()));
    println!("{:?} {:?}", pages.iter().flatten().position(|page| page.has_bar()), pages.iter().rev().flatten().find(|page| !page.has_bar()).is_some());
}

/// Iterators that stop early, each over a chain of adapters that hand the
/// reason to stop on to each other.
fn stops_early() {
    let numbers = [3, 1, 4, 1, 5, 9, 2, 6, 5, 3];
    let below = |limit: i32| move |sum: i32, x: i32| (sum + x < limit).then_some(sum + x);
    println!("{:?} {:?}", numbers.into_iter().try_fold(0, below(100)), numbers.into_iter().fuse().try_fold(0, below(20)));
    println!("{:?}", numbers.iter().copied().skip(1).step_by(2).take(3).chain([7]).try_fold(0, below(12)));
    println!("{:?}", numbers.iter().copied().peekable().map_while(|x| (x < 9).then_some(x * 2)).try_rfold_all(below(1000)));
    println!("{:?}", numbers.iter().flat_map(|x| 0..*x).filter(|x| x % 2 == 1).try_fold(0, below(9)));
    println!("{:?}", numbers.iter().try_for_each(|x| if *x < 9 { Ok(()) } else { Err(format!("{x} is too much")) }));
    println!("{:?}", numbers.chunks(4).enumerate().try_for_each(|(at, part)| if part.contains(&9) { ControlFlow::Break(at) } else { ControlFlow::Continue(()) }));
    println!("{:?}", numbers.iter().rev().skip(1).skip_while(|x| **x > 4).try_fold(1u8, |all, x| all.checked_mul(*x as u8).ok_or(all)));
    println!("{:?}", numbers.iter().zip("ab-d".chars()).scan(10, |left, (x, letter)| { *left -= x; Some((*left, letter)) }).inspect(|_| {}).find_map(|(left, letter)| (letter == '-').then_some(left)));
    println!("{:?}", (0..3).flat_map(|x| (0..3).map(move |y| (x, y))).cycle().skip(4).position(|at| at == (0, 1)));
    println!("{:?} {:?}", [Ok(1), Err("no"), Ok(3)].into_iter().sum::<Result<i32, _>>(), ["4", "5"].iter().map(|text| text.parse::<i32>().ok()).product::<Option<i32>>());
    println!("{:?}", [Some(vec![1, 2]), None, Some(vec![3])].iter().flatten().flatten().rposition_from(3));
    println!("{:?}", numbers.array_chunks_sum());
}

/// `?` in a closure ends the closure alone.
fn question_marks() {
    let ages = HashMap::from([("Al", "41"), ("Bo", "old")]);
    let age = |name: &str| -> Option<i32> { Some(ages.get(name)?.parse::<i32>().ok()? + 1) };
    println!("{:?} {:?} {:?}", age("Al"), age("Bo"), age("Cy"));
    let read = |name: &str| -> Result<i32, Box<dyn std::error::Error>> {
        let text = ages.get(name).ok_or("nobody")?;
        Ok(text.parse::<i32>()? * 2)
    };
    println!("{:?} {:?} {}", read("Al").ok(), read("Bo").map_err(|why| why.to_string()), read("Cy").unwrap_err());
    let search = |wanted: i32| -> ControlFlow<(usize, usize)> {
        for (at, row) in [[1, 2], [3, 4]].iter().enumerate() {
            row.iter().enumerate().try_for_each(|(column, x)| if *x == wanted { ControlFlow::Break((at, column)) } else { ControlFlow::Continue(()) })?;
        }
        ControlFlow::Continue(())
    };
    println!("{:?} {:?} {:?}", search(3), search(5), search(2).is_break());
    let firsts: Option<Vec<char>> = ["ab", "cd"].iter().map(|word| { let first = word.chars().next()?; Some(first.to_ascii_uppercase()) }).collect();
    println!("{firsts:?} {:?}", ["ab", ""].iter().map(|word| word.chars().next()).collect::<Option<String>>());
}

trait Folds: Iterator<Item = i32> + Sized {
    fn try_rfold_all(self, add: impl FnMut(i32, i32) -> Option<i32>) -> Option<i32> {
        self.collect::<VecDeque<i32>>().into_iter().rev().try_fold(0, add)
    }
}

impl<I: Iterator<Item = i32>> Folds for I {}

trait Counts<'a>: DoubleEndedIterator<Item = &'a i32> + Sized {
    fn rposition_from(self, wanted: i32) -> Option<usize> {
        self.rev().enumerate().try_fold(None, |_, (at, x)| if *x == wanted { Err(at) } else { Ok(None::<usize>) }).err()
    }
}

impl<'a, I: DoubleEndedIterator<Item = &'a i32>> Counts<'a> for I {}

trait Chunks {
    fn array_chunks_sum(&self) -> Option<i32>;
}

impl Chunks for [i32] {
    fn array_chunks_sum(&self) -> Option<i32> {
        self.chunks_exact(3).map(|part| part.first()?.checked_add(*part.last()?)).try_fold(0i32, |sum, x| sum.checked_add(x?))
    }
}

fn slices() {
    let mut all = vec![5, 3, 8, 1, 9, 2, 7];
    all.sort_unstable_by(|a, b| b.cmp(a));
    println!("{all:?} {:?} {:?}", all.binary_search_by(|x| 7.cmp(x)), all.partition_point(|x| *x > 4));
    all.retain(|x| x % 2 == 1);
    all.extend_from_slice(&[4, 4, 6]);
    all.dedup();
    all.insert(1, 100);
    println!("{all:?} {:?} {:?}", all.drain(1..3).collect::<Vec<_>>(), all.split_off(2));
    let (left, right) = [1, 2, 3, 4, 5].split_at(2);
    println!("{left:?} {right:?} {:?} {:?}", right.split_first(), right.concat_with(left));
    println!("{:?}", [1, 0, 2, 3, 0, 4].split(|x| *x == 0).map(<[i32]>::len).collect::<Vec<_>>());
    let mut turned = [1, 2, 3, 4, 5, 6];
    turned.rotate_left(2);
    turned[1..4].reverse();
    turned.swap(0, 5);
    println!("{turned:?} {:?} {}", turned.iter().rev().collect::<Vec<_>>(), turned.contains(&4));
    let mut words = vec!["pear".to_string(), "fig".into(), "apple".into()];
    words.sort_by_key(|word| word.len());
    println!("{} {:?} {:?}", words.join(", "), words.first(), words.iter().map(String::as_str).collect::<Vec<_>>().concat());
    println!("{:?}", [[1, 2], [3, 4]].as_flattened().iter().rev().collect::<Vec<_>>());
    println!("{:?} {:?}", [3u8; 4].starts_with(&[3, 3]), vec![1.5f32, -2.0, 0.25].into_iter().fold(f32::NEG_INFINITY, f32::max));
    let boxed: Box<[u8]> = vec![1, 2, 3].into_boxed_slice();
    println!("{:?} {:?}", boxed.to_vec().splice(1..2, [7, 7]).collect::<Vec<_>>(), <[u8; 3]>::try_from(&boxed[..]));
}

trait ConcatWith {
    fn concat_with(&self, other: &Self) -> Vec<i32>;
}

impl ConcatWith for [i32] {
    fn concat_with(&self, other: &[i32]) -> Vec<i32> {
        [self, other].concat()
    }
}

fn collections() {
    let mut ages: HashMap<String, u32> = HashMap::from([("Al".to_string(), 41), ("Bo".to_string(), 17)]);
    ages.entry("Al".into()).and_modify(|age| *age += 1).or_insert(0);
    ages.entry("Cy".into()).or_insert_with(|| 5);
    ages.retain(|_, age| *age > 10);
    let mut sorted: Vec<_> = ages.iter().collect();
    sorted.sort();
    println!("{sorted:?} {:?} {}", ages.get("Zed"), ages.contains_key("Al"));
    println!("{:?} {:?}", ages.remove("Bo"), ages.len());
    let mut tree: BTreeMap<i32, &str> = (0..20).map(|x| (x * 7 % 20, "x")).collect();
    tree.insert(3, "three");
    println!("{:?} {:?}", tree.range(2..5).collect::<Vec<_>>(), tree.first_key_value());
    println!("{:?}", tree.pop_last());
    println!("{:?} {}", tree.split_off(&10).keys().collect::<Vec<_>>(), tree.len());
    let (a, b): (BTreeSet<i32>, BTreeSet<i32>) = ((1..6).collect(), (4..9).collect());
    println!("{:?} {:?} {:?}", a.intersection(&b).collect::<Vec<_>>(), a.union(&b).count(), &a - &b);
    let seen: HashSet<char> = "hello".chars().collect();
    println!("{} {}", seen.len(), seen.is_superset(&"leo".chars().collect()));
    let mut heap = BinaryHeap::from(vec![3, 9, 4]);
    heap.push(7);
    println!("{:?} {:?} {:?}", heap.pop(), heap.peek().copied(), heap.clone().into_sorted_vec());
    let mut line: VecDeque<u8> = VecDeque::with_capacity(4);
    for x in 0..9 {
        if line.len() == 4 {
            line.pop_front();
        }
        line.push_back(x);
    }
    line.make_contiguous().sort_by(|a, b| b.cmp(a));
    println!("{line:?} {:?} {:?}", line.iter().rev().next(), line.range(1..3).collect::<Vec<_>>());
}

fn text() {
    let line = "  The quick brown fox, jumps; over 13 lazy dogs. Ünïcödé 🦊  ";
    println!("[{}] {:?}", line.trim(), line.trim_start().split_once(' '));
    println!("{:?}", line.split([',', ';']).map(str::trim).collect::<Vec<_>>());
    println!("{:?} {:?} {:?}", line.find("fox"), line.rfind(char::is_numeric), line.char_indices().filter(|(_, c)| c.is_uppercase()).collect::<Vec<_>>());
    println!("{} {} {}", line.to_uppercase(), line.replace("lazy ", ""), line.matches('o').count());
    println!("{:?} {:?}", line.bytes().rev().nth(4), line.chars().rev().skip(2).take(3).collect::<String>());
    println!("{:?}", "a=1\r\nb = 2\n\nc=3".lines().filter_map(|line| line.split_once('=')).map(|(name, value)| (name.trim(), value.trim().parse::<i32>().unwrap_or(-1))).collect::<Vec<_>>());
    println!("{:?} {:?} {:?}", "x".repeat(3), "abc".strip_prefix("a"), "one two  three".split_whitespace().rev().collect::<Vec<_>>());
    println!("{:?} {:?} {:?}", "12.50".parse::<f64>(), "abc".parse::<u32>().map_err(|why| why.to_string()), "true".parse::<bool>());
    println!("{:>8}|{:<6}|{:^7}|{:+}|{:08.3}|{:#x}|{:#010b}|{:e}", "ab", "cd", "ef", 5, -3.14159, 255, 5, 1234.5);
    println!("{:?} {:#?}", ("a\"b\n", 'c', 1.0f32, [Some(1), None]), Point { x: 1, y: Some("two") });
    println!("{0:>1$} {2:.3$} {name:?}", 7, 4, 1.23456, 2, name = "named");
    let mut out = String::from("start");
    out.insert_str(0, ">> ");
    out.push('!');
    out.truncate(7);
    println!("{out} {:?} {:?} {}", out.pop(), out.char_indices().nth(2), String::from_utf8_lossy(&[72, 105, 255]));
    println!("{:?} {}", 'ß'.to_uppercase().collect::<String>(), char::from_digit(7, 10).map_or('?', |c| c.to_ascii_uppercase()));
    println!("{:?}", "a,b,,c".splitn(3, ',').chain("x-y".rsplit('-')).collect::<Vec<_>>());
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Default)]
struct Point<T> {
    x: i32,
    y: T,
}

impl<T: fmt::Display> fmt::Display for Point<T> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.pad(&format!("({}, {})", self.x, self.y))
    }
}

fn numbers() {
    println!("{:?} {:?} {:?} {}", 250u8.checked_add(10), 250u8.saturating_add(10), 250u8.overflowing_add(10), 250u8.wrapping_add(10));
    println!("{} {} {} {}", 17i32.rem_euclid(5), (-17i32).rem_euclid(5), (-17i32).div_euclid(5), 2i32.pow(10));
    println!("{} {} {} {}", 40u32.leading_zeros(), 40u32.trailing_zeros(), 0b1011u8.count_ones(), 1u32.rotate_right(1));
    println!("{:.4} {:.4} {:.4} {:.4}", 2f32.sqrt(), 1f64.atan2(2.0), 0.5f32.sin_cos().0, 2f64.powf(0.5).ln());
    println!("{} {} {} {}", 2.5f32.round(), (-2.5f32).floor(), 7.9f32 as u8, -1.0f32 as u8);
    println!("{:?} {:?} {}", 1.0f32.partial_cmp(&f32::NAN), 1.0f32.total_cmp(&2.0), f32::EPSILON);
    println!("{:?} {} {}", 3.7f32.clamp(0.0, 1.0), 10u8.abs_diff(13), u64::from_str_radix("ff", 16).unwrap_or(0));
    println!("{:?} {:?} {}", u8::try_from(300i32).is_err(), i16::from_le_bytes([1, 2]), 1u64.to_be_bytes().iter().map(|byte| byte.to_string()).collect::<String>());
    println!("{:>10} {}", Point { x: 1, y: 2.5 }, Point { x: 3, y: "a" } < Point { x: 3, y: "b" });
    println!("{:?} {:?}", Duration::from_millis(1500) + Duration::from_secs(2), Duration::from_secs_f32(0.25).as_millis());
}

fn shared() {
    static CALLS: AtomicUsize = AtomicUsize::new(0);
    static NAME: OnceLock<String> = OnceLock::new();
    thread_local!(static MINE: std::cell::Cell<u32> = const { std::cell::Cell::new(1) });
    let total = Arc::new(Mutex::new(0));
    let threads: Vec<_> = (0..4).map(|number| {
        let total = total.clone();
        std::thread::spawn(move || {
            CALLS.fetch_add(1, Ordering::Relaxed);
            MINE.set(MINE.get() + number);
            *total.lock().unwrap() += MINE.get();
            NAME.get_or_init(|| "once".to_string()).len()
        })
    }).collect();
    let lengths: usize = threads.into_iter().map(|thread| thread.join().unwrap()).sum();
    println!("{} {lengths} {} {:?} {}", *total.lock().unwrap(), CALLS.load(Ordering::Relaxed), NAME.get(), MINE.get());
    let (to, from) = mpsc::channel();
    std::thread::scope(|scope| {
        for number in 0..3 {
            let to = to.clone();
            scope.spawn(move || to.send(number * number).unwrap());
        }
    });
    drop(to);
    let mut got: Vec<i32> = from.iter().collect();
    got.sort();
    println!("{got:?} {:?}", from.try_recv());
    let lock = RwLock::new(vec![1]);
    lock.write().unwrap().push(2);
    println!("{:?} {}", lock.read().unwrap(), Arc::strong_count(&total));
    let text: Rc<str> = "shared".into();
    let weak = Rc::downgrade(&text);
    println!("{:?} {}", weak.upgrade(), Rc::ptr_eq(&text, &text.clone()));
}

fn errors() -> Result<(), Box<dyn std::error::Error>> {
    let path = std::path::Path::new("folder/file.tar.gz");
    println!("{:?} {:?} {:?} {:?}", path.extension(), path.file_stem(), path.parent(), path.with_extension("zip"));
    println!("{:?}", path.components().map(|part| part.as_os_str().len()).collect::<Vec<_>>());
    println!("{}", std::fs::read_to_string("no/such/file").map_err(|why| format!("{:?}", why.kind())).unwrap_err());
    let number: i32 = "12".parse()?;
    println!("{number} {:?}", std::env::var("NO_SUCH_VARIABLE_HERE"));
    let _: u8 = "300".parse()?;
    Ok(())
}

/// Where it was called.
///
/// By a pointer: where it stands itself, without what is written over it.
#[track_caller]
fn place() -> (u32, u32) {
    let at = std::panic::Location::caller();
    (at.line(), at.column())
}

fn places() {
    let by_pointer: fn() -> (u32, u32) = std::hint::black_box(place);
    println!("{:?} {:?}", place(), by_pointer());
}

fn main() {
    places();
    iterators();
    stops_early();
    question_marks();
    slices();
    collections();
    text();
    numbers();
    shared();
    println!("{}", errors().unwrap_err());
}
