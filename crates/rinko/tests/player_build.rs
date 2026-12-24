//! Builds players and runs live code in them. The test speaks for Rinko, and
//! its live code is written by hand.
#![cfg(target_arch = "x86_64")]

use std::io::Read;
use std::net::{Ipv4Addr, TcpListener, TcpStream};
use std::path::{Path, PathBuf};
use std::process::{Child, Command};
use std::time::{Duration, Instant};

use rinko::player_build::{PlayerBuilt, PlayerPlan, build};
use rinko::symbols::Compiled;
use rinko_player::encode::{read_frame, write_frame};
use rinko_player::message::{AtPanic, Change, Data, DataKind, FromPlayer, Function, Link, LinkKind, Target, ToPlayer, Unwind, WHERE, greeting};

/// A player that runs, and the connection to it.
struct Running {
    program: Child,
    stream: TcpStream,
}

impl Running {
    fn start(built: &PlayerBuilt) -> Running {
        let listener: TcpListener = TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).unwrap();
        let address: String = format!("{}:word", listener.local_addr().unwrap().port());
        let mut program: Child = Command::new(&built.program).env(WHERE, address).spawn().unwrap();
        listener.set_nonblocking(true).unwrap();
        let begun: Instant = Instant::now();
        let stream: TcpStream = loop {
            if let Ok((stream, _)) = listener.accept() {
                break stream;
            }
            if let Some(status) = program.try_wait().unwrap() {
                panic!("the player ended before it said a word: {status}");
            }
            assert!(begun.elapsed() < Duration::from_secs(30), "the player says nothing");
            std::thread::sleep(Duration::from_millis(1));
        };
        stream.set_nonblocking(false).unwrap();
        stream.set_read_timeout(Some(Duration::from_secs(30))).unwrap();
        let mut running: Running = Running { program, stream };
        let mut said: Vec<u8> = vec![0; greeting("word").len()];
        running.stream.read_exact(&mut said).unwrap();
        assert_eq!(String::from_utf8(said).unwrap(), greeting("word"));
        println!("  start to first word: {:?}", begun.elapsed());
        running
    }

    fn says(&mut self, message: ToPlayer) {
        write_frame(&mut self.stream, &message).unwrap();
    }

    fn hears(&mut self) -> FromPlayer {
        read_frame(&mut self.stream).unwrap().expect("the player speaks")
    }
}

/// `extern "C" fn() -> i32` that returns what a compiled function returns.
fn calls(name: &str, symbol: &str) -> Function {
    let link: Link = Link { at: 5, kind: LinkKind::Relative32, to: Target::Compiled(symbol.into()), add: -4 };
    let code: Vec<u8> = vec![0x48, 0x83, 0xec, 0x28, 0xe8, 0, 0, 0, 0, 0x48, 0x83, 0xc4, 0x28, 0xc3];
    Function { name: name.into(), code, links: vec![link], unwind: Unwind::None, at_panic: AtPanic::default(), file: String::new(), lines: vec![] }
}

/// The addresses of these.
fn table(symbols: &[&str]) -> Data {
    let links: Vec<Link> = symbols.iter().enumerate().map(|(at, symbol)| Link { at: at as u32 * 8, kind: LinkKind::Absolute64, to: Target::Compiled((*symbol).into()), add: 0 }).collect();
    Data { name: "all".into(), kind: DataKind::Constant, bytes: vec![0; symbols.len() * 8], align: 8, links, init: None }
}

/// Builds the player, and again. Then runs a function in it that calls a
/// compiled one, with the address of every symbol beside it.
fn try_player(plan: &PlayerPlan) -> Compiled {
    let begun: Instant = Instant::now();
    let built: PlayerBuilt = build(plan).unwrap();
    let size_bytes: u64 = std::fs::metadata(&built.program).unwrap().len();
    println!("{}: {:?}, {} KB\n  {:?}", plan.folder.display(), begun.elapsed(), size_bytes / 1024, built.steps);
    let begun: Instant = Instant::now();
    assert!(build(plan).unwrap().steps.is_empty(), "the second time there is nothing to build");
    println!("  nothing to build: {:?}", begun.elapsed());

    let begun: Instant = Instant::now();
    let compiled: Compiled = Compiled::read(&built.names).unwrap();
    println!("  read {} names: {:?}", compiled.count(), begun.elapsed());

    let mut running: Running = Running::start(&built);
    let process_id: &str = compiled.find("std::process::id").unwrap();
    let all: Vec<&str> = compiled.all().map(|(_, symbol)| symbol).collect();
    let begun: Instant = Instant::now();
    running.says(ToPlayer::Change(Change { number: 1, functions: vec![calls("main", process_id)], data: vec![table(&all)], ..Change::default() }));
    assert_eq!(running.hears(), FromPlayer::Applied { change: 1, why_not: None });
    println!("  link to all of them: {:?}", begun.elapsed());
    running.says(ToPlayer::Run { name: "main".into() });
    let code: i32 = running.program.id() as i32;
    assert_eq!(running.hears(), FromPlayer::Finished { name: "main".into(), code, panicked: false });
    running.says(ToPlayer::Quit);
    // Linux and macOS keep the last 8 bits of an exit code.
    let kept: i32 = if cfg!(windows) { code } else { code & 0xff };
    assert_eq!(running.program.wait().unwrap().code(), Some(kept));
    compiled
}

