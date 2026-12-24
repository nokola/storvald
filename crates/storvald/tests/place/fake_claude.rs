//! A stand-in for `claude`, which a test builds with `rustc` alone, for a
//! Storvald that starts its programs itself (`tests/live/templates.rs`).
//!
//! In a chat it answers each message in lines of JSON, as Claude Code does, and
//! counts them. In a
//! terminal it writes each line it hears into `heard.txt`, beside its own file.
//! It says that no session runs elsewhere.

use std::io::BufRead;

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let lines = std::io::stdin().lock().lines().map_while(Result::ok);
    if args.first().is_some_and(|word| word == "agents") {
        println!("[]");
    } else if args.iter().any(|word| word == "stream-json") {
        for (at, line) in lines.filter(|line| line.contains(r#""type":"user""#)).enumerate() {
            // The person's words, up to the first one JSON writes in its own way.
            let words: &str = line.split_once(r#""text":""#).and_then(|(_, rest)| rest.split(['"', '\\']).next()).unwrap_or_default();
            let answer: String = format!("{}: I heard {words}.", at + 1);
            println!(r#"{{"type":"system","subtype":"init","model":"claude-haiku-5-5","permissionMode":"default","claude_code_version":"2.1.352"}}"#);
            println!(r#"{{"type":"assistant","message":{{"role":"assistant","content":[{{"type":"text","text":"{answer}"}}]}},"parent_tool_use_id":null}}"#);
            println!(r#"{{"type":"result","subtype":"success","is_error":false,"result":"{answer}"}}"#);
        }
    } else {
        println!("Say something.");
        let file = std::env::current_exe().expect("it has a file").with_file_name("heard.txt");
        for line in lines {
            println!("I heard {line}.");
            std::fs::write(&file, line).expect("the disk has room");
        }
    }
}
