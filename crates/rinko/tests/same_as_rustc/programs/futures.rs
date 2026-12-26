//! `async` functions and blocks: where they wait, what they keep meanwhile,
//! and in which order they drop it.

use std::cell::{Cell, RefCell};
use std::collections::VecDeque;
use std::fmt::Display;
use std::future::{Future, IntoFuture, poll_fn, ready};
use std::pin::{Pin, pin};
use std::rc::Rc;
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::task::{Context, Poll, Wake, Waker};

/// Says when it is dropped.
struct Loud(&'static str);

impl Drop for Loud {
    fn drop(&mut self) {
        println!("    drop {}", self.0);
    }
}

/// Nothing reaches what comes after its `return`.
#[allow(unreachable_code)]
async fn returns_first() -> u32 {
    let kept = Loud("kept");
    return 3;
    ready(kept.0.len()).await;
    panic!("never");
}

struct Counter(AtomicUsize);

impl Wake for Counter {
    fn wake(self: Arc<Self>) {
        self.0.fetch_add(1, Ordering::SeqCst);
    }
}

/// Polls until it is ready, and prints how often that took.
fn run<T>(name: &str, future: impl Future<Output = T>) -> T {
    println!("{name}");
    let wakes = Arc::new(Counter(AtomicUsize::new(0)));
    let waker = Waker::from(wakes.clone());
    let mut context = Context::from_waker(&waker);
    let mut future = pin!(future);
    let mut polls = 0;
    loop {
        polls += 1;
        if let Poll::Ready(value) = future.as_mut().poll(&mut context) {
            println!("  ready after {polls} polls, {} wakes", wakes.0.load(Ordering::SeqCst));
            return value;
        }
        println!("  waits");
    }
}

/// Polls a few times, then drops it.
fn run_in_part<T>(name: &str, polls: usize, future: impl Future<Output = T>) {
    println!("{name}, dropped after {polls} polls");
    let mut context = Context::from_waker(Waker::noop());
    let mut future = Box::pin(future);
    for _ in 0..polls {
        let is_ready = future.as_mut().poll(&mut context).is_ready();
        println!("  polled, ready: {is_ready}");
    }
    drop(future);
    println!("  gone");
}

/// Waits this often.
struct Turns(u32);

impl Future for Turns {
    type Output = u32;

    fn poll(mut self: Pin<&mut Self>, context: &mut Context<'_>) -> Poll<u32> {
        if self.0 == 0 {
            return Poll::Ready(7);
        }
        self.0 -= 1;
        context.waker().wake_by_ref();
        Poll::Pending
    }
}

async fn add(a: u32, b: u32) -> u32 {
    let a = a + Turns(1).await;
    let b = b + Turns(a / 5).await;
    a + b
}

async fn keeps_things(name: String, loud: Loud) -> usize {
    let first = Loud("first");
    let text = format!("{name} and {}", first.0);
    let part = &text[2..];
    Turns(1).await;
    let second = Loud("second");
    println!("  {part} {} {}", loud.0, second.0);
    drop(first);
    Turns(1).await;
    println!("  {}", second.0);
    text.len()
}

async fn moves_on_one_way(takes: bool) {
    let loud = Loud("maybe moved");
    let boxed = Box::new(Loud("boxed"));
    if takes {
        let inside = loud;
        Turns(1).await;
        println!("  has {}", inside.0);
    }
    Turns(1).await;
    if !takes {
        drop(boxed);
    }
    Turns(1).await;
    println!("  end");
}

async fn takes_apart((a, _, ref c): (Loud, Loud, Loud), _: Loud) {
    println!("  {} {}", a.0, c.0);
    Turns(1).await;
    println!("  end");
}

async fn temporaries() -> usize {
    async fn of(value: &Loud) -> usize {
        Turns(1).await;
        value.0.len()
    }
    let sum = of(&Loud("one")).await + of(&Loud("three")).await;
    match Loud("looked at").0.len() + of(&Loud("two")).await {
        0 => println!("  zero"),
        count => println!("  {count}"),
    }
    if of(&Loud("condition")).await > 3 {
        println!("  long");
    }
    sum
}

async fn stops_early(input: &[&str]) -> Result<i32, std::num::ParseIntError> {
    let _loud = Loud("early");
    let mut sum = 0;
    for text in input {
        let number: i32 = async { text.parse() }.await?;
        Turns(1).await;
        if number == 0 {
            return Ok(-1);
        }
        sum += number;
    }
    Ok(sum)
}

async fn loops() -> Vec<String> {
    let mut found = Vec::new();
    let mut index = 0;
    let words = ["a", "bb", "ccc", "dddd"];
    'outer: loop {
        for (at, word) in words.iter().enumerate().skip(index) {
            let shown = Turns(at as u32 % 2).await;
            if at == 1 {
                index = 2;
                found.push(format!("{word}!"));
                continue 'outer;
            }
            if word.len() == 4 {
                break 'outer;
            }
            found.push(format!("{word}{shown}"));
        }
    }
    while let Some(last) = found.pop() {
        if Turns(1).await == 7 && last.len() == 4 {
            found.push(last);
            break;
        }
    }
    found
}

fn fibonacci(n: u32) -> Pin<Box<dyn Future<Output = u64>>> {
    Box::pin(async move {
        if n < 2 {
            return n.into();
        }
        fibonacci(n - 1).await + fibonacci(n - 2).await
    })
}

async fn counts_down(n: u32) -> u32 {
    if n == 0 {
        return Turns(1).await;
    }
    Box::pin(counts_down(n - 1)).await + 1
}

