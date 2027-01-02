//! The colors of code: what each word of a line is, a table for each
//! language, and lines of chance that must not stop the scanner
//! (docs/todo-richtext.md, RT8.4).

use gogo_edit::languages::{self, ALL};
use gogo_edit::{CodeWord, Language, LineState};

/// The colored words of `text`, a line after another.
fn words_of(language: &Language, text: &str) -> Vec<(String, CodeWord)> {
    let mut state: LineState = LineState::default();
    let mut words: Vec<(String, CodeWord)> = Vec::new();
    for line in text.lines() {
        let mut last: usize = 0;
        language.words(line, &mut state, |start, end, word| {
            assert!(last <= start && start < end && end <= line.len(), "{}: {start}..{end} after {last} in {line:?}", language.name);
            last = end;
            words.push((line[start..end].to_string(), word));
        });
    }
    words
}

/// Checks that each of `expected`, `word|what it is`, comes in `text` in that
/// order; what comes between them is not looked at.
#[track_caller]
fn has_words(language: &Language, text: &str, expected: &[(&str, CodeWord)]) {
    let words: Vec<(String, CodeWord)> = words_of(language, text);
    let mut from: usize = 0;
    for (word, kind) in expected {
        match words[from..].iter().position(|(found, is)| found == word && is == kind) {
            Some(at) => from += at + 1,
            None => panic!("{}: no {word:?} as {kind:?} from word {from} on: {words:#?}", language.name),
        }
    }
}

/// What has no color in `text`.
#[track_caller]
fn has_none_of(language: &Language, text: &str, none: &[&str]) {
    let words: Vec<(String, CodeWord)> = words_of(language, text);
    for word in none {
        assert!(!words.iter().any(|(found, _)| found == word), "{}: {word:?} in {words:?}", language.name);
    }
}

use CodeWord::*;

#[test]
fn the_tables_are_in_order() {
    for language in ALL {
        for pair in language.words.windows(2) {
            assert!(pair[0].0 < pair[1].0, "{}: {:?} before {:?}", language.name, pair[0], pair[1]);
        }
        assert!(!language.is_any_case || language.words.iter().all(|(word, _)| word.to_lowercase() == *word), "{}", language.name);
        // A longer mark first: `"""` is no empty string and a quote.
        for (at, quote) in language.quotes.iter().enumerate() {
            assert!(language.quotes[..at].iter().all(|before| !quote.open.starts_with(before.open)), "{}: {:?}", language.name, quote.open);
        }
    }
    let mut endings: Vec<&str> = ALL.iter().flat_map(|language| language.endings).copied().collect();
    endings.sort_unstable();
    let count: usize = endings.len();
    endings.dedup();
    assert_eq!(endings.len(), count, "an ending is one language's");
}

#[test]
fn rust() {
    let text: &str = "#[derive(Debug)]\npub fn push<'a>(&mut self, at: &'a Vec<u32>) -> Option<char> {\n    let x = 'a'; let q = '\\''; // it's\n    if at.len() > MAX_LEN { return Some(0x1F_u8 as char); }\n    println!(\"a \\\" {}\", 1.5e-3);\n    let r = r#\"one \" two\n three\"# ; b\"bytes\"\n    /* a /* b */\n c */ self.width = 1..2;\n}";
    has_words(
        &languages::RUST,
        text,
        &[
            ("#[derive", Reference),
            ("Debug", Kind),
            ("pub", Keyword),
            ("fn", Keyword),
            ("push", Name),
            ("'a", Reference),
            ("self", Keyword),
            ("'a", Reference),
            ("Vec", Kind),
            ("u32", Kind),
            ("Option", Kind),
            ("'a'", Quoted),
            ("'\\''", Quoted),
            ("// it's", Comment),
            ("if", Value),
            ("len", Name),
            ("MAX_LEN", Style),
            ("return", Value),
            ("Some", Name),
            ("0x1F_u8", Number),
            ("println", Name),
            ("\"a \\\" {}\"", Quoted),
            ("1.5e-3", Number),
            ("r#\"one \" two", Quoted),
            (" three\"#", Quoted),
            ("b\"bytes\"", Quoted),
            ("/* a /* b */", Comment),
            (" c */", Comment),
            ("self", Keyword),
            ("width", Property),
            ("1", Number),
            ("2", Number),
        ],
    );
    has_none_of(&languages::RUST, text, &["at", "x", "r"]);
}

