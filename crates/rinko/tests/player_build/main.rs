//! Builds players and runs live code in them. The test speaks for Rinko, and
//! its live code is written by hand.
#![cfg(target_arch = "x86_64")]

#[path = "../project/mod.rs"]
mod project;

use std::io::Read;
use std::net::{Ipv4Addr, TcpListener, TcpStream};
use std::path::{Path, PathBuf};
use std::process::{Child, Command};
use std::time::{Duration, Instant};

use project::{build_folder, folder_of, package, write_all};
use rinko::build_folder::{BuildFolder, BuildNews};
use rinko::player_build::{self, PlayerBuilt, PlayerPlan};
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
        let started: Instant = Instant::now();
        let stream: TcpStream = loop {
            if let Ok((stream, _)) = listener.accept() {
                break stream;
            }
            if let Some(status) = program.try_wait().unwrap() {
                panic!("the player ended before it said a word: {status}");
            }
            assert!(started.elapsed() < Duration::from_secs(30), "the player says nothing");
            std::thread::sleep(Duration::from_millis(1));
        };
        stream.set_nonblocking(false).unwrap();
        stream.set_read_timeout(Some(Duration::from_secs(30))).unwrap();
        let mut running: Running = Running { program, stream };
        let mut said: Vec<u8> = vec![0; greeting("word").len()];
        running.stream.read_exact(&mut said).unwrap();
        assert_eq!(String::from_utf8(said).unwrap(), greeting("word"));
        println!("  start to first word: {:?}", started.elapsed());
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
    Function { name: name.into(), code: code.into(), links: vec![link], libraries: vec![], unwind: Unwind::None, at_panic: AtPanic::default(), file: "".into(), lines: vec![], copied: vec![] }
}

/// The addresses of these.
fn table(symbols: &[&str]) -> Data {
    let links: Vec<Link> = symbols.iter().enumerate().map(|(at, symbol)| Link { at: at as u32 * 8, kind: LinkKind::Absolute64, to: Target::Compiled((*symbol).into()), add: 0 }).collect();
    Data { name: "all".into(), kind: DataKind::Constant, bytes: vec![0; symbols.len() * 8].into(), align: 8, links, init: None }
}

/// Builds the player, and again. Then runs a function in it that calls a
/// compiled one, with the address of every symbol beside it.
fn try_player(plan: &PlayerPlan) -> Compiled {
    let started: Instant = Instant::now();
    let built: PlayerBuilt = build(plan).unwrap();
    let size_bytes: u64 = std::fs::metadata(&built.program).unwrap().len();
    println!("{}: {:?}, {} KB\n  {:?}", plan.folder.display(), started.elapsed(), size_bytes / 1024, built.steps);
    let started: Instant = Instant::now();
    assert!(build(plan).unwrap().steps.is_empty(), "the second time there is nothing to build");
    println!("  nothing to build: {:?}", started.elapsed());

    let started: Instant = Instant::now();
    let compiled: Compiled = Compiled::read(&built.names).unwrap();
    println!("  read {} names: {:?}", compiled.count(), started.elapsed());

    let mut running: Running = Running::start(&built);
    let process_id: &str = compiled.find("std::process::id").unwrap();
    let all: Vec<&str> = compiled.all().map(|(_, symbol)| symbol).collect();
    let started: Instant = Instant::now();
    running.says(ToPlayer::Change(Change { number: 1, functions: vec![calls("main", process_id)], data: vec![table(&all)], ..Change::default() }));
    assert_eq!(running.hears(), FromPlayer::Applied { change: 1, why_not: None });
    println!("  link to all of them: {:?}", started.elapsed());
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
    let folder: PathBuf = folder_of(name);
    let program: PathBuf = folder.join(name).with_extension(std::env::consts::EXE_EXTENSION);
    PlayerPlan { program, dependencies: dependencies.iter().map(|line| (*line).to_owned()).collect(), folder, ..PlayerPlan::default() }
}

/// In the folder that all tests share.
fn build(plan: &PlayerPlan) -> Result<PlayerBuilt, String> {
    player_build::build(plan, &BuildFolder::at(build_folder(), &|news| if news == BuildNews::Waits { println!("{} waits", plan.folder.display()) }))
}

