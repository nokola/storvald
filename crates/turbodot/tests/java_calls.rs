//! Every call the engine makes into TurboDot's Java (`src/android/jni.rs`,
//! and each part's file beside it) names a method that Java has
//! (`android/`, and each part's library: `android-ads/`,
//! `android-billing/`). Every signal a part's Java sends is one its Rust
//! reads (`AdEvent::parse`, `PurchaseEvent::parse`).
//!
//! Needed because a call into Java and a signal back are found by their
//! names while the app runs: a name changed on one side builds on both,
//! and fails only on a phone, when the call is made or the answer is
//! dropped.

use std::path::Path;

/// Names `jni.rs` uses that are Android's own methods, not TurboDot's.
const ANDROID_METHODS: [&str; 2] = ["getClassLoader", "loadClass"];

/// The names in `jni_str!("..")` that are a method's name (letters and
/// digits alone; a signature or a class path is neither).
fn called_names(rust: &str) -> Vec<String> {
    let mut names: Vec<String> = rust.split("jni_str!(\"").skip(1).map(|rest| rest.split('"').next().unwrap_or("").to_string()).filter(|name| !name.is_empty() && name.chars().all(|c| c.is_ascii_alphanumeric())).collect();
    names.sort();
    names.dedup();
    names
}

/// Whether `java` (Kotlin or Java) declares a method named `name`: a
/// Kotlin `fun name(`, the getter Kotlin makes for a property (`getX` of
/// `var x` or `val x`), or a Java `<type> name(`.
fn declares(java: &str, name: &str) -> bool {
    if java.contains(&format!("fun {name}(")) {
        return true;
    }
    if let Some(property) = name.strip_prefix("get").filter(|rest| rest.starts_with(|c: char| c.is_ascii_uppercase())) {
        let property: String = property[..1].to_ascii_lowercase() + &property[1..];
        if java.contains(&format!("var {property}:")) || java.contains(&format!("val {property}:")) {
            return true;
        }
    }
    java.match_indices(&format!(" {name}(")).any(|(at, _)| {
        let before: &str = java[..at].trim_end();
        let word: &str = before.rsplit(|c: char| !(c.is_ascii_alphanumeric() || c == '_' || c == '[' || c == ']' || c == '<' || c == '>')).next().unwrap_or("");
        !word.is_empty() && !["return", "new", "throw", "else"].contains(&word) && before.ends_with(word)
    })
}

/// Every Kotlin and Java file under `dir`, read.
fn java_sources(dir: &Path, out: &mut String) {
    for entry in std::fs::read_dir(dir).expect("the Java folder") {
        let path = entry.expect("an entry").path();
        if path.is_dir() {
            java_sources(&path, out);
        } else if matches!(path.extension().and_then(|e| e.to_str()), Some("kt" | "java")) {
            out.push_str(&std::fs::read_to_string(&path).expect("a source"));
            out.push('\n');
        }
    }
}

/// Each Rust file of calls into Java, the library folder whose Java it
/// calls, and the fewest names it calls (fewer means the reading missed
/// them).
const CALLERS: [(&str, &str, usize); 3] = [("src/android/jni.rs", "android", 30), ("src/android/ads.rs", "android-ads", 14), ("src/android/billing.rs", "android-billing", 3)];

#[test]
fn every_call_into_java_names_a_method_the_java_has() {
    let root: &Path = Path::new(env!("CARGO_MANIFEST_DIR"));
    for (rust_file, java_folder, fewest) in CALLERS {
        let rust: String = std::fs::read_to_string(root.join(rust_file)).expect("a Rust file of calls");
        let mut java: String = String::new();
        java_sources(&root.join(java_folder).join("src/main/java"), &mut java);
        let names: Vec<String> = called_names(&rust);
        assert!(names.len() >= fewest, "{rust_file}: found {} names", names.len());
        let missing: Vec<&String> = names.iter().filter(|name| !ANDROID_METHODS.contains(&name.as_str()) && !declares(&java, name)).collect();
        assert!(missing.is_empty(), "{rust_file} calls methods {java_folder}'s Java does not have: {missing:?}");
    }
}

/// The names in `emitSignal("..")` of `java`, also with the name on the
/// next line: the signals it sends.
fn sent_signals(java: &str) -> Vec<String> {
    let mut names: Vec<String> = java.split("emitSignal(").skip(1).filter_map(|rest| rest.trim_start().strip_prefix('"')).map(|rest| rest.split('"').next().unwrap_or("").to_string()).collect();
    names.sort();
    names.dedup();
    names
}

#[test]
fn every_signal_a_part_sends_is_one_its_rust_reads() {
    let root: &Path = Path::new(env!("CARGO_MANIFEST_DIR"));
    for (java_folder, rust_file, fewest) in [("android-ads", "src/ads.rs", 8), ("android-billing", "src/billing.rs", 2)] {
        let mut java: String = String::new();
        java_sources(&root.join(java_folder).join("src/main/java"), &mut java);
        let rust: String = std::fs::read_to_string(root.join(rust_file)).expect("a part's Rust");
        let names: Vec<String> = sent_signals(&java);
        assert!(names.len() >= fewest, "{java_folder}: found {} signals", names.len());
        let unread: Vec<&String> = names.iter().filter(|name| !rust.contains(&format!("\"{name}\" =>"))).collect();
        assert!(unread.is_empty(), "{java_folder}'s Java sends signals {rust_file} does not read: {unread:?}");
    }
}

#[test]
fn the_reading_finds_kotlin_and_java_methods_and_skips_calls() {
    assert!(declares("    fun mailLog(to: String): Boolean {", "mailLog"));
    assert!(declares("    public static void onNativeReady() {", "onNativeReady"));
    assert!(declares("    static native void nativeEmit(String name) ;", "nativeEmit") || declares("    external fun nativeEmit(name: String)", "nativeEmit"));
    assert!(!declares("        return mailLog(to);", "mailLog"));
    assert!(!declares("        plugin.mailLog(to);", "mailLog"));
    assert!(declares("    @JvmStatic var plugin: PlatformServices? = null", "getPlugin"));
    assert!(!declares("    @JvmStatic var plugin: PlatformServices? = null", "getPlug"));
    assert_eq!(called_names(r#"jni_str!("mailLog"), &jni_sig!("()V"), jni_str!("(Ljava/lang/String;)V")"#), ["mailLog"]);
    assert_eq!(sent_signals("emitSignal(\"a\", 1)\nemitSignal(\n    \"b\",\n)\nfun emitSignal(name: String)"), ["a", "b"]);
}
