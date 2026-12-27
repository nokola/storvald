---
date: 2026-12-25
---
# Compiler? Interpreter? Let's have both! Rinko - the Rust Interpiler

Rust is surprisingly hard to interpret language, in part because a line of Rust often doesn't say what it does. 

The answer lies in types, which can be written somewhere else, even further down. JavaScript can look at the value and go: each value knows its type. A Rust value is only bytes.

Some examples:

1. A type is set further in the file

```
let x = "300".parse()?;
// … 20 lines later
set_volume(x);      // takes a u8
```

2. Same words building different things

```
let names = list.collect();
```

A `Vec` keeps duplicates, a `HashSet` drops them, a `String` glues everything together. Only the type of `names` tells. `sum()`, `into()` and `Default::default()` work the same way.

3. Plain numbers

```
let a = 200;
let b = a + 100;    // 300, or a panic?
send_byte(a);       // takes a u8, so: a panic
```

4. Which method is it?

```
let b = a.clone();
```

For an `Rc`, this counts one more owner. For a `Vec`, it copies everything. For a reference to a type that has no `clone`, it copies only the reference. Which `use` lines stand at the top of the file matters too.

5. Generated code

`#[derive(Serialize)]` is a program that writes code. It has to be built and run before your first line can be.

6. `std` - the standard library

`Vec` and `HashMap` are Rust code themselves, working on raw memory. If a quick interpreter stores a number as "value plus type", they read garbage. So memory has to look exactly as rustc lays it out.

TL;DR; non-trivial

## What can we do? Enter `Rinko`