#[test]
fn c_and_its_family() {
    has_words(&languages::C, "#include <stdio.h>\n  # define MAX(a) 1\nstatic int main(void) { /* a\n b */ char c = '\"'; return L\"w\"; }", &[("#include", Keyword), ("<stdio.h>", Quoted), ("# define", Keyword), ("MAX", Name), ("static", Keyword), ("int", Kind), ("main", Name), ("void", Kind), ("/* a", Comment), (" b */", Comment), ("char", Kind), ("'\"'", Quoted), ("return", Value), ("L\"w\"", Quoted)]);
    has_words(&languages::C, "a = \"open\nint b;", &[("\"open", Quoted), ("int", Kind)]);
    has_words(&languages::CPP, "template <typename T> class A : public B { std::vector<int> v = 1'000; };", &[("template", Keyword), ("typename", Keyword), ("T", Kind), ("class", Keyword), ("A", Kind), ("public", Keyword), ("vector", Kind), ("1'000", Number)]);
    has_words(
        &languages::C_SHARP,
        "#region Body\n[Serializable]\npublic sealed class Ship : MonoBehaviour {\n    string path = @\"C:\\\"; var a = $\"{b}\";\n    string q = \"\"\"\n        a \"quoted\" word\n        \"\"\";\n    foreach (var x in list) yield return x.Width;\n}",
        &[("#region", Keyword), ("Serializable", Reference), ("public", Keyword), ("class", Keyword), ("Ship", Kind), ("MonoBehaviour", Kind), ("string", Kind), ("@\"C:\\\"", Quoted), ("var", Keyword), ("$\"{b}\"", Quoted), ("\"\"\"", Quoted), ("        a \"quoted\" word", Quoted), ("        \"\"\"", Quoted), ("foreach", Value), ("return", Value), ("Width", Property)],
    );
    has_words(&languages::JAVA, "@Override\npublic void run() { int a = 1; String s = \"b\"; throw new Error(); }", &[("@Override", Reference), ("public", Keyword), ("void", Kind), ("run", Name), ("int", Kind), ("String", Kind), ("\"b\"", Quoted), ("throw", Value), ("new", Keyword), ("Error", Name)]);
    has_words(&languages::KOTLIN, "@Composable fun Greet(name: String) = when (name) { else -> \"\"\"a\n b\"\"\" }", &[("@Composable", Reference), ("fun", Keyword), ("Greet", Name), ("String", Kind), ("when", Value), ("else", Value), ("\"\"\"a", Quoted), (" b\"\"\"", Quoted)]);
    has_words(&languages::SWIFT, "@State private var at: Int = 0\n#if DEBUG\nfunc go() async throws { guard let a = b else { return } }", &[("@State", Reference), ("private", Keyword), ("var", Keyword), ("Int", Kind), ("#if", Keyword), ("func", Keyword), ("go", Name), ("guard", Value), ("let", Keyword), ("else", Value)]);
    has_words(&languages::GO, "func main() {\n\tx := `raw \\`\n\tfor i := range xs { fmt.Println(i, nil) }\n}", &[("func", Keyword), ("main", Name), ("`raw \\`", Quoted), ("for", Value), ("range", Value), ("Println", Name), ("nil", Keyword)]);
}

#[test]
fn javascript_and_typescript() {
    has_words(&languages::JAVASCRIPT, "const $el = `a ${b}\n c`; // x\nasync function go() { await el.click(); return null; }", &[("const", Keyword), ("`a ${b}", Quoted), (" c`", Quoted), ("// x", Comment), ("async", Keyword), ("function", Keyword), ("go", Name), ("await", Value), ("click", Name), ("return", Value), ("null", Keyword)]);
    has_words(&languages::TYPESCRIPT, "export interface Ship { readonly name: string; go(): Promise<void>; }", &[("export", Keyword), ("interface", Keyword), ("Ship", Kind), ("readonly", Keyword), ("string", Kind), ("go", Name), ("Promise", Kind), ("void", Kind)]);
}

