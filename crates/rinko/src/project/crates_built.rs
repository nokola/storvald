//! All that cargo and rustc do before a project's source can be read: at its
//! start, and again when its crates change.

use std::cell::Cell;
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::time::SystemTime;

use rinko_talk::BUILDS_THE_CRATES;
use serde_json::Value;

use super::answers::Answers;
use super::compiled::Changed;
use super::crates::Crates;
use super::metadata::{self, CargoSaid, Metadata, Options};
use super::scripts::{self, Prepared};
use super::{OnStep, Opening};
use super::sources::plan_of;
use crate::build_folder::{BuildFolder, BuildNews};
use crate::player_build::{self, PlayerBuilt, PlayerPlan};
use crate::tools;

/// `P`: what was made of the project's own build scripts and macros.
pub struct CratesBuilt<P = Prepared> {
    pub answers: Answers,
    /// Not at an earlier start.
    pub are_answers_new: bool,
    pub metadata: Metadata,
    pub player: PlayerBuilt,
    pub prepared: P,
}

const CHECKS_THE_CRATES: &str = "checking which crates your app uses";

/// Builds what `CratesBuilt::make` builds, and keeps what it asks, for the next
/// start. Nobody has said yet that the project is to run: none of its own code
/// does, and none of its files change but those in `target`, and a `Cargo.lock`
/// where there is none.
///
/// `on_step` hears nothing where all is built. `skipper`: see `skip_checks`.
pub fn build_ahead(options: &Options, skipper: &Path, on_step: OnStep<'_>) -> Result<(), String> {
    // `make_with` tells these two steps even then. Each waits here until cargo has
    // something to say.
    let held: Mutex<Option<String>> = Mutex::default();
    let on_step = |news: Opening<'_>| match news {
        Opening::Step(step) if [CHECKS_THE_CRATES, BUILDS_THE_CRATES].contains(&step) => *held.lock().unwrap() = Some(step.to_string()),
        news => {
            if let Some(step) = held.lock().unwrap().take() {
                on_step(Opening::Step(&step));
            }
            on_step(news);
        }
    };
    let prepare = |metadata: &Metadata, player: &PlayerBuilt, build_folder: &BuildFolder<'_>| scripts::build_ahead(metadata, options, skipper, player, build_folder);
    let options = &Options { changed: Changed::IsCompiled, ..options.clone() };
    let CratesBuilt { answers, are_answers_new, metadata, .. } = CratesBuilt::make_with(options, true, &on_step, prepare)?;
    if are_answers_new { answers.keep(&metadata.rinko_folder(), options) } else { Ok(()) }
}

/// `CargoSaid::ask`, but an error where cargo would write another `Cargo.lock`
/// over the one there is.
fn ask_and_keep_lock(options: &Options, last: Option<&CargoSaid>, on_step: OnStep<'_>) -> Result<(CargoSaid, Value), String> {
    const LOCKED: &str = "--locked";
    let mut locked: Options = options.clone();
    if !locked.cargo_args.iter().any(|arg| arg == LOCKED) {
        locked.cargo_args.push(LOCKED.to_owned());
    }
    // Its error for a project without a lock is for nobody.
    let answer = CargoSaid::ask(&locked, last, &|news| if news.is_progress() { on_step(Opening::Cargo(news)) });
    if !answer.as_ref().is_err_and(|why| why.contains(LOCKED)) {
        return answer;
    }
    let manifest: Vec<u8> = metadata::output_of(metadata::cargo("locate-project", options).args(["--workspace", "--message-format", "plain"]))?;
    let lock: PathBuf = Path::new(String::from_utf8_lossy(&manifest).trim()).with_file_name("Cargo.lock");
    match lock.exists() {
        true => Err(format!("`{}` does not fit `Cargo.toml` any more. Cargo updates it when you run your app", lock.display())),
        false => CargoSaid::ask(options, last, &|news| on_step(Opening::Cargo(news))),
    }
}

