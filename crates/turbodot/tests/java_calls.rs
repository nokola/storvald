//! Every call the engine makes into TurboDot's Java (`src/android/jni.rs`,
//! and each part's file beside it) names a method that Java has
//! (`android/`, and each part's library: `android-ads/`,
//! `android-billing/`), and passes what that method takes. Every signal a
//! part's Java sends is one its Rust reads (`AdEvent::parse`,
//! `PurchaseEvent::parse`).
//!
//! Needed because a call into Java and a signal back are found by their
//! names and parameters while the app runs: a name or a parameter changed
//! on one side builds on both, and fails only on a phone, when the call
//! is made or the answer is dropped.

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

/// Each `jni_str!("name")` of `rust` with the `jni_sig!("..")` right after
/// it, also on the next line: a call and the parameters it passes.
fn signed_calls(rust: &str) -> Vec<(String, String)> {
    let mut calls: Vec<(String, String)> = Vec::new();
    for rest in rust.split("jni_str!(\"").skip(1) {
        let Some((name, after)) = rest.split_once("\")") else { continue };
        if name.is_empty() || !name.chars().all(|c| c.is_ascii_alphanumeric()) {
            continue;
        }
        let after: &str = after.trim_start_matches(|c: char| c.is_whitespace() || c == ',' || c == '&');
        if let Some(signature) = after.strip_prefix("jni_sig!(\"").and_then(|sig| sig.split('"').next()) {
            calls.push((name.to_string(), signature.to_string()));
        }
    }
    calls
}

/// The JNI letters of a Kotlin or Java type ("Float", "float" -> "F"), for
/// the types TurboDot's Java passes; `?` for any other.
fn jni_type(kotlin_or_java: &str) -> String {
    let name: &str = kotlin_or_java.trim().trim_end_matches('?');
    match name {
        "String" | "java.lang.String" => "Ljava/lang/String;",
        "Float" | "float" => "F",
        "Boolean" | "boolean" => "Z",
        "Int" | "int" => "I",
        "Long" | "long" => "J",
        "Double" | "double" => "D",
        "ByteArray" | "byte[]" => "[B",
        "IntArray" | "int[]" => "[I",
        "Unit" | "void" => "V",
        "Any" | "Object" => "Ljava/lang/Object;",
        "ByteBuffer" | "java.nio.ByteBuffer" => "Ljava/nio/ByteBuffer;",
        "PlatformServices" => "Lcom/nokola/turbodot/PlatformServices;",
        _ => "?",
    }
    .to_string()
}

/// The text inside the parentheses that open `text`, and what follows
/// them.
fn in_parentheses(text: &str) -> Option<(&str, &str)> {
    let mut depth: usize = 0;
    for (at, c) in text.char_indices() {
        match c {
            '(' => depth += 1,
            ')' if depth == 1 => return Some((&text[1..at], &text[at + 1..])),
            ')' => depth -= 1,
            _ => {}
        }
    }
    None
}

/// The JNI signature of each method named `name` in `java`: a Kotlin `fun
/// name(..)`, the getter of a Kotlin property, or a Java `<type> name(..)`.
fn signatures(java: &str, name: &str) -> Vec<String> {
    let mut found: Vec<String> = Vec::new();
    for (at, _) in java.match_indices(&format!("fun {name}(")) {
        let Some((params, after)) = in_parentheses(&java[at + 4 + name.len()..]) else { continue };
        let types: String = params
            .split(',')
            .map(str::trim)
            .filter(|param| !param.is_empty())
            .map(|param| param.split_once(':').map(|(_, ty)| ty.split('=').next().unwrap_or("")).unwrap_or(param))
            .map(jni_type)
            .collect();
        let after: &str = after.trim_start();
        let returns: String = match after.strip_prefix(':') {
            Some(ty) => jni_type(ty.split(['{', '=', '\n']).next().unwrap_or("")),
            None => "V".to_string(),
        };
        found.push(format!("({types}){returns}"));
    }
    if let Some(property) = name.strip_prefix("get").filter(|rest| rest.starts_with(|c: char| c.is_ascii_uppercase())) {
        let property: String = property[..1].to_ascii_lowercase() + &property[1..];
        for word in ["var", "val"] {
            for (at, matched) in java.match_indices(&format!("{word} {property}:")) {
                let ty: &str = java[at + matched.len()..].split(['=', '\n']).next().unwrap_or("");
                found.push(format!("(){}", jni_type(ty)));
            }
        }
    }
    for (at, _) in java.match_indices(&format!(" {name}(")) {
        let before: &str = java[..at].trim_end();
        let word: &str = before.rsplit(|c: char| !(c.is_ascii_alphanumeric() || c == '_' || c == '[' || c == ']' || c == '.')).next().unwrap_or("");
        if word.is_empty() || ["return", "new", "throw", "else", "fun"].contains(&word) || !before.ends_with(word) {
            continue;
        }
        let Some((params, _)) = in_parentheses(&java[at + 1 + name.len()..]) else { continue };
        let types: String = params.split(',').map(str::trim).filter(|param| !param.is_empty()).map(|param| jni_type(param.trim_start_matches("final ").rsplit_once(' ').map(|(ty, _)| ty).unwrap_or(param))).collect();
        found.push(format!("({types}){}", jni_type(word)));
    }
    found
}