fn plan(name: &str, dependencies: &[&str]) -> PlayerPlan {
    let folder: PathBuf = Path::new(env!("CARGO_TARGET_TMPDIR")).join(name);
    PlayerPlan { dependencies: dependencies.iter().map(|line| (*line).to_owned()).collect(), target_dir: folder.join("target"), folder, ..PlayerPlan::default() }
}

#[test]
fn live_code_calls_std_in_a_player_with_no_crates() {
    let compiled: Compiled = try_player(&plan("std", &[]));
    for path in ["core::panicking::panic_fmt", "<alloc::string::String>::from_utf8_lossy", "<alloc::string::String as core::clone::Clone>::clone", "__udivti3", "std::panicking::panic_count::GLOBAL_PANIC_COUNT", "std::thread::current::current"] {
        assert!(compiled.find(path).is_some(), "{path}");
    }
    assert_eq!(compiled.find("std::panicking::catch_unwind::cleanup"), Some("rinko_caught"));
    assert_eq!(compiled.find("no::such::function"), None);
}

#[test]
fn live_code_reaches_a_crate_the_player_has() {
    let compiled: Compiled = try_player(&plan("json", &["d1 = { package = \"serde_json\", version = \"1\" }"]));
    let is_there = |path: &str| path.starts_with("<serde_json@1.0.") && path.ends_with("::error::Error as core::fmt::Display>::fmt");
    let (path, symbol) = compiled.all().find(|(path, _)| is_there(path)).unwrap();
    assert_eq!(compiled.find(path), Some(symbol));
}

/// A crate that runs the program itself, from a folder of this computer, and a
/// `Cargo.lock` that lists far more than the player needs. An edit in the
/// crate makes the player anew. It has a `rinko-player` of its own from a
/// folder, which `Cargo.lock` names: the player holds the one Rinko brings, and
/// no second.
#[test]
fn a_crate_can_run_the_program() {
    let mut plan: PlayerPlan = plan("own_run", &[]);
    // Beside the player, as a project's crates are.
    let crates: PathBuf = plan.folder.with_file_name("own run crates");
    let (runner, old_player): (PathBuf, PathBuf) = (crates.join("runner"), crates.join("old player"));
    for (folder, manifest) in [(&runner, "name = \"runner\"\n\n[dependencies]\nrinko-player = { path = \"../old player\" }"), (&old_player, "name = \"rinko-player\"\nversion = \"0.0.9\"")] {
        std::fs::create_dir_all(folder.join("src")).unwrap();
        std::fs::write(folder.join("Cargo.toml"), format!("[package]\nedition = \"2024\"\n{manifest}\n")).unwrap();
    }
    std::fs::write(old_player.join("src/lib.rs"), "pub fn connect() -> Option<()> {\n    std::process::exit(9)\n}\n").unwrap();
    let write_source = |code: i32| std::fs::write(runner.join("src/lib.rs"), format!("pub mod live {{\n    pub fn run() {{\n        assert!(rinko_player::connect().is_none());\n        std::process::exit({code})\n    }}\n}}\n")).unwrap();
    write_source(42);
    plan.dependencies = vec![format!("d1 = {{ package = \"runner\", path = '{}' }}", runner.display())];
    plan.run = Some("d1::live::run".into());
    plan.player_crate_places = vec![format!("file:///{}", old_player.display().to_string().trim_start_matches('/').replace('\\', "/"))];
    let lock: String = std::fs::read_to_string(Path::new(env!("CARGO_MANIFEST_DIR")).join("Cargo.lock")).unwrap();
    let own_line: String = lock[lock.find("name = \"rinko-player\"\n").unwrap()..].lines().take(2).collect::<Vec<&str>>().join("\n");
    let old_lock: PathBuf = crates.join("Cargo.lock");
    std::fs::write(&old_lock, lock.replace(&own_line, "name = \"rinko-player\"\nversion = \"0.0.9\"")).unwrap();
    plan.lock = Some(old_lock);
    let code_of = |built: &PlayerBuilt| Command::new(&built.program).status().unwrap().code();
    assert_eq!(code_of(&build(&plan).unwrap()), Some(42));
    assert!(build(&plan).unwrap().steps.is_empty(), "nothing changed");
    write_source(43);
    let built: PlayerBuilt = build(&plan).unwrap();
    assert_eq!(code_of(&built), Some(43));
    let said: String = std::fs::read_to_string(&built.messages).unwrap();
    let count_of = |name: &str| said.lines().filter(|line| line.contains("compiler-artifact") && line.contains(&format!("\"name\":\"{name}\""))).count();
    assert_eq!([count_of("runner"), count_of("rinko_player")], [1, 1], "{said}");
}

/// For a project of your own: `RINKO_TEST_DEPENDENCIES` names a file with its
/// lines for `[dependencies]`.
#[test]
#[ignore = "compiles a whole project's crates: minutes"]
fn live_code_reaches_every_symbol_of_a_projects_crates() {
    let lines: String = std::fs::read_to_string(std::env::var("RINKO_TEST_DEPENDENCIES").unwrap()).unwrap();
    try_player(&plan("project", &lines.lines().collect::<Vec<_>>()));
}
