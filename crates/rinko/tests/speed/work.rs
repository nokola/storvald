//! Work of the kinds a project's own code does. `main` does what it is told, and
//! answers with how long it took and what came out.

use std::collections::HashMap;
use std::fmt::Write as _;
use std::hint::black_box;
use std::io::{BufRead, BufReader, Write as _};
use std::net::TcpStream;
use std::time::{Duration, Instant};

#[derive(Clone, Copy)]
struct Star {
    x: f32,
    y: f32,
}

/// The rules of the game template, with many stars.
struct Game {
    ship_x: f32,
    stars: Vec<Star>,
    caught: u32,
    random: u32,
}

impl Game {
    fn next_unit(&mut self) -> f32 {
        self.random ^= self.random << 13;
        self.random ^= self.random >> 17;
        self.random ^= self.random << 5;
        (self.random >> 8) as f32 / (1u32 << 24) as f32
    }

    fn step(&mut self, dt_sec: f32) {
        while self.stars.len() < 1000 {
            let x: f32 = 0.05 + self.next_unit() * 0.9;
            self.stars.push(Star { x, y: 0.0 });
        }
        let fall: f32 = 0.35 * dt_sec;
        let ship_x: f32 = self.ship_x;
        let mut caught = 0;
        self.stars.retain_mut(|star| {
            let was_above: bool = star.y < 0.9;
            star.y += fall;
            let is_caught: bool = was_above && star.y >= 0.9 && (star.x - ship_x).abs() <= 0.06;
            caught += u32::from(is_caught);
            !is_caught && star.y <= 1.0
        });
        self.caught += caught;
    }
}

fn game() -> u32 {
    let mut game = Game { ship_x: 0.5, stars: Vec::new(), caught: 0, random: 7 };
    for _ in 0..60 {
        game.step(1.0 / 60.0);
    }
    game.caught
}

/// Every pair of 200 bodies, by index.
fn bodies() -> f32 {
    let mut places: Vec<[f32; 3]> = (0..200).map(|at| [at as f32, (at * 7 % 13) as f32, (at * 3 % 5) as f32]).collect();
    let mut speeds: Vec<[f32; 3]> = vec![[0.0; 3]; places.len()];
    for one in 0..places.len() {
        for other in 0..places.len() {
            let mut distance: f32 = 0.01;
            let mut way: [f32; 3] = [0.0; 3];
            for axis in 0..3 {
                way[axis] = places[other][axis] - places[one][axis];
                distance += way[axis] * way[axis];
            }
            let pull: f32 = 1.0 / (distance * distance.sqrt());
            for axis in 0..3 {
                speeds[one][axis] += way[axis] * pull;
            }
        }
    }
    for (place, speed) in places.iter_mut().zip(&speeds) {
        for axis in 0..3 {
            place[axis] += speed[axis] * 0.01;
        }
    }
    places.iter().map(|place| place[0] + place[1] + place[2]).sum()
}

/// A chain of small closures.
fn chain() -> u64 {
    (0..20_000u64).map(|x| x * 3).filter(|x| x % 2 == 0).zip(1..).map(|(x, at): (u64, u64)| x ^ at).take_while(|x| *x < 1 << 40).sum()
}

fn words_counted() -> usize {
    let text: String = "the star falls and the ship catches the star that falls ".repeat(40);
    let mut counts: HashMap<&str, usize> = HashMap::new();
    for word in text.split_whitespace() {
        *counts.entry(word).or_default() += 1;
    }
    counts.values().max().copied().unwrap_or(0)
}

fn sorting() -> u32 {
    let mut random: u32 = 1;
    let mut all: Vec<(u32, String)> = Vec::new();
    for _ in 0..1000 {
        random ^= random << 13;
        random ^= random >> 17;
        random ^= random << 5;
        all.push((random % 100, random.to_string()));
    }
    all.sort_by(|a, b| a.0.cmp(&b.0).then_with(|| a.1.cmp(&b.1)));
    all[500].0
}

fn text() -> usize {
    let mut out = String::new();
    for at in 0..300 {
        _ = write!(out, "{at}: {:.2} of {:>6} | ", at as f32 / 7.0, at * at);
    }
    out.len()
}

trait Shape {
    fn area(&self) -> f32;
}

struct Circle(f32);
struct Square(f32);

impl Shape for Circle {
    fn area(&self) -> f32 {
        self.0 * self.0 * 3.14
    }
}

impl Shape for Square {
    fn area(&self) -> f32 {
        self.0 * self.0
    }
}

fn shapes() -> f32 {
    let all: Vec<Box<dyn Shape>> = (0..1000).map(|at| if at % 2 == 0 { Box::new(Circle(at as f32)) as Box<dyn Shape> } else { Box::new(Square(at as f32)) }).collect();
    all.iter().map(|shape| shape.area()).fold(0.0, f32::max)
}

/// A grid of cells, a byte each, one step of Life.
fn grid() -> usize {
    const SIDE: usize = 128;
    let mut cells: Vec<u8> = (0..SIDE * SIDE).map(|at| (at * at % 7 < 3) as u8).collect();
    let before: Vec<u8> = cells.clone();
    for y in 1..SIDE - 1 {
        for x in 1..SIDE - 1 {
            let mut near: u8 = 0;
            for (dx, dy) in [(0, 0), (1, 0), (2, 0), (0, 1), (2, 1), (0, 2), (1, 2), (2, 2)] {
                near += before[(y + dy - 1) * SIDE + x + dx - 1];
            }
            cells[y * SIDE + x] = matches!((before[y * SIDE + x], near), (1, 2 | 3) | (0, 3)) as u8;
        }
    }
    cells.iter().map(|cell| *cell as usize).sum()
}

/// The best of many times, in nanoseconds.
fn best_of<T: std::fmt::Debug>(mut work: impl FnMut() -> T) -> String {
    let started: Instant = Instant::now();
    let mut best: Duration = Duration::MAX;
    let mut count: u32 = 0;
    while count < 5 || started.elapsed() < Duration::from_millis(60) {
        let one: Instant = Instant::now();
        black_box(work());
        best = best.min(one.elapsed());
        count += 1;
    }
    format!("{} {:?}", best.as_nanos(), work())
}

/// The first argument is the address of who tells it what to do, a word a line.
fn main() {
    let mut answers: TcpStream = TcpStream::connect(std::env::args().nth(1).unwrap()).unwrap();
    let words = BufReader::new(answers.try_clone().unwrap());
    for word in words.lines().map_while(Result::ok) {
        let answer: String = match word.as_str() {
            "game" => best_of(game),
            "bodies" => best_of(bodies),
            "chain" => best_of(chain),
            "words" => best_of(words_counted),
            "sorting" => best_of(sorting),
            "text" => best_of(text),
            "shapes" => best_of(shapes),
            "grid" => best_of(grid),
            _ => panic!("no work of this name: {word}"),
        };
        answers.write_all(format!("{answer}
").as_bytes()).unwrap();
    }
}
