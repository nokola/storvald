//! Builds ahead what the first start of a project waits for longest.

use std::path::Path;

use super::{News, Settings, news_of};
use crate::project;

/// Builds the crates that the project uses and the program that its code runs
/// in. The next `run` finds that done. See `project::build_ahead`.
pub fn build(settings: &Settings, on_news: impl Fn(News) + Sync) -> Result<(), String> {
    let skipper: &Path = settings.skipper.as_deref().ok_or("`Settings::skipper` is needed to build ahead")?;
    project::build_ahead(&settings.options, skipper, &|opening| on_news(news_of(opening, false)))
}
