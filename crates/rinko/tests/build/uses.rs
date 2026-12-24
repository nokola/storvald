//! Values that are used after they moved: what Rinko says, and that it says
//! nothing where rustc says nothing.

use super::source::refusal_of;

/// Each source, with what is wrong in its `wrong`.
const MISTAKES: &[(&str, &str)] = &[
    (
        "pub fn wrong(name: String) -> usize {\n    drop(name);\n    name.len()\n}",
        "3: `name` was moved on line 2, and is used again",
    ),
    (
        "pub fn wrong() -> usize {\n    let names = vec![1];\n    for name in names {\n        drop(name);\n    }\n    names.len()\n}",
        "6: `names` was moved on line 3, and is used again",
    ),
    (
        "pub fn wrong(name: String, is_long: bool) -> usize {\n    if is_long {\n        drop(name);\n    }\n    name.len()\n}",
        "5: `name` was moved on line 3, and is used again",
    ),
    (
        "pub fn wrong(name: String) {\n    for _ in 0..3 {\n        drop(name);\n    }\n}",
        "3: `name` was moved here, the time before in this loop",
    ),
    (
        "pub struct Star { name: String, size: u32 }\npub fn wrong(star: Star) -> (String, Star) {\n    let name = star.name;\n    (name, star)\n}",
        "4: `star.name` was moved on line 3, and `star` is used again",
    ),
    (
        "pub struct Star { name: String, size: u32 }\npub fn wrong(star: Star) -> u32 {\n    drop(star);\n    star.size\n}",
        "4: `star` was moved on line 3, and `star.size` is used again",
    ),
    (
        "pub fn wrong(name: Option<String>) -> bool {\n    if let Some(name) = name {\n        drop(name);\n    }\n    name.is_some()\n}",
        "5: a part of `name` was moved on line 2, and `name` is used again",
    ),
    (
        "pub fn wrong(name: String) -> usize {\n    let count = move || name.len();\n    count() + name.len()\n}",
        "3: `name` was moved on line 2, and is used again",
    ),
    (
        "pub fn wrong(name: String) {\n    let once = move || drop(name);\n    once();\n    once();\n}",
        "4: `once` was moved on line 3, and is used again",
    ),
    (
        "pub fn wrong(name: String) -> impl FnOnce() -> usize {\n    move || {\n        drop(name);\n        name.len()\n    }\n}",
        "4: `name` was moved on line 3, and is used again",
    ),
    (
        "pub async fn wrong(name: String) -> usize {\n    drop(name);\n    std::future::ready(()).await;\n    name.len()\n}",
        "4: `name` was moved on line 2, and is used again",
    ),
    (
        "pub fn wrong(is_set: bool) -> usize {\n    let name: String;\n    if is_set {\n        name = String::new();\n    }\n    name.len()\n}",
        "6: `name` is used before it has a value",
    ),
    (
        "pub struct Star { name: String }\nimpl Star {\n    pub fn wrong(&self) -> String {\n        self.name\n    }\n}",
        "4: `self.name` is behind a reference, and can't be moved out of it",
    ),
    (
        "pub fn wrong(names: &Vec<String>) -> String {\n    names[0]\n}",
        "2: this value is behind a reference, and can't be moved out of it",
    ),
    (
        "pub fn wrong(name: &mut Option<String>) -> usize {\n    match *name {\n        Some(name) => name.len(),\n        None => 0,\n    }\n}",
        "2: a part of `name` is behind a reference, and can't be moved out of it",
    ),
];

#[test]
fn a_value_that_moved_is_not_used_again() {
    for (source, expected) in MISTAKES {
        let refusal = refusal_of(source, "wrong");
        let start: usize = source[..source.find("fn wrong").unwrap()].rfind("pub").unwrap();
        let line: usize = source[..start + refusal.span.start as usize].lines().count().max(1);
        assert_eq!(format!("{line}: {}", refusal.what), *expected, "{source}");
        assert!(refusal.is_mistake, "{source}");
    }
}