#[test]
fn python_and_gdscript() {
    has_words(&languages::PYTHON, "@cached\ndef go(self, n: int = 2) -> str:\n    \"\"\"What it's\n    for.\"\"\"\n    return f\"{n}\" if n else None  # \"c\"", &[("@cached", Reference), ("def", Keyword), ("go", Name), ("self", Keyword), ("int", Kind), ("2", Number), ("str", Kind), ("\"\"\"What it's", Quoted), ("    for.\"\"\"", Quoted), ("return", Value), ("f\"{n}\"", Quoted), ("None", Keyword), ("# \"c\"", Comment)]);
    has_words(&languages::GDSCRIPT, "@export var speed: float = 4.5\nfunc _ready() -> void:\n\t$Ship/Engine.start(Vector2.ZERO)", &[("@export", Reference), ("var", Keyword), ("float", Kind), ("4.5", Number), ("func", Keyword), ("_ready", Name), ("void", Keyword), ("$Ship/Engine", Reference), ("start", Name), ("Vector2", Kind), ("ZERO", Property)]);
}

#[test]
fn shells() {
    has_words(
        &languages::POWERSHELL,
        "param([string]$Round = 'a')\nforeach ($a in Get-Item b) { c }\n<# a\n b #>\nGet-ChildItem -Path $env:TEMP -Recurse | ForEach-Object { \"n: $_ `\"x\" } # c\nIF ($a -eq 1) { RETURN }\n$t = @'\n it's\n'@",
        &[("param", Keyword), ("string", Kind), ("$Round", Reference), ("'a'", Quoted), ("foreach", Value), ("Get-Item", Name), ("c", Name), ("<# a", Comment), (" b #>", Comment), ("Get-ChildItem", Name), ("-Path", Property), ("$env:TEMP", Reference), ("-Recurse", Property), ("ForEach-Object", Name), ("\"n: $_ `\"x\"", Quoted), ("# c", Comment), ("IF", Value), ("$a", Reference), ("-eq", Property), ("1", Number), ("RETURN", Value), ("$t", Reference), ("@'", Quoted), (" it's", Quoted), ("'@", Quoted)],
    );
    has_words(
        &languages::SHELL,
        "#!/bin/sh\nset -e\nfor f in *.rs; do cargo build --release \"$f\" ${HOME} a#b; done\ncat <<'EOF' > out\nit's $here\nEOF\necho done | grep one",
        &[("#!/bin/sh", Comment), ("set", Keyword), ("-e", Property), ("for", Value), ("do", Value), ("--release", Property), ("\"$f\"", Quoted), ("${HOME}", Reference), ("done", Value), ("cat", Name), ("EOF", Reference), ("it's $here", Quoted), ("EOF", Reference), ("echo", Name), ("done", Value), ("grep", Name)],
    );
}

#[test]
fn files_of_settings() {
    has_words(&languages::TOML, "# a\n[dependencies.serde]\nversion = \"1.0\" # b\ndefault-features = false\nlist = [1, 2]\n[[bin]]\na.b = { path = '..' }", &[("# a", Comment), ("dependencies.serde", Kind), ("version", Property), ("\"1.0\"", Quoted), ("# b", Comment), ("default-features", Property), ("false", Keyword), ("1", Number), ("bin", Kind), ("a.b", Property), ("path", Property), ("'..'", Quoted)]);
    has_words(&languages::JSON, "{ \"a\": \"b\", \"c\" : [true, -1.5, null] }", &[("\"a\"", Property), ("\"b\"", Quoted), ("\"c\"", Property), ("true", Keyword), ("1.5", Number), ("null", Keyword)]);
    let yaml: &str = "---\non:\n  push: [main, dev]\n- name: Build it # now\n  run: \"cargo: test\"\n  if: true\n  base: &base 12\n  url: https://a.b/c#d\n  other: *base";
    has_words(&languages::YAML, yaml, &[("---", Symbol), ("on", Property), ("push", Property), ("name", Property), ("# now", Comment), ("run", Property), ("\"cargo: test\"", Quoted), ("if", Property), ("true", Keyword), ("base", Property), ("&base", Reference), ("12", Number), ("url", Property), ("other", Property), ("*base", Reference)]);
    has_none_of(&languages::YAML, yaml, &["Build it", "https", "#d", "main"]);
}