/// Builds the player, and then what `prepare` does in the same folder.
pub fn build_player<P>(plan: &PlayerPlan, options: &Options, on_step: OnStep<'_>, prepare: impl FnOnce(&PlayerBuilt, &BuildFolder<'_>) -> Result<P, String>) -> Result<(PlayerBuilt, P), String> {
    let has_waited: Cell<bool> = Cell::new(false);
    let tells = |news: BuildNews<'_>| match news {
        BuildNews::Waits => {
            has_waited.set(true);
            on_step(Opening::Step("waiting for another project's build to finish"));
        }
        BuildNews::Cargo(news) => {
            if has_waited.take() {
                on_step(Opening::Step(BUILDS_THE_CRATES));
            }
            on_step(Opening::Cargo(news));
        }
    };
    let build_folder = options.build_folder(&tells)?;
    on_step(Opening::Step(BUILDS_THE_CRATES));
    let player: PlayerBuilt = player_build::build(plan, &build_folder)?;
    let prepared: P = prepare(&player, &build_folder)?;
    Ok((player, prepared))
}

impl CratesBuilt {
    /// What is as it was at an earlier start is not done again. `runs_scripts`:
    /// also the build scripts whose files alone changed since they ran.
    pub fn make(options: &Options, skipper: Option<&Path>, runs_scripts: bool, on_step: OnStep<'_>) -> Result<CratesBuilt, String> {
        CratesBuilt::make_with(options, false, on_step, |metadata, player, build_folder| {
            on_step(Opening::Step("running your app's build scripts"));
            let mut prepared: Prepared = Prepared::make(metadata, options, skipper, player, build_folder)?;
            if runs_scripts {
                prepared.run_outdated(metadata)?;
            }
            Ok(prepared)
        })
    }
}

impl<P> CratesBuilt<P> {
    /// `keeps_lock`: see `ask_and_keep_lock`. `prepare`: comes after the player.
    pub fn make_with(options: &Options, keeps_lock: bool, on_step: OnStep<'_>, prepare: impl FnOnce(&Metadata, &PlayerBuilt, &BuildFolder<'_>) -> Result<P, String>) -> Result<CratesBuilt<P>, String> {
        on_step(Opening::Step(CHECKS_THE_CRATES));
        let started: SystemTime = SystemTime::now();
        let rust: String = tools::rustc_version(&options.folder)?;
        tools::check_rust(&rust, &options.folder)?;
        let last: Option<Answers> = Answers::last(options, &rust);
        let are_answers_new: bool = !last.as_ref().is_some_and(Answers::is_up_to_date);
        let (metadata, mut answers, said, before) = match last {
            Some(last) if !are_answers_new => (Metadata::of(&last.said, options)?, last, None, None),
            last => {
                let last_said: Option<&CargoSaid> = last.as_ref().map(|last| &last.said);
                let (said, all) = match keeps_lock {
                    true => ask_and_keep_lock(options, last_said, on_step)?,
                    false => CargoSaid::ask(options, last_said, &|news| on_step(Opening::Cargo(news)))?,
                };
                let metadata: Metadata = Metadata::of(&said, options)?;
                let answers: Answers = Answers::new(options, said, &metadata, started);
                (metadata, answers, Some(all), last)
            }
        };
        let (crates, built) = std::thread::scope(|scope| {
            let crates = said.map(|said| scope.spawn(|| Crates::ask(options, &metadata, said, before.as_ref().and_then(Answers::crates_of_same_rust))));
            let built = plan_of(&metadata).and_then(|plan| build_player(&plan, options, on_step, |player, build_folder| prepare(&metadata, player, build_folder)));
            (crates.map(|crates| crates.join().expect("asking for the crates does not panic")), built)
        });
        let (player, prepared) = built?;
        if let Some(crates) = crates {
            answers.crates = crates?;
        }
        Ok(CratesBuilt { answers, are_answers_new, metadata, player, prepared })
    }
}
