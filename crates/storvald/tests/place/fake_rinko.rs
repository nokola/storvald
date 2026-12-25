//! A stand-in for Rinko, which a test builds with `rustc` alone and has say what
//! it wants (`FakeRinko`).
//!
//! It is called as Rinko is: `rinko run --talk <folder> --bin <name>`. Beside the
//! project's folder lie the files it talks with the test through, for
//! `test --talk <folder>` with `tests` in place of `rinko` in their names, and
//! for `build --talk <folder> --bin <name>` with `build`:
//!
//! - `rinko-says.txt`: a line there is one it says, as soon as the test has
//!   written it. `!fails <words>` has it end with these last words, `!hears
//!   <words>` write them into the other file, and
//!   `!runs <file>` start that program, as Rinko starts the project's.
//!   `!connects <version>` is a program of the project's that says it was built
//!   with that version of `turbodot::inside`. `!saves <ms> <more ms>` is one of
//!   this version: told to end, it takes so long to save, and so much longer until
//!   it is gone. It has `saved` and `gone` written into the other file.
//! - `rinko-hears.txt`: what it was started with after `rinko`, what it is told, and `end`
//!   when it is told no more.

use std::io::{BufRead, BufReader, Write};
use std::net::TcpStream;
use std::path::PathBuf;
use std::process::{Child, Command};
use std::sync::{Mutex, MutexGuard};
use std::time::Duration;

/// Held while a program of the project's runs that has something to save: Rinko
/// ends after it.
static SAVES: Mutex<()> = Mutex::new(());

fn main() {
    let args: Vec<String> = std::env::args().skip(2).collect();
    let folder: PathBuf = PathBuf::from(&args[2]);
    let name: &str = match args[0].as_str() {
        "test" => "tests",
        "build" => "build",
        _ => "rinko",
    };
    let [says, hears]: [PathBuf; 2] = ["says", "hears"].map(|what| folder.with_file_name(format!("{name}-{what}.txt")));
    let hear = move |line: &str| {
        let mut file = std::fs::File::options().create(true).append(true).open(&hears).expect("the test's folder is there");
        // In one piece: the Rinko before this one may write its `end` meanwhile.
        file.write_all(format!("{line}\n").as_bytes()).expect("the disk has room");
    };
    hear(&args.join(" ").replace(&args[2], "<folder>"));
    let hears_too = hear.clone();
    std::thread::spawn(move || {
        for line in std::io::stdin().lock().lines().map_while(Result::ok) {
            hear(&line);
        }
        hear("end");
        drop(SAVES.lock());
        std::process::exit(0);
    });
    let mut said: usize = 0;
    let mut program: Option<Child> = None;
    loop {
        let text: String = std::fs::read_to_string(&says).unwrap_or_default();
        // The last one may be half written.
        let whole: &str = &text[..text.rfind('\n').map_or(0, |end| end + 1)];
        for line in whole.lines().skip(said) {
            said += 1;
            match line.split_once(' ') {
                Some(("!fails", why)) => {
                    eprintln!("{why}");
                    std::process::exit(1);
                }
                Some(("!hears", words)) => hears_too(words),
                Some(("!runs", file)) => program = Some(Command::new(file).spawn().expect("the program starts")),
                // Until Storvald has read it.
                Some(("!connects", version)) => _ = BufReader::new(connect(version)).read_line(&mut String::new()),
                Some(("!saves", times)) => {
                    let (mut program, hears): (TcpStream, _) = (connect("1"), hears_too.clone());
                    let [to_save, to_end]: [Duration; 2] = times.split(' ').map(|ms| Duration::from_millis(ms.parse().expect("a number"))).collect::<Vec<Duration>>().try_into().expect("two");
                    std::thread::spawn(move || {
                        let _until_gone: MutexGuard<'_, ()> = SAVES.lock().expect("one at a time");
                        BufReader::new(&program).lines().for_each(drop);
                        std::thread::sleep(to_save);
                        hears("saved");
                        writeln!(program, "\"Saved\"").expect("Storvald hears it");
                        std::thread::sleep(to_end);
                        hears("gone");
                    });
                }
                _ => println!("{line}"),
            }
        }
        if let Some(status) = program.as_mut().and_then(|program| program.try_wait().ok().flatten()) {
            println!("{{\"ended\":{{\"code\":{}}}}}", status.code().map_or("null".to_string(), |code| code.to_string()));
            program = None;
        }
        std::thread::sleep(Duration::from_millis(2));
    }
}

/// Says hello to Storvald, as a program that starts inside it does. Returns the
/// connection.
fn connect(version: &str) -> TcpStream {
    let address: String = std::env::var("TURBODOT_INSIDE").expect("Storvald says where it listens");
    let (port, word) = address.split_once(':').expect("a port and a word");
    let mut storvald: TcpStream = TcpStream::connect(("127.0.0.1", port.parse::<u16>().expect("a number"))).expect("Storvald listens");
    writeln!(storvald, "{{\"Hello\":{{\"word\":\"{word}\",\"version\":{version},\"process_id\":1}}}}").expect("Storvald hears it");
    storvald
}
