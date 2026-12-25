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
//!   with that version of `turbodot::inside`.
//! - `rinko-hears.txt`: what it was started with after `rinko`, what it is told, and `end`
//!   when it is told no more.

use std::io::{BufRead, Write};
use std::net::TcpStream;
use std::path::PathBuf;
use std::process::{Child, Command};
use std::time::Duration;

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
                Some(("!connects", version)) => connect(version),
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

/// Says hello to Storvald, as a program that starts inside it does.
fn connect(version: &str) {
    let address: String = std::env::var("TURBODOT_INSIDE").expect("Storvald says where it listens");
    let (port, word) = address.split_once(':').expect("a port and a word");
    let mut storvald: TcpStream = TcpStream::connect(("127.0.0.1", port.parse::<u16>().expect("a number"))).expect("Storvald listens");
    writeln!(storvald, "{{\"Hello\":{{\"word\":\"{word}\",\"version\":{version},\"process_id\":1}}}}").expect("Storvald hears it");
    // Until Storvald has read it.
    let _ = std::io::BufReader::new(storvald).read_line(&mut String::new());
}