#[test]
fn pages_and_styles() {
    let page: &str = "<!DOCTYPE html>\n<!-- a\n b -->\n<div class=\"x y\" data-id='1'>Tom &amp; Jerry's</div>\n<style>\n.card { color: red; }\n</style>\n<script type=\"module\">\nconst a = \"</b>\"; /* c\n d */ if (a) go();\n</script>\n<br/>text if";
    has_words(
        &languages::HTML,
        page,
        &[("DOCTYPE", Kind), ("<!-- a", Comment), (" b -->", Comment), ("div", Kind), ("class", Property), ("\"x y\"", Quoted), ("data-id", Property), ("'1'", Quoted), ("&amp;", Number), ("div", Kind), ("style", Kind), (".card", Style), ("color", Property), ("red", Value), ("style", Kind), ("script", Kind), ("type", Property), ("const", Keyword), ("\"</b>\"", Quoted), ("/* c", Comment), (" d */", Comment), ("if", Value), ("go", Name), ("script", Kind), ("br", Kind)],
    );
    has_none_of(&languages::HTML, page, &["Jerry", "text", "'s</div>"]);
    has_words(
        &languages::CSS,
        "@media (max-width: 600px) {\n  a:hover, #top > .card { color: #FF0000; margin: 0 -1.5em; }\n  /* a\n b */ --gap: calc(2px);\n}",
        &[("@media", Keyword), ("600", Number), ("px", Comment), ("a", Kind), ("hover", Keyword), ("#top", Reference), (".card", Style), ("/* a", Comment), (" b */", Comment), ("--gap", Property), ("calc", Name), ("2", Number), ("px", Comment)],
    );
    has_words(&languages::CSS, "a {\n  color: #FF0000;\n  margin: 0 -1.5em auto;\n}", &[("a", Kind), ("color", Property), ("#FF0000", Number), ("margin", Property), ("0", Number), ("1.5", Number), ("em", Comment), ("auto", Value)]);
}

#[test]
fn shaders() {
    has_words(&languages::WGSL, "@group(0) @binding(1) var tex: texture_2d<f32>;\nfn main(at: vec4f) -> @location(0) vec4f { return at; }", &[("@group", Reference), ("@binding", Reference), ("var", Keyword), ("texture_2d", Kind), ("f32", Kind), ("fn", Keyword), ("main", Name), ("vec4f", Kind), ("return", Value)]);
    has_words(&languages::HLSL, "#pragma kernel Main\n[numthreads(8,8,1)]\nvoid Main(uint3 id : SV_DispatchThreadID) { float4 c = tex.Load(id); }", &[("#pragma", Keyword), ("numthreads", Reference), ("8", Number), ("void", Kind), ("Main", Name), ("uint3", Kind), ("float4", Kind), ("Load", Name)]);
    has_words(&languages::GLSL, "shader_type canvas_item;\nuniform float speed : hint_range(0, 1);\nvoid fragment() { COLOR = texture(TEXTURE, UV); }", &[("shader_type", Keyword), ("canvas_item", Keyword), ("uniform", Keyword), ("float", Kind), ("hint_range", Keyword), ("void", Kind), ("fragment", Name), ("COLOR", Style), ("texture", Name), ("UV", Style)]);
    has_words(&languages::SHADERLAB, "Shader \"Unlit/A\" {\n  Properties { _MainTex (\"Texture\", 2D) = \"white\" {} }\n  SubShader { Pass { HLSLPROGRAM\n  #pragma vertex vert\n  ENDHLSL } }\n}", &[("Shader", Keyword), ("\"Unlit/A\"", Quoted), ("Properties", Keyword), ("\"Texture\"", Quoted), ("SubShader", Keyword), ("Pass", Keyword), ("HLSLPROGRAM", Keyword), ("#pragma", Keyword), ("ENDHLSL", Keyword)]);
}

