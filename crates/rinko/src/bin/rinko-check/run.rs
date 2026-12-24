//! Runs one program in a process of its own.

use std::io::Read;
use std::path::Path;
use std::process::{ExitStatus, Stdio};
use std::sync::mpsc::{self, Receiver};
use std::time::{Duration, Instant};

use rinko::player::{self, Player, Said};
use rinko::project::{ProgramMaker, ProgramSource, WholeProgram};
use rinko_player::message::{FromPlayer, ToPlayer};

use crate::Outcome;
use crate::programs::Program;

/// A program that takes longer hangs.
const TIME_LIMIT: Duration = Duration::from_secs(20);

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Verdict {
    Passed,
    /// Rinko says that it can't run a part of it.
    Refused(String),
    /// It ran to its end, and did not do what it should.
    Wrong(String),
    /// The system ended it.
    Crashed(String),
    Hangs,
    /// It never started.
    Broken(String),
}

/// `player`: without one, only its code is made.
pub fn check(program: &Program, maker: &mut ProgramMaker, source: &ProgramSource<'_>, player: Option<&Path>, folder: &Path, is_shown: bool) -> Outcome {
    let started: Instant = Instant::now();
    let print = |steps: String| eprintln!("{steps}");
    let made: Result<WholeProgram, String> = maker.make(source, is_shown.then_some(&print));
    let making: Duration = started.elapsed();
    let started: Instant = Instant::now();
    let (verdict, functions): (Verdict, usize) = match made {
        Ok(made) => {
            let functions: usize = made.code.functions.len();
            let verdict: Verdict = match player {
                Some(player) => run(program, made, player, folder, is_shown),
                None => made.refused.into_iter().next().map_or(Verdict::Passed, Verdict::Refused),
            };
            (verdict, functions)
        }
        Err(why) => (Verdict::Broken(why), 0),
    };
    Outcome { name: program.name.clone(), verdict, functions, making, running: started.elapsed() }
}

fn run(program: &Program, made: WholeProgram, player: &Path, folder: &Path, is_shown: bool) -> Verdict {
    let folder = folder.join(program.name.replace('/', "_"));
    if let Err(why) = std::fs::create_dir_all(&folder) {
        return Verdict::Broken(why.to_string());
    }
    let (to, said) = mpsc::channel();
    let mut command = player::command(player, &folder, &program.args);
    command.stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::piped()).envs(program.env.iter().cloned());
    let mut player: Player = match Player::start(command, move |said| _ = to.send(said)) {
        Ok(player) => player,
        Err(why) => return Verdict::Broken(why.to_string()),
    };
    let (out, errors) = player.take_output();
    let out = out.map(|from| std::thread::spawn(move || read_all(from)));
    let errors = errors.map(|from| std::thread::spawn(move || read_all(from)));
    let WholeProgram { main, code, refused } = made;
    if player.change(code).and_then(|()| player.send(&ToPlayer::Run { name: main })).is_err() {
        return Verdict::Crashed("while it takes the code".into());
    }
    let ended: Ended = wait(&said);
    player.end();
    let out: String = out.and_then(|reader| reader.join().ok()).unwrap_or_default().replace("\r\n", "\n");
    let errors: String = errors.and_then(|reader| reader.join().ok()).unwrap_or_default();
    if is_shown {
        eprintln!("--- prints\n{out}--- errors\n{errors}---\n{refused:#?}");
    }
    _ = std::fs::remove_dir_all(&folder);
    let is_right: bool = matches!(ended, Ended::With(0)) && program.prints.as_ref().is_none_or(|wanted| *wanted == out);
    let first_refused: Option<String> = refused.first().cloned();
    match ended {
        _ if is_right => Verdict::Passed,
        // The first one it came to is in what it says.
        Ended::Panicked(text) if text.contains("Rinko can't run") || text.starts_with('`') => {
            let why: String = refused.iter().find(|why| text.contains(why.split(" at ").next().unwrap_or(why))).cloned().or(first_refused).unwrap_or(text);
            Verdict::Refused(why)
        }
        Ended::Not(why) => first_refused.map_or(Verdict::Broken(why), Verdict::Refused),
        Ended::Panicked(text) => Verdict::Wrong(format!("panics: {text}")),
        Ended::With(0) => Verdict::Wrong("prints something else".into()),
        Ended::With(code) => match crash_of(code) {
            Some(why) => Verdict::Crashed(why.into()),
            None => Verdict::Wrong(format!("ends with {code}{}", errors.lines().last().map(|line| format!(": {line}")).unwrap_or_default())),
        },
        Ended::Never => Verdict::Hangs,
    }
}

enum Ended {
    With(i32),
    Panicked(String),
    /// The player did not take it.
    Not(String),
    Never,
}

fn wait(said: &Receiver<Said>) -> Ended {
    let started: Instant = Instant::now();
    let mut panic: Option<String> = None;
    while let Some(left) = TIME_LIMIT.checked_sub(started.elapsed()) {
        let Ok(said) = said.recv_timeout(left) else { break };
        match said {
            Said::Message(FromPlayer::Applied { why_not: Some(why), .. }) => return Ended::Not(why),
            // Several can come: threads, and the ones that are caught.
            Said::Message(FromPlayer::Panicked(one)) => panic = Some(format!("{} ({}:{})", one.message, short(&one.file), one.line)),
            Said::Message(FromPlayer::Finished { panicked: true, .. }) => return Ended::Panicked(panic.unwrap_or_default()),
            Said::Message(FromPlayer::Finished { code, .. }) => return Ended::With(code),
            Said::Message(_) | Said::Cut => {}
            Said::Ended(status) => return ended_with(status, panic),
        }
    }
    Ended::Never
}

fn ended_with(status: ExitStatus, panic: Option<String>) -> Ended {
    match (status.code(), panic) {
        (Some(101), Some(text)) => Ended::Panicked(text),
        (Some(code), _) => Ended::With(code),
        (None, _) => Ended::With(-1),
    }
}

fn short(file: &str) -> &str {
    file.rsplit(['/', '\\']).next().unwrap_or(file)
}

/// What Windows says a program that ended by itself did.
fn crash_of(code: i32) -> Option<&'static str> {
    Some(match code as u32 {
        0xC000_0005 => "reads or writes memory that is not its own",
        0xC000_001D => "an instruction that is none, or a trap",
        0xC000_00FD => "its stack is full",
        0xC000_0374 => "its heap is damaged",
        0xC000_0409 => "aborts",
        0x8000_0003 => "a breakpoint",
        _ => return None,
    })
}

fn read_all(mut from: impl Read) -> String {
    let mut bytes: Vec<u8> = Vec::new();
    _ = from.read_to_end(&mut bytes);
    String::from_utf8_lossy(&bytes).into_owned()
}
