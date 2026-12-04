//! Every call the engine makes into TurboDot's Java (`src/android/jni.rs`)
//! names a method TurboDot's Java has (`android/src/main/java`).
//!
//! Needed because a call into Java is found by its name while the app
//! runs: a method renamed or gone on one side builds on both, and fails
//! only on a phone, when the call is made.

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

#[test]
fn every_call_into_java_names_a_method_the_java_has() {
    let root: &Path = Path::new(env!("CARGO_MANIFEST_DIR"));
    let rust: String = std::fs::read_to_string(root.join("src/android/jni.rs")).expect("jni.rs");
    let mut java: String = String::new();
    java_sources(&root.join("android/src/main/java"), &mut java);
    let names: Vec<String> = called_names(&rust);
    // `jni.rs` calls about forty methods: fewer means the reading missed them.
    assert!(names.len() >= 30, "found {} names", names.len());
    let missing: Vec<&String> = names.iter().filter(|name| !ANDROID_METHODS.contains(&name.as_str()) && !declares(&java, name)).collect();
    assert!(missing.is_empty(), "jni.rs calls methods TurboDot's Java does not have: {missing:?}");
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
}
