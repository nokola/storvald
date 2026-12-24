//! What a library calls, `turbodot` first of all. An app keeps the version of
//! `turbodot` it was made with, and Rinko builds it with the newest
//! `rinko-player`.
//!
//! WARNING: only add to this file. Once it no longer compiles as it is, no app
//! made before runs live.

use rinko_player::{Applied, Asked, FileText, Panic, Player};

#[test]
fn a_library_of_any_age_calls_the_same_functions() {
    let _: fn() -> Option<Player> = rinko_player::connect;
    let _: fn() -> Option<Panic> = rinko_player::last_panic;
    let _: fn() -> Option<i32> = rinko_player::run_alone;
    let _: fn(&Player) -> i32 = Player::serve;
    let _: fn(&Player) -> Applied = Player::apply_waiting;
    let _: fn(&Player, Box<dyn Fn() + Send + Sync>) = |player, wake| player.on_waiting(wake);
    let _: fn(&Player) -> Option<Asked> = Player::take_asked;
    let _: fn(&Player, u32, Result<String, String>) = Player::answer;
    let _: fn(&Player) -> Vec<FileText> = Player::take_texts;

    let Applied { has_new_code, shall_quit, .. } = Applied::default();
    assert_eq!((has_new_code, shall_quit), (false, false));

    let Asked { number, words, folder, .. } = Asked { number: 1, ..Asked::default() };
    let (_, _, _): (u32, Vec<String>, String) = (number, words, folder);

    let FileText { path, text, .. } = FileText { path: "ui/menu.gogo".to_string(), ..FileText::default() };
    let (_, _): (String, Option<String>) = (path, text);

    let panic = Panic { message: "no such page".to_string(), ..Panic::default() };
    let Panic { message, file, line, calls, .. } = panic.clone();
    let (_, _, _, calls): (String, String, u32, Vec<(String, String, u32)>) = (message, file, line, calls);
    assert!(calls.is_empty());
}
