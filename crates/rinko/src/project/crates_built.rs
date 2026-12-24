//! All that cargo and rustc do before a project's source can be read: at its
//! start, and again when its crates change.

use std::cell::Cell;
use std::path::Path;
use std::time::SystemTime;

use super::answers::Answers;
use super::crates::Crates;
use super::metadata::{CargoSaid, Metadata, Options};
use super::scripts::Prepared;
use super::{OnStep, Opening};
use super::sources::plan_of;
use crate::build_folder::{BuildFolder, BuildNews};
use crate::player_build::{self, PlayerBuilt};
use crate::tools;

pub struct CratesBuilt {
    pub answers: Answers,
    /// Not at an earlier start.
    pub are_answers_new: bool,
    pub metadata: Metadata,
    pub player: PlayerBuilt,
    pub prepared: Prepared,
}

/// The step that takes long. Storvald knows it by these words.
const BUILDS_THE_CRATES: &str = "building the crates your app uses";

impl CratesBuilt {
    /// What is as it was at an earlier start is not done again. `runs_scripts`:
    /// also the build scripts whose files alone changed since they ran.
    pub fn make(options: &Options, skipper: Option<&Path>, runs_scripts: bool, on_step: OnStep<'_>) -> Result<CratesBuilt, String> {
        on_step(Opening::Step("checking which crates your app uses"));
        let started: SystemTime = SystemTime::now();
        let rust: String = tools::rustc_version(&options.folder)?;
        let last: Option<Answers> = Answers::last(options, &rust);
        let are_answers_new: bool = !last.as_ref().is_some_and(Answers::is_up_to_date);
        let (metadata, mut answers, said, before) = match last {
            Some(last) if !are_answers_new => (Metadata::of(&last.said, options)?, last, None, None),
            last => {
                let (said, all) = CargoSaid::ask(options, last.as_ref().map(|last| &last.said), &|news| on_step(Opening::Cargo(news)))?;
                let metadata: Metadata = Metadata::of(&said, options)?;
                let answers: Answers = Answers::new(options, said, &metadata, started);
                (metadata, answers, Some(all), last)
            }
        };
        let (crates, built) = std::thread::scope(|scope| {
            let crates = said.map(|said| scope.spawn(|| Crates::ask(options, &metadata, said, before.as_ref().and_then(Answers::crates_of_same_rust))));
            let built = (|| {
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
                let build_folder = BuildFolder::of_user(&tells)?;
                on_step(Opening::Step(BUILDS_THE_CRATES));
                let player: PlayerBuilt = player_build::build(&plan_of(&metadata)?, &build_folder)?;
                on_step(Opening::Step("running your app's build scripts"));
                let mut prepared: Prepared = Prepared::make(&metadata, options, skipper, &player, &build_folder)?;
                if runs_scripts {
                    prepared.run_outdated(&metadata)?;
                }
                Ok::<_, String>((player, prepared))
            })();
            (crates.map(|crates| crates.join().expect("asking for the crates does not panic")), built)
        });
        let (player, prepared) = built?;
        if let Some(crates) = crates {
            answers.crates = crates?;
        }
        Ok(CratesBuilt { answers, are_answers_new, metadata, player, prepared })
    }
}
