//! All that cargo and rustc do before a project's source can be read: at its
//! start, and again when its crates change.

use std::path::Path;
use std::time::SystemTime;

use super::asked::Asked;
use super::crates::Crates;
use super::metadata::{CargoSaid, Metadata, Options};
use super::scripts::Prepared;
use super::OnStep;
use super::sources::plan_of;
use crate::build_folder::BuildFolder;
use crate::player_build::{self, PlayerBuilt};
use crate::tools;

pub struct CratesBuilt {
    pub asked: Asked,
    /// Not at an earlier start.
    pub is_asked_anew: bool,
    pub metadata: Metadata,
    pub player: PlayerBuilt,
    pub prepared: Prepared,
}

impl CratesBuilt {
    /// What is as it was at an earlier start is not done again. `runs_scripts`:
    /// also the build scripts whose files alone changed since they ran.
    pub fn make(options: &Options, skipper: Option<&Path>, runs_scripts: bool, on_step: OnStep<'_>) -> Result<CratesBuilt, String> {
        on_step("asks cargo");
        let started: SystemTime = SystemTime::now();
        let rust: String = tools::rustc_version(&options.folder)?;
        let asked: Option<Asked> = Asked::find(options).filter(|asked| asked.rust == rust);
        let is_asked_anew: bool = asked.is_none();
        let said: CargoSaid = asked.as_ref().map_or_else(|| CargoSaid::ask(options), |asked| Ok(asked.said.clone()))?;
        let metadata: Metadata = Metadata::of(&said, options)?;
        let mut asked: Asked = asked.unwrap_or_else(|| Asked::new(options, said, &metadata, started));
        let (crates, built) = std::thread::scope(|scope| {
            let crates = is_asked_anew.then(|| scope.spawn(|| Crates::ask(options, &metadata)));
            let built = (|| {
                let waits = || on_step("waits until another project's crates are built");
                let build_folder = BuildFolder::of_user(&waits)?;
                on_step("builds the crates the project uses");
                let player: PlayerBuilt = player_build::build(&plan_of(&metadata)?, &build_folder)?;
                on_step("runs build scripts");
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
            asked.crates = crates?;
        }
        Ok(CratesBuilt { asked, is_asked_anew, metadata, player, prepared })
    }
}
