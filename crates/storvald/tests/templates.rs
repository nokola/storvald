//! The templates a new project starts from (`templates/` at the repository's
//! root). Not in the package, which has none of them (`exclude`).

use std::path::PathBuf;

use storvald::new_project::{MadeWith, NewProject, ProjectKind};
use storvald::skills::bundled;

/// Every pick on the page of a new game or app has a template with a recipe,
/// and Claude's skill for them names it.
///
/// Red when a template is renamed in one place: Claude then finds nothing to
/// start from, and only a person who made a project sees it.
#[test]
fn every_pick_has_its_template() {
    let skill: String = bundled().into_iter().find(|skill| skill.name == "new-project").expect("the skill is carried").text;
    let templates: PathBuf = PathBuf::from(concat!(env!("CARGO_MANIFEST_DIR"), "/../../templates"));
    for kind in [ProjectKind::Game, ProjectKind::App] {
        for made_with in [MadeWith::TurboDot, MadeWith::Html, MadeWith::Svelte, MadeWith::Godot, MadeWith::Unreal, MadeWith::Other] {
            let template: &str = NewProject { made_with, ..NewProject::new(kind, None) }.template();
            assert!(templates.join(template).join("recipe.md").is_file(), "templates/{template}/recipe.md");
            assert!(skill.contains(&format!("`{template}`")), "the skill names {template}");
        }
    }
}
