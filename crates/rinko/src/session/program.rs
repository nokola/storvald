//! The program: starts it, sends it what changed, and hears what it says.

use std::mem;
use std::path::{Path, PathBuf};
use std::process::Stdio;
use std::time::Instant;

use rinko_player::message::{Asked, Change, FileText, FromPlayer, ToPlayer};
use rinko_talk::Panic;

use super::printed::Printed;
use super::{AfterPanic, Answer, Event, News, Opened, Output, Session, TIME_TO_SAVE, Untaken};
use crate::player::{self, Player, Said};
use crate::project::{Last, LiveTexts, Start, why_again};

/// In the number of an ask the program gets: it is a question (`AnyAsk::Question`),
/// and none of the door's, which counts from 1.
const IS_QUESTION: u32 = 1 << 31;

fn text_of(file: &Path, text: Option<String>) -> ToPlayer {
    ToPlayer::FileText(FileText { path: file.display().to_string(), text })
}

impl<N: Fn(News) + Send + Sync + Clone + 'static> Session<N> {
    /// Starts the program as the last session kept it. Returns the source it
    /// was made of.
    pub(super) fn start_last(&mut self) -> Option<LiveTexts> {
        let Last { start, texts } = Last::find(&self.settings.options)?;
        self.last = Some(start);
        if self.start_and_say().is_err() {
            self.last = None;
            return None;
        }
        self.starts_over = texts.is_other_rust_on_disk();
        Some(texts)
    }

    /// Starts the program, in place of the one that runs.
    pub(super) fn start(&mut self) -> Result<(), String> {
        let output: Output = self.start_unheard()?;
        self.hear_output(output);
        Ok(())
    }

    /// The same, and says so before anything that the program prints.
    pub(super) fn start_and_say(&mut self) -> Result<(), String> {
        let output: Output = self.start_unheard()?;
        (self.on_news)(News::Started { seconds: self.started.elapsed().as_secs_f32() });
        self.hear_output(output);
        Ok(())
    }

    fn start_unheard(&mut self) -> Result<Output, String> {
        self.end_program();
        let start: Start = match (&mut self.project, &self.last) {
            (Some(Opened { project, .. }), _) => project.start()?,
            (None, Some(last)) => last.clone(),
            // It starts when the project is read.
            (None, None) => return Ok((None, None)),
        };
        self.player_count += 1;
        self.ended_with = None;
        self.after_panic = AfterPanic::NoPanic;
        self.not_shown.clear();
        self.tell_not_shown();
        let (number, events) = (self.player_count, self.events.clone());
        let mut command = player::command(start.player(), &self.settings.options.folder, &self.settings.program_args);
        command.envs(self.settings.skipper.iter().map(|rinko| (player::RINKO, rinko)));
        if self.settings.reads_output {
            command.stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::piped());
        }
        let mut player = Player::start(command, move |said| _ = events.send(Event::Player(number, said))).map_err(|why| why.to_string())?;
        let output: Output = player.take_output();
        let mut sent = player.change(start.code).and_then(|()| player.send(&ToPlayer::Run { name: start.main }));
        for (file, text) in &self.program_texts {
            sent = sent.and_then(|()| player.send(&text_of(file, Some(text.clone()))));
        }
        if let Err(why) = sent {
            // It ended, and may have printed why.
            self.hear_output(output);
            self.printed.wait_for_rest();
            return Err(why.to_string());
        }
        self.player = Some(player);
        self.program_changed(true);
        Ok(output)
    }

    fn hear_output(&mut self, (out, errors): Output) {
        self.printed = Printed::new();
        self.printed.read(out, false, self.on_news.clone());
        self.printed.read(errors, true, self.on_news.clone());
    }

    pub(super) fn end_program(&mut self) {
        // It takes in no change, and would not hear that it is to save.
        let stands_still: bool = self.untaken.as_ref().is_some_and(|untaken| untaken.is_told);
        self.forget_untaken();
        if let Some(old) = self.player.take() {
            // It still says that it was stopped, which nobody has to know.
            self.printed.stop();
            if stands_still { old.end() } else { old.end_within(TIME_TO_SAVE) }
        }
    }

    pub(super) fn send_change(&mut self, change: Change) {
        let Some(player) = &mut self.player else { return };
        let Untaken { since, is_told, .. } = self.untaken.take().unwrap_or(Untaken { number: 0, since: Instant::now(), is_told: false });
        self.untaken = Some(Untaken { number: change.number, since, is_told });
        // An error: it is gone, and `Said::Ended` is on its way.
        _ = player.change(change);
    }

    /// The program has all that was sent to it, or is over.
    fn forget_untaken(&mut self) {
        if self.untaken.take().is_some_and(|untaken| untaken.is_told) {
            (self.on_news)(News::IsBehind(false));
        }
    }

    /// For the change that came while the program ended.
    fn start_again(&mut self) {
        if let Err(why) = self.start() {
            (self.on_news)(News::Failed(why));
        }
    }

    /// Hands the program a question whose answer is news.
    pub(super) fn ask_program(&mut self, asked: Asked) {
        let number: u32 = asked.number;
        match &mut self.player {
            Some(player) => {
                self.questions.push(number);
                _ = player.send(&ToPlayer::Ask(Asked { number: number | IS_QUESTION, ..asked }));
            }
            None => (self.on_news)(News::Answered(Answer { number, text: String::new(), is_done: false })),
        }
    }

    /// The program is gone, with what it was asked. `is_new_one_there`: another
    /// one runs in its place.
    fn program_changed(&mut self, is_new_one_there: bool) {
        self.door.program_changed(is_new_one_there);
        self.drop_questions();
    }

    /// Whoever asked hears that no answer comes.
    fn drop_questions(&mut self) {
        for number in mem::take(&mut self.questions) {
            (self.on_news)(News::Answered(Answer { number, text: String::new(), is_done: false }));
        }
    }

    /// Hands the program what `file` says, a file it reads itself: a page changes
    /// as it is typed. No build script runs before the save.
    pub(super) fn tell_text(&mut self, file: &Path, text: Option<String>) {
        let file: PathBuf = self.settings.options.folder.join(file);
        let file: PathBuf = std::path::absolute(&file).unwrap_or(file);
        match &text {
            Some(text) => _ = self.program_texts.insert(file.clone(), text.clone()),
            None => _ = self.program_texts.remove(&file),
        }
        if let Some(player) = &mut self.player {
            _ = player.send(&text_of(&file, text));
        }
    }

    /// The program is over. `code`: `None` after a panic or a crash. Then the
    /// session waits for the change that mends it.
    fn program_ended(&mut self, code: Option<i32>) {
        self.forget_untaken();
        self.player = None;
        self.program_changed(false);
        self.printed.wait_for_rest();
        (self.on_news)(News::Ended { code });
        self.ended_with = code;
        if code.is_none() && self.after_panic == AfterPanic::HasChange {
            self.start_again();
        }
    }

    pub(super) fn take(&mut self, number: u32, said: Said) {
        if number != self.player_count {
            return;
        }
        match said {
            // The kept code does not fit into it: it starts when the project
            // is read.
            Said::Message(FromPlayer::Applied { why_not: Some(_), .. }) if self.last.take().is_some() => {
                self.player.take().into_iter().for_each(Player::end);
                self.player_count += 1;
                self.program_changed(false);
                (self.on_news)(News::Step("reading your app's source".into()));
            }
            Said::Message(FromPlayer::Applied { change, why_not }) => {
                if self.untaken.as_ref().is_some_and(|untaken| untaken.number <= change) {
                    self.forget_untaken();
                }
                if let Some(why) = why_not {
                    (self.on_news)(News::Failed(format!("App couldn't load your change: {why}")));
                }
                // Not before the program has the change: it may start again for it.
                self.tell_not_shown();
            }
            Said::Message(FromPlayer::ValuesLost { why, .. }) => {
                (self.on_news)(News::StartsAgain { changed: Vec::new(), why });
                self.start_again();
            }
            Said::Message(FromPlayer::TooLate(late)) => {
                self.not_shown.hear_late(late);
                if self.has_window() {
                    self.tell_not_shown();
                } else {
                    (self.on_news)(News::StartsAgain { changed: Vec::new(), why: why_again(&self.not_shown.names()) });
                    self.start_again();
                }
            }
            Said::Message(FromPlayer::Panicked(panic)) => {
                let mut panic: Panic = player::panic_of(panic);
                self.after_panic = AfterPanic::Waits;
                self.project.iter().for_each(|Opened { project, .. }| project.move_to_lines_now(&mut panic));
                player::drop_marks(&mut panic);
                (self.on_news)(News::Panicked(panic));
            }
            Said::Message(FromPlayer::Finished { code, panicked, .. }) => {
                if let Some(player) = self.player.take() {
                    player.end();
                }
                self.player_count += 1;
                self.program_ended((!panicked).then_some(code));
            }
            Said::Cut => {
                // Rinko ends it: the code that `Ended` brings is not the program's own.
                self.player_count += 1;
                (self.on_news)(News::LostConnection);
                self.program_ended(None);
            }
            // It called `std::process::exit`, or crashed.
            Said::Ended(status) => self.program_ended(player::code_of(status)),
            Said::Message(FromPlayer::Answer { number, text, is_done }) if number & IS_QUESTION != 0 => {
                let number: u32 = number & !IS_QUESTION;
                self.questions.retain(|open| *open != number);
                (self.on_news)(News::Answered(Answer { number, text, is_done }));
            }
            Said::Message(FromPlayer::Answer { number, text, is_done }) => self.door.answered(number, text, is_done),
            Said::Message(_) => {}
        }
    }
}