/// The names of the crates that cargo compiled for it, in the last run.
fn compiled_for(built: &PlayerBuilt) -> Vec<String> {
    let said: String = std::fs::read_to_string(&built.messages).unwrap();
    let messages = said.lines().filter_map(|line| serde_json::from_str::<serde_json::Value>(line).ok());
    messages.filter(|message| message["reason"] == "compiler-artifact" && message["fresh"] == false).map(|message| message["target"]["name"].as_str().unwrap().to_string()).collect()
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

/// A player that a crate of its own runs, from a folder of this computer. That
/// one has a `rinko-player` of its own beside it, an old one.
fn plan_with_runner(name: &str) -> PlayerPlan {
    let mut plan: PlayerPlan = plan(name, &[]);
    let (runner, old_player): (PathBuf, PathBuf) = (crates_of(&plan).join("runner"), crates_of(&plan).join("old player"));
    for (folder, manifest) in [(&runner, "name = \"runner\"\n\n[dependencies]\nrinko-player = { path = \"../old player\" }"), (&old_player, "name = \"rinko-player\"\nversion = \"0.0.9\"")] {
        std::fs::create_dir_all(folder.join("src")).unwrap();
        std::fs::write(folder.join("Cargo.toml"), format!("[package]\nedition = \"2024\"\n{manifest}\n")).unwrap();
    }
    std::fs::write(old_player.join("src/lib.rs"), "pub fn connect() -> Option<()> {\n    std::process::exit(9)\n}\n").unwrap();
    plan.dependencies = vec![format!("d1 = {{ package = \"runner\", path = '{}' }}", runner.display())];
    plan.run = Some("d1::live::run".into());
    plan.player_crate_places = vec![format!("file:///{}", old_player.display().to_string().trim_start_matches('/').replace('\\', "/"))];
    plan
}

/// Outside of the player's folder, as a project's crates are. Cargo takes two
/// crates for one that have the same place in their workspaces.
fn crates_of(plan: &PlayerPlan) -> PathBuf {
    plan.folder.with_extension("crates")
}

/// Has the program end with this code.
fn write_runner(plan: &PlayerPlan, code: i32) {
    write_runner_that(plan, &format!("std::process::exit({code})"));
}

fn write_runner_that(plan: &PlayerPlan, does: &str) {
    let source: String = format!("pub mod live {{\n    pub fn run() {{\n        assert!(rinko_player::connect().is_none());\n        {does}\n    }}\n}}\n");
    std::fs::write(crates_of(plan).join("runner/src/lib.rs"), source).unwrap();
}

fn code_of(built: &PlayerBuilt) -> i32 {
    Command::new(&built.program).status().unwrap().code().unwrap()
}

/// With a `Cargo.lock` that lists far more than the player needs. An edit in
/// the crate makes the player anew. `Cargo.lock` names its old `rinko-player`:
/// the player holds the one Rinko brings, and no second.
#[test]
fn a_crate_can_run_the_program() {
    let mut plan: PlayerPlan = plan_with_runner("own_run");
    let lock: String = std::fs::read_to_string(Path::new(env!("CARGO_MANIFEST_DIR")).join("../../Cargo.lock")).unwrap();
    let own_line: String = lock[lock.find("name = \"rinko-player\"\n").unwrap()..].lines().take(2).collect::<Vec<&str>>().join("\n");
    let old_lock: PathBuf = crates_of(&plan).join("Cargo.lock");
    std::fs::write(&old_lock, lock.replace(&own_line, "name = \"rinko-player\"\nversion = \"0.0.9\"")).unwrap();
    plan.lock = Some(old_lock);
    write_runner(&plan, 42);
    assert_eq!(code_of(&build(&plan).unwrap()), 42);
    assert!(build(&plan).unwrap().steps.is_empty(), "nothing changed");
    write_runner(&plan, 43);
    let built: PlayerBuilt = build(&plan).unwrap();
    assert_eq!(code_of(&built), 43);
    let said: String = std::fs::read_to_string(&built.messages).unwrap();
    let count_of = |name: &str| said.lines().filter(|line| line.contains("compiler-artifact") && line.contains(&format!("\"name\":\"{name}\""))).count();
    assert_eq!([count_of("runner"), count_of("rinko_player")], [1, 1], "{said}");
}

/// While it runs, the next one takes its place, and other projects get theirs.
#[test]
fn a_player_that_runs_is_in_nobodys_way() {
    let (first, second): (PlayerPlan, PlayerPlan) = (plan_with_runner("runs_1"), plan_with_runner("runs_2"));
    for round in 0..2 {
        write_runner_that(&first, &format!("std::thread::sleep(std::time::Duration::from_secs(900 + {round}))"));
        let mut running: Child = Command::new(&build(&first).unwrap().program).spawn().unwrap();
        write_runner(&second, 5 + round);
        write_runner(&first, 7 + round);
        let codes: [Result<i32, String>; 2] = [&second, &first].map(|plan| build(plan).map(|built| code_of(&built)));
        let has_ended: bool = running.try_wait().unwrap().is_some();
        running.kill().unwrap();
        running.wait().unwrap();
        assert!(!has_ended, "it ran all the time");
        assert_eq!(codes, [Ok(5 + round), Ok(7 + round)]);
    }
}

/// Three projects opened at once, with a crate that all of them use and that
/// changes meanwhile: each cargo builds it anew, in the same place.
#[test]
fn players_built_at_once_do_not_mix() {
    let mut plans: Vec<PlayerPlan> = ["at_once_1", "at_once_2", "at_once_3"].map(plan_with_runner).into();
    let shared: PathBuf = folder_of("at_once_shared");
    write_all(&shared, &[("Cargo.toml", &package("shared")), ("src/lib.rs", "")]);
    plans.iter_mut().for_each(|plan| plan.dependencies.push(format!("d2 = {{ package = \"shared\", path = '{}' }}", shared.display())));
    for round in 0..4 {
        plans.iter().zip(1..).for_each(|(plan, number)| write_runner(plan, round * 10 + number));
        let open = |plan: &PlayerPlan| {
            std::fs::write(shared.join("src/lib.rs"), format!("// {:?}\n", Instant::now())).unwrap();
            build(plan).map(|built| code_of(&built))
        };
        let codes: Vec<Result<i32, String>> = std::thread::scope(|scope| {
            let builds: Vec<_> = plans.iter().map(|plan| scope.spawn(move || open(plan))).collect();
            builds.into_iter().map(|build| build.join().unwrap()).collect()
        });
        assert_eq!(codes, [1, 2, 3].map(|number| Ok(round * 10 + number)), "round {round}");
    }
}

/// Neither the crates they share nor `rinko-player`, which Rinko brings.
#[test]
fn a_second_project_compiles_nothing_but_its_program() {
    let mut plans: [PlayerPlan; 2] = ["shares_1", "shares_2"].map(|name| plan(name, &["d1 = { package = \"semver\", version = \"1\" }"]));
    // Else it takes the player of the first.
    plans[1].has_allocator = true;
    plans.iter().for_each(|plan| _ = std::fs::remove_dir_all(&plan.folder));
    build(&plans[0]).unwrap();
    let second: PlayerBuilt = build(&plans[1]).unwrap();
    let compiled: Vec<String> = compiled_for(&second);
    assert!(matches!(compiled.as_slice(), [one] if one.starts_with("rinko-program")), "{compiled:?}");
}

/// Until a source file changes that it is made of. What the first project does with
/// its own one is nothing to the second.
///
/// In a build folder of its own: the players of other tests would push this one out.
#[test]
fn a_project_takes_the_player_of_another_that_is_made_of_the_same() {
    let mut plans: [PlayerPlan; 2] = [plan_with_runner("takes_1"), plan("takes_2", &[])];
    let PlayerPlan { program, folder, .. } = plans[1].clone();
    plans[1] = PlayerPlan { program, folder, ..plans[0].clone() };
    let build = |plan: &PlayerPlan| player_build::build(plan, &BuildFolder::at(folder_of("takes_build"), &|_| ())).unwrap();
    for round in 0..2 {
        write_runner(&plans[0], 3 + round);
        let [first, second] = plans.each_ref().map(build);
        assert!(first.steps.len() > 1 && second.steps.len() == 1, "{:?} {:?}", first.steps, second.steps);
        std::fs::write(&first.names, "").unwrap();
        std::fs::remove_file(&first.program).unwrap();
        assert_eq!(code_of(&second), 3 + round);
        assert!(Compiled::read(&second.names).unwrap().count() > 1000);
        assert!(build(&plans[1]).steps.is_empty());
    }
}

/// For a project of your own: `RINKO_TEST_DEPENDENCIES` names a file with its
/// lines for `[dependencies]`.
#[test]
#[ignore = "compiles a whole project's crates: minutes"]
fn live_code_reaches_every_symbol_of_a_projects_crates() {
    let lines: String = std::fs::read_to_string(std::env::var("RINKO_TEST_DEPENDENCIES").unwrap()).unwrap();
    try_player(&plan("project", &lines.lines().collect::<Vec<_>>()));
}