async fn join<A: Future, B: Future>(a: A, b: B) -> (A::Output, B::Output) {
    let (mut a, mut b) = (pin!(a), pin!(b));
    let (mut left, mut right) = (None, None);
    poll_fn(|context| {
        if left.is_none()
            && let Poll::Ready(value) = a.as_mut().poll(context)
        {
            left = Some(value);
        }
        if right.is_none()
            && let Poll::Ready(value) = b.as_mut().poll(context)
        {
            right = Some(value);
        }
        if left.is_some() && right.is_some() { Poll::Ready(()) } else { Poll::Pending }
    })
    .await;
    (left.unwrap(), right.unwrap())
}

async fn first<T>(a: impl Future<Output = T>, b: impl Future<Output = T>) -> T {
    let (mut a, mut b) = (pin!(a), pin!(b));
    poll_fn(|context| match a.as_mut().poll(context) {
        Poll::Ready(value) => Poll::Ready(value),
        Poll::Pending => b.as_mut().poll(context),
    })
    .await
}

trait Shape {
    fn area(&self) -> impl Future<Output = f64>;
    async fn twice(&self) -> f64 {
        self.area().await + self.area().await
    }
}

struct Square(f64);

impl Shape for Square {
    async fn area(&self) -> f64 {
        Turns(1).await;
        self.0 * self.0
    }
}

struct Order {
    item: &'static str,
    count: u32,
}

impl IntoFuture for Order {
    type Output = String;
    type IntoFuture = Pin<Box<dyn Future<Output = String>>>;

    fn into_future(self) -> Self::IntoFuture {
        Box::pin(async move { format!("{} x{}", self.item, self.count + Turns(1).await) })
    }
}

async fn generic<T: Display + Clone>(value: T, times: usize) -> String {
    let mut all = Vec::new();
    for _ in 0..times {
        let copy = value.clone();
        Turns(1).await;
        all.push(copy.to_string());
    }
    all.join("-")
}

struct Channel<T> {
    items: RefCell<VecDeque<T>>,
    is_closed: Cell<bool>,
}

impl<T> Channel<T> {
    async fn receive(&self) -> Option<T> {
        loop {
            if let Some(item) = self.items.borrow_mut().pop_front() {
                return Some(item);
            }
            if self.is_closed.get() {
                return None;
            }
            Turns(1).await;
        }
    }

    async fn send(&self, item: T) {
        while self.items.borrow().len() >= 2 {
            Turns(1).await;
        }
        self.items.borrow_mut().push_back(item);
    }
}

async fn talks() -> Vec<u32> {
    let channel = Rc::new(Channel { items: RefCell::default(), is_closed: Cell::new(false) });
    let sender = channel.clone();
    let sends = async move {
        for item in 0..5 {
            sender.send(item * item).await;
        }
        sender.is_closed.set(true);
    };
    let receives = async {
        let mut all = Vec::new();
        while let Some(item) = channel.receive().await {
            all.push(item);
        }
        all
    };
    join(sends, receives).await.1
}

fn main() {
    println!("{}", run("add", add(1, 2)));
    println!("{}", run("keeps", keeps_things("name".to_string(), Loud("parameter"))));
    for polls in 0..4 {
        run_in_part("keeps", polls, keeps_things("name".to_string(), Loud("parameter")));
    }
    for takes in [true, false] {
        run("moves", moves_on_one_way(takes));
        for polls in 1..4 {
            run_in_part("moves", polls, moves_on_one_way(takes));
        }
    }
    run("apart", takes_apart((Loud("a"), Loud("b"), Loud("c")), Loud("d")));
    run_in_part("apart", 0, takes_apart((Loud("a"), Loud("b"), Loud("c")), Loud("d")));
    run_in_part("apart", 1, takes_apart((Loud("a"), Loud("b"), Loud("c")), Loud("d")));
    println!("{}", run("temporaries", temporaries()));
    run_in_part("temporaries", 1, temporaries());
    run_in_part("temporaries", 3, temporaries());
    println!("{:?}", run("early", stops_early(&["1", "2", "3"])));
    println!("{:?}", run("early", stops_early(&["1", "0", "3"])));
    println!("{:?}", run("early", stops_early(&["1", "x", "3"])));
    println!("{:?}", run("loops", loops()));
    println!("{}", run("fibonacci", fibonacci(10)));
    println!("{}", run("counts down", counts_down(5)));
    println!("{:?}", run("join", join(add(1, 1), async { "text".to_string() })));
    println!("{}", run("first", first(async { Turns(5).await.to_string() }, async { "quick".to_string() })));
    println!("{}", run("trait", Square(3.0).twice()));
    println!("{}", run("into future", async { Order { item: "tea", count: 2 }.await }));
    println!("{}", run("generic", generic(2.5, 3)));
    println!("{}", run("generic", generic("x", 2)));
    println!("{:?}", run("talks", talks()));
    println!("{}", run("returns first", returns_first()));
    println!("{}", run("ready", async { ready(3).await + poll_fn(|_| Poll::Ready(4)).await }));

    let all: Vec<Pin<Box<dyn Future<Output = usize>>>> =
        vec![Box::pin(temporaries()), Box::pin(async { 5 }), Box::pin(async move { run("inside", generic(1, 1)).len() })];
    for (index, future) in all.into_iter().enumerate() {
        println!("{index}: {}", run("boxed", future));
    }

    let again = std::panic::catch_unwind(|| {
        let mut future = pin!(async { 1 });
        let mut context = Context::from_waker(Waker::noop());
        assert!(future.as_mut().poll(&mut context).is_ready());
        let _ = future.as_mut().poll(&mut context);
    });
    println!("polled after its end: {:?}", again.unwrap_err().downcast_ref::<&str>());
}