/// Each Rust file of calls into Java, the library folder whose Java it
/// calls, and the fewest calls with a signature it makes (fewer means the
/// reading missed them).
const SIGNED_CALLERS: [(&str, &str, usize); 3] = [("src/android/jni.rs", "android", 36), ("src/android/ads.rs", "android-ads", 14), ("src/android/billing.rs", "android-billing", 3)];

/// Needed because a call finds its method by name and parameters: a
/// parameter added or dropped on one side builds on both, and the call
/// fails on a phone (`NoSuchMethodError`).
#[test]
fn every_call_with_a_signature_passes_what_its_java_method_takes() {
    let root: &Path = Path::new(env!("CARGO_MANIFEST_DIR"));
    for (rust_file, java_folder, fewest) in SIGNED_CALLERS {
        let rust: String = std::fs::read_to_string(root.join(rust_file)).expect("a Rust file of calls");
        let mut java: String = String::new();
        java_sources(&root.join(java_folder).join("src/main/java"), &mut java);
        let calls: Vec<(String, String)> = signed_calls(&rust);
        assert!(calls.len() >= fewest, "{rust_file}: found {} calls with a signature", calls.len());
        let wrong: Vec<String> = calls
            .iter()
            .filter(|(name, _)| !ANDROID_METHODS.contains(&name.as_str()))
            .filter_map(|(name, signature)| {
                let declared: Vec<String> = signatures(&java, name);
                (!declared.contains(signature)).then(|| format!("{name} {signature}, Java has {declared:?}"))
            })
            .collect();
        assert!(wrong.is_empty(), "{rust_file} passes what {java_folder}'s Java does not take: {wrong:#?}");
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

#[test]
fn the_reading_finds_signatures_on_both_sides() {
    assert_eq!(signed_calls("call(jni_str!(\"loadBanner\"), &jni_sig!(\"(F)V\"), &[])\n with(jni_str!(\"mailLog\"),\n    &jni_sig!(\"()Z\"))\n jni_str!(\"bare\"))"), [("loadBanner".to_string(), "(F)V".to_string()), ("mailLog".to_string(), "()Z".to_string())]);
    assert_eq!(signatures("    fun loadBanner(widthDp: Float) {", "loadBanner"), ["(F)V"]);
    assert_eq!(signatures("    fun bannerHeightDp(\n        widthDp: Float,\n        dp: Int = 2,\n    ): Float {", "bannerHeightDp"), ["(FI)F"]);
    assert_eq!(signatures("    fun read(path: String): ByteArray? =", "read"), ["(Ljava/lang/String;)[B"]);
    assert_eq!(signatures("    public boolean isReady(final String id, float x) {", "isReady"), ["(Ljava/lang/String;F)Z"]);
    assert_eq!(signatures("    @JvmStatic var plugin: PlatformServices? = null", "getPlugin"), ["()Lcom/nokola/turbodot/PlatformServices;"]);
    assert_eq!(signatures("    fun take(thing: Thing) {", "take"), ["(?)V"], "a type the reading does not know matches no call");
    assert_eq!(signatures("        return isReady(id);", "isReady"), Vec::<String>::new());
}