#[test]
fn markdown_as_it_is_written() {
    let text: &str = "# Plan *a*\n\n> - [ ] **strong** and *slanted* `co`de` snake_case_word\n1. a [link](https://a.b) <!-- c -->\n2 * 3 * 4 \\*\n```rust\nfn go() { /* a\n```\nafter\n~~~~ python title\ndef go(): pass\n\"\"\"on\nand on\"\"\"\n~~~\n~~~~\n```\nif plain\n```\nend\n```rust\n    ```\nlet\n```\n    ```rust\n    use\n      ```\nif";
    has_words(
        &languages::MARKDOWN,
        text,
        &[
            ("# Plan *a*", Keyword),
            (">", Comment),
            ("-", Reference),
            ("[ ]", Reference),
            ("**strong**", Kind),
            ("*slanted*", Style),
            ("`co`", Quoted),
            ("1.", Reference),
            ("https://a.b", Reference),
            ("<!-- c -->", Comment),
            ("```rust", Symbol),
            ("fn", Keyword),
            ("go", Name),
            ("/* a", Comment),
            ("```", Symbol),
            ("~~~~ python title", Symbol),
            ("def", Keyword),
            ("pass", Value),
            ("\"\"\"on", Quoted),
            ("and on\"\"\"", Quoted),
            ("~~~~", Symbol),
            ("```", Symbol),
            ("```", Symbol),
            // Further in than 3 spaces they end no block, but one that starts there.
            ("```rust", Symbol),
            ("let", Keyword),
            ("```", Symbol),
            ("    ```rust", Symbol),
            ("use", Keyword),
            ("      ```", Symbol),
        ],
    );
    has_none_of(&languages::MARKDOWN, text, &["after", "end", "if", "* 3 *", "_case_"]);
}

/// A line reads the same whoever read the ones before it: its state is all it
/// needs. Lines of chance, of every language's marks and of letters of many
/// bytes, never stop the scanner, give words in order on whole letters, and
/// leave a state that a later line takes.
///
/// Red when a mark at a line's end reads past it, or an accent is cut.
#[test]
fn lines_of_chance_are_read() {
    const PIECES: [&str; 64] = [
        " ", "  ", "\t", "\"", "'", "`", "\"\"\"", "'''", "\\", "/", "//", "/*", "*/", "#", "##", "<#", "#>", "@", "@\"", "@'", "\"@", "$", "${", "}", "{", "(", ")", "[", "]", "<", ">", "</", "/>", "<!--", "-->", "&", ";", ":", ": ", "=", "==", "-", "--", ".", ",", "!", "?", "*", "**", "_", "~~~", "```", "```rust", "<<EOF", "EOF", "<script>", "</script>", "<style>", "é", "漢字", "👍🏽", "r#\"", "0x1.5e-", "fn",
    ];
    let mut seed: u64 = 11;
    let mut next = |below: usize| {
        seed = seed.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
        (seed >> 33) as usize % below
    };
    for _ in 0..4000 {
        let text: String = (0..next(40)).map(|_| if next(6) == 0 { "\n" } else { PIECES[next(PIECES.len())] }).collect();
        for language in ALL {
            let words: Vec<(String, CodeWord)> = words_of(language, &text);
            assert!(words.len() <= text.len());
        }
    }
    // Any state, also one no line of the language leaves.
    for state in 0..=u16::MAX {
        for language in ALL {
            let mut state: LineState = LineState(state);
            language.words("a \"é\" // b */ -->", &mut state, |_, _, _| {});
        }
    }
}