Of course, in [Storvald](https://storvald.dev), I'd like to have Rust hot reload that gets erased for published app so I get all the benefits - fast dev cycle (think Godot-like) and hardcore metal performance (yay, Rust).

If you are curious - it ended up being faster than Godot for hot reload, slower for initial build, and saves state similarly-ish.

Rinko is a new "interpreter" that JIT-compiles rust code with several goals:

1. Instant hot reload. 300ms or less. 50ms is ideal, 100ms is good.
2. 3x-4x slower than Rust in dev mode, at most. Usually less
3. Hot state - reloading keeps struct values, and visible stuff. Including struct changes, will propagate old values
4. (nice benefit) Faster than JavaScript, definitely faster than gdscript.

## **How Rinko works**

The idea: after a small change, almost everything in your program is still right. So Rinko remakes only the function you changed, and puts it into the program while it runs.

**At the first start**

1. cargo and rustc build the crates you didn't write, plus a small program called the player. That takes minutes, once.
2. Rinko reads your code with rust-analyzer's crates, which work out every type.
3. It turns each function your program uses into machine code, and sends that to the player.
4. The player puts the code into memory and calls your `main`. Your app runs as real machine code.

**When you save**

1. Rinko finds which function changed, and which others depend on that change. Often it's only one.
2. It makes new machine code for those alone.
3. The player swaps it in between two frames. Each function has a fixed address with a jump behind it, and Rinko only changes where the jump leads.
4. Your values stay in memory, untouched. If you add a field to a struct, Rinko moves the old values over by field name.
5. If the change has a mistake, nothing is swapped. The app runs on, and the pane shows the line.

## **What you gain**

| **For changed line in a PROJECT**     | **cargo INCREMENTAL build**   | **Rinko Hot Reload**                                      |
| ------------------------------------- | ----------------------------- | --------------------------------------------------------- |
| New Rust app from Storvald's template | 4\.8 s                        | new code in about 5 ms, on screen in about 150 ms         |
| Storvald (large project)              | about 8 s                     | new code in 20 to 40 ms, on screen in about 100 to 140 ms |
| Where you are afterwards              | app starts from the beginning | same page, same values                                    |

- **You stay where you were.** With cargo you also click your way to the UI you were working on. That often costs more than the build.
- **A panic doesn't end Rinko-powered app.** Fix the crash, save, and it goes on.
- **Tests:** after a save, only tests that reach changed code run again.
- **AI sessions works the same way:** they change a line and AI can see the result in the running app.
- **Only while you develop:** published app runs at full speed with nothing of Rinko in it.

## **What it costs**

- **Speed:** during local dev your own code takes about twice as long as in a release, up to ten times in a tight loop. Crates from [crates.io](http://crates.io) run at full speed.
- **Memory:** 1 to 4 GB while the app runs, and more for something as large as Storvald IDE.
- **No borrow checking:** Rinko runs code that rustc would refuse for that, so `cargo check` still has the last word.

## **BUT, does it work?😭**

Rinko runs your Rust program while you edit it. A bug in Rinko would be worse than a slow build: you'd be hunting a mistake your code doesn't have. 

So nearly every test asks one question: **does the program do exactly what it does when rustc builds it?**

How it's tested:

- **rustc parity.** Test programs are built by rustc and run by Rinko, and both have to print the same text and end the same way. Some are written by hand. Others are fuzzy-generated, random programs all day. The last 1,660 of them showed no difference.
- **Rinko passes Rust's own tests.** The Rust project has thousands of small programs that test the compiler. 2,537 of them build and run on my PC. In Rinko, **2,500 pass. It refuses 25 and says why, 11 give a wrong answer, and one crashes** (the TODO-s)
- **Other people's tests.** I took 65 crates from [crates.io](http://crates.io), such as `serde_json`, `regex`, `rayon` and `glam`, and ran their own test suites in Rinko. Of the 9,847 tests that pass with cargo, 9,788 pass in Rinko. Most of the missing ones are in a single crate, `tracing`.
- **Editing.** Hot reload has its own way to be wrong: old code that stays behind. So a test makes random edits, one after another. After each one, every function has to be identical to what a fresh start would give.
- **A full day of work.** The last 40 commits of [Storvald](https://storvald.dev) were saved, file by file, into a Storvald that was running. That's 375 saves, with no crash and no old code left behind.
- **My typing mistakes.** 82 typical slips are tested, such as a missing `;` or a wrong argument. Each one has to keep the change out, and name the right line. The opposite counts too: Rinko must never call good code wrong.
- **Crash or hang tests.** Other tests make the app panic, crash or loop forever, delete its files, break its `Cargo.toml` or switch the Git branch. The app has to survive, or say why it can't.
- **Every push** runs all this on Windows, Linux and macOS, with the oldest Rust that Rinko supports, the current one and the next one.

### **Examples of some Rinko bugs, now fixed**

- `f64::NAN` had a minus sign, so a sorted list put it at the wrong end. The tests of `num-traits` caught it.
- `rand` returned 4,194,304 where a number between 0 and 1 belongs. One macro was read wrongly.
- A missing `;` was reported after an edit, but not when the app first started.

⚠️Rinko doesn't check borrows, so `cargo check` still has the last word. Apps with a window have been tested on Windows so far, not yet on Linux or macOS. 

## Where to get it

Rinko is part of the [Storvald repo on GitHub](https://github.com/nokola/storvald). You can use it standalone, or have [Storvald](https://storvald.dev) manage it for you. It just works ™️🤞 LMK of any bugs you encounter on GitHub.

## Why not just call `std`? Isn't that easier?

Why does Rinko care what's inside Rust's standard library? Can't it just forward the call?

It does, wherever it can. For example, `std::fs::read_to_string("a.txt")` function ships in Rust compiled, so Rinko calls it and knows nothing about its insides.

But a lot of `std` is generic, and generic code isn't compiled until somebody uses it:

```rust
struct Moon { name: String, size: f32 }

let mut moons: Vec<Moon> = Vec::new();
moons.push(moon);
moons.iter().filter(|m| m.size > 1.0).count();
```

There is no compiled `Vec<Moon>::push` anywhere, because nobody at Rust knew about `Moon`. rustc makes that function while it builds the app, from the source of `std`. The same goes for `filter` with a closure. So Rinko has to do it too: read the source of `std`, and make machine code from it.

Rust source code is full of things only `std` may use, such as built-in functions of the compiler that have no body. Macros e.g. `println!("{x}")` turn into calls of private formatting functions. When a new Rust version changes any of this, Rinko has to re-understand it.

Each new Rust version can need an update of Rinko. We test with Rust's beta, which comes out six weeks early, so the update is usually ready before you need it.

**What about dynamic dispatch?** One compiled `push` for all types, which is told how large a `Moon` is and how to drop it. Swift can work like that. In Rust there are three catches:

- **Somebody has to write it.** `std` isn't built that way, so we'll need our own `Vec`, `HashMap`, `Option`, iterators and so on. Then the same for every crate with generics, such as `serde`.
- **The data has to match.** `Vec<Moon>` also goes to crates that rustc compiled, and both sides must agree on every byte of it.
- **It's slow.** Each `push` and each step of a loop would go through a pointer, and nothing could be merged into the code around it.

Rinko reads the source. It gets all of `std` and all crates that way, at nearly full speed. It pays with a small fix now and then when Rust changes.
