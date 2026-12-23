# Templates

What **New Game** and **New App** in Storvald start a project from. Storvald gets
a folder of this one from GitHub (`crates/storvald/src/template.rs`), so a change
here is in the next project of everyone, with no new Storvald. Claude then makes
the project (`crates/storvald/system/skills/new-project`).

| Folder | What is in it |
|---|---|
| `turbodot-app`, `turbodot-game` | a program that runs, and `recipe.md` |
| `html`, `svelte`, `godot`, `unreal`, `other` | `recipe.md` |

`recipe.md` tells Claude how to make the person's project. What holds for each of
them is in the skill.

The TurboDot ones use the crates on crates.io, not the ones in this repository.
Files that both have are the same in both, and `scripts/test-templates.sh`
checks that too.

## When the crates get a new version

1. `sh scripts/test-templates.sh`: the templates with the crates here.
2. Publish the crates they use:

   ```sh
   cargo publish -p gogo-edit -p gogo-ui -p gogo-text -p gogo-wgpu -p turbodot -p cargo-turbodot
   ```
3. Raise the version in the templates (`Cargo.toml`, `release.yml`), then
   `sh scripts/test-templates.sh --published`, and push. Pushed before the crates
   are there, they build for nobody.
