//! The languages an editor knows, each a table (`Language`): its comments,
//! its strings, the marks that close by themselves, and its words by what
//! they are. Add one here, and to `ALL`.

use crate::colors::CodeWord::{self, Keyword, Kind, Reference, Style, Value};
use crate::language::{Annotation, Language, Pair, Quote, Scan};

/// Every language, in the order a file's name is looked up.
pub static ALL: [&Language; 24] = [&RUST, &C_SHARP, &C, &CPP, &JAVA, &KOTLIN, &JAVASCRIPT, &TYPESCRIPT, &GO, &SWIFT, &PYTHON, &GDSCRIPT, &POWERSHELL, &SHELL, &TOML, &YAML, &JSON, &HTML, &CSS, &WGSL, &HLSL, &GLSL, &SHADERLAB, &MARKDOWN];

/// `words` in the order of their letters, as `Language::words` is looked up.
const fn sorted<const N: usize>(mut words: [(&'static str, CodeWord); N]) -> [(&'static str, CodeWord); N] {
    let mut at: usize = 1;
    while at < N {
        let mut place: usize = at;
        while place > 0 && is_before(words[place].0, words[place - 1].0) {
            words.swap(place, place - 1);
            place -= 1;
        }
        at += 1;
    }
    words
}

/// Whether `one` comes before `other`, by bytes.
const fn is_before(one: &str, other: &str) -> bool {
    let (one, other): (&[u8], &[u8]) = (one.as_bytes(), other.as_bytes());
    let mut at: usize = 0;
    while at < one.len() && at < other.len() {
        if one[at] != other[at] {
            return one[at] < other[at];
        }
        at += 1;
    }
    one.len() < other.len()
}

/// A language's words by what they are, sorted while the program is built:
/// `words! { Keyword: "fn" "pub"; Kind: "u32" }`.
macro_rules! words {
    ($($kind:ident: $($word:literal)*);* $(;)?) => {{
        const WORDS: &[(&str, CodeWord)] = &sorted([$($(($word, $kind)),*),*]);
        WORDS
    }};
}

const DOUBLE: Quote = Quote::new("\"");
const SINGLE: Quote = Quote::new("'");

/// What most languages close: brackets, and quotes in code.
const BRACKETS_AND_QUOTES: &[Pair] = &[Pair::new("{", "}"), Pair::new("[", "]"), Pair::new("(", ")"), Pair::in_code("\"", "\""), Pair::in_code("'", "'")];
const BRACKETS_AND_DOUBLE: &[Pair] = &[Pair::new("{", "}"), Pair::new("[", "]"), Pair::new("(", ")"), Pair::in_code("\"", "\"")];
const WITH_BACKTICKS: &[Pair] = &[Pair::new("{", "}"), Pair::new("[", "]"), Pair::new("(", ")"), Pair::in_code("\"", "\""), Pair::in_code("'", "'"), Pair::in_code("`", "`")];
const AROUND: &[Pair] = &[Pair::new("{", "}"), Pair::new("[", "]"), Pair::new("(", ")"), Pair::new("\"", "\""), Pair::new("'", "'")];
const AROUND_BACKTICKS: &[Pair] = &[Pair::new("{", "}"), Pair::new("[", "]"), Pair::new("(", ")"), Pair::new("\"", "\""), Pair::new("'", "'"), Pair::new("`", "`")];

/// A language whose code looks like C's: what most tables below start from.
const LIKE_C: Language = Language {
    line_comments: &["//"],
    block_comment: Some(("/*", "*/")),
    quotes: &[DOUBLE, SINGLE],
    closing_pairs: BRACKETS_AND_QUOTES,
    surrounding_pairs: AROUND,
    scan: Scan::Code,
    colors_names: true,
    ..Language::PLAIN
};

pub static RUST: Language = Language {
    name: "Rust",
    endings: &["rs"],
    tags: &["rust"],
    quotes: &[DOUBLE.many_lines(), SINGLE],
    closing_pairs: BRACKETS_AND_DOUBLE,
    nests_comments: true,
    has_lifetimes: true,
    has_raw_strings: true,
    quote_prefixes: "bcr",
    annotation: Annotation::Attribute,
    words: words! {
        Keyword: "as" "async" "await" "const" "crate" "dyn" "enum" "extern" "false" "fn" "impl" "in" "let" "macro_rules" "mod" "move" "mut" "pub" "ref" "self" "Self" "static" "struct" "super" "trait" "true" "type" "union" "unsafe" "use" "where";
        Value: "break" "continue" "else" "for" "if" "loop" "match" "return" "while" "yield";
        Kind: "bool" "char" "f32" "f64" "i8" "i16" "i32" "i64" "i128" "isize" "str" "u8" "u16" "u32" "u64" "u128" "usize";
    },
    ..LIKE_C
};

pub static C_SHARP: Language = Language {
    name: "C#",
    endings: &["cs", "csx"],
    tags: &["csharp", "c#"],
    quotes: &[
        Quote { open: "$\"\"\"", close: "\"\"\"", escape: None, is_many_lines: true },
        Quote { open: "\"\"\"", close: "\"\"\"", escape: None, is_many_lines: true },
        Quote { open: "$@\"", close: "\"", escape: None, is_many_lines: true },
        Quote { open: "@$\"", close: "\"", escape: None, is_many_lines: true },
        Quote { open: "@\"", close: "\"", escape: None, is_many_lines: true },
        Quote { open: "$\"", ..DOUBLE },
        DOUBLE,
        SINGLE,
    ],
    annotation: Annotation::Brackets,
    has_hash_lines: true,
    words: words! {
        Keyword: "abstract" "as" "async" "base" "checked" "class" "const" "delegate" "enum" "event" "explicit" "extern" "false" "file" "fixed" "get" "global" "implicit" "in" "init" "interface" "internal" "is" "lock" "nameof" "namespace" "new" "not" "null" "operator" "or" "and" "out" "override" "params" "partial" "private" "protected" "public" "readonly" "record" "ref" "required" "sealed" "set" "sizeof" "stackalloc" "static" "struct" "this" "true" "typeof" "unchecked" "unsafe" "using" "value" "var" "virtual" "volatile" "when" "where" "with";
        Value: "await" "break" "case" "catch" "continue" "default" "do" "else" "finally" "for" "foreach" "goto" "if" "return" "switch" "throw" "try" "while" "yield";
        Kind: "bool" "byte" "char" "decimal" "double" "dynamic" "float" "int" "long" "nint" "nuint" "object" "sbyte" "short" "string" "uint" "ulong" "ushort" "void";
    },
    ..LIKE_C
};

pub static C: Language = Language {
    name: "C",
    endings: &["c", "h"],
    tags: &["c"],
    quote_prefixes: "LuU8",
    has_hash_lines: true,
    words: words! {
        Keyword: "alignas" "alignof" "auto" "const" "constexpr" "enum" "extern" "false" "inline" "nullptr" "register" "restrict" "signed" "sizeof" "static" "static_assert" "struct" "thread_local" "true" "typedef" "typeof" "union" "unsigned" "volatile" "NULL";
        Value: "break" "case" "continue" "default" "do" "else" "for" "goto" "if" "return" "switch" "while";
        Kind: "bool" "char" "double" "float" "int" "int8_t" "int16_t" "int32_t" "int64_t" "intptr_t" "long" "ptrdiff_t" "short" "size_t" "ssize_t" "uint8_t" "uint16_t" "uint32_t" "uint64_t" "uintptr_t" "void" "wchar_t";
    },
    ..LIKE_C
};

pub static CPP: Language = Language {
    name: "C++",
    endings: &["cpp", "cc", "cxx", "hpp", "hh", "hxx", "inl", "ipp", "ixx", "mm"],
    tags: &["cpp", "c++"],
    quote_prefixes: "LuU8R",
    has_hash_lines: true,
    words: words! {
        Keyword: "alignas" "alignof" "and" "asm" "auto" "class" "concept" "const" "const_cast" "consteval" "constexpr" "constinit" "decltype" "delete" "dynamic_cast" "enum" "explicit" "export" "extern" "false" "final" "friend" "import" "inline" "module" "mutable" "namespace" "new" "noexcept" "not" "nullptr" "operator" "or" "override" "private" "protected" "public" "register" "reinterpret_cast" "requires" "signed" "sizeof" "static" "static_assert" "static_cast" "struct" "template" "this" "thread_local" "true" "typedef" "typeid" "typename" "union" "unsigned" "using" "virtual" "volatile" "NULL";
        Value: "break" "case" "catch" "co_await" "co_return" "co_yield" "continue" "default" "do" "else" "for" "goto" "if" "return" "switch" "throw" "try" "while";
        Kind: "bool" "char" "char8_t" "char16_t" "char32_t" "double" "float" "int" "int8_t" "int16_t" "int32_t" "int64_t" "intptr_t" "long" "ptrdiff_t" "short" "size_t" "string" "string_view" "uint8_t" "uint16_t" "uint32_t" "uint64_t" "uintptr_t" "vector" "void" "wchar_t";
    },
    ..LIKE_C
};

pub static JAVA: Language = Language {
    name: "Java",
    endings: &["java"],
    tags: &["java"],
    quotes: &[Quote::new("\"\"\"").many_lines(), DOUBLE, SINGLE],
    annotation: Annotation::At,
    words: words! {
        Keyword: "abstract" "assert" "class" "const" "enum" "extends" "false" "final" "implements" "import" "instanceof" "interface" "module" "native" "new" "non-sealed" "null" "package" "permits" "private" "protected" "public" "record" "requires" "sealed" "static" "strictfp" "super" "synchronized" "this" "throws" "transient" "true" "var" "volatile";
        Value: "break" "case" "catch" "continue" "default" "do" "else" "finally" "for" "goto" "if" "return" "switch" "throw" "try" "when" "while" "yield";
        Kind: "boolean" "byte" "char" "double" "float" "int" "long" "short" "void";
    },
    ..LIKE_C
};

pub static KOTLIN: Language = Language {
    name: "Kotlin",
    endings: &["kt", "kts", "gradle"],
    tags: &["kotlin"],
    quotes: &[Quote { open: "\"\"\"", close: "\"\"\"", escape: None, is_many_lines: true }, DOUBLE, SINGLE],
    nests_comments: true,
    annotation: Annotation::At,
    words: words! {
        Keyword: "abstract" "actual" "annotation" "as" "by" "class" "companion" "const" "constructor" "crossinline" "data" "enum" "expect" "external" "false" "final" "fun" "get" "import" "in" "infix" "init" "inline" "inner" "interface" "internal" "is" "it" "lateinit" "noinline" "null" "object" "open" "operator" "out" "override" "package" "private" "protected" "public" "reified" "sealed" "set" "super" "suspend" "tailrec" "this" "true" "typealias" "val" "value" "var" "vararg" "where";
        Value: "break" "catch" "continue" "do" "else" "finally" "for" "if" "return" "throw" "try" "when" "while";
    },
    ..LIKE_C
};

pub static JAVASCRIPT: Language = Language {
    name: "JavaScript",
    endings: &["js", "mjs", "cjs", "jsx"],
    tags: &["javascript"],
    words: words! {
        Keyword: "as" "async" "class" "const" "constructor" "debugger" "delete" "export" "extends" "false" "from" "function" "get" "import" "in" "instanceof" "let" "new" "null" "of" "set" "static" "super" "this" "true" "typeof" "undefined" "var" "void" "with" "NaN" "Infinity";
        Value: "await" "break" "case" "catch" "continue" "default" "do" "else" "finally" "for" "if" "return" "switch" "throw" "try" "while" "yield";
    },
    ..LIKE_JAVASCRIPT
};

pub static TYPESCRIPT: Language = Language {
    name: "TypeScript",
    endings: &["ts", "mts", "cts", "tsx"],
    tags: &["typescript"],
    words: words! {
        Keyword: "abstract" "as" "asserts" "async" "class" "const" "constructor" "debugger" "declare" "delete" "enum" "export" "extends" "false" "from" "function" "get" "implements" "import" "in" "infer" "instanceof" "interface" "is" "keyof" "let" "namespace" "new" "null" "of" "override" "private" "protected" "public" "readonly" "satisfies" "set" "static" "super" "this" "true" "type" "typeof" "undefined" "var" "with" "NaN" "Infinity";
        Value: "await" "break" "case" "catch" "continue" "default" "do" "else" "finally" "for" "if" "return" "switch" "throw" "try" "while" "yield";
        Kind: "any" "bigint" "boolean" "never" "number" "object" "string" "symbol" "unknown" "void";
    },
    ..LIKE_JAVASCRIPT
};

/// What JavaScript and TypeScript share.
const LIKE_JAVASCRIPT: Language = Language {
    quotes: &[DOUBLE, SINGLE, Quote::new("`").many_lines()],
    closing_pairs: WITH_BACKTICKS,
    surrounding_pairs: AROUND_BACKTICKS,
    annotation: Annotation::At,
    word_marks: "$",
    ..LIKE_C
};

pub static GO: Language = Language {
    name: "Go",
    endings: &["go"],
    tags: &["go", "golang"],
    quotes: &[DOUBLE, SINGLE, Quote { open: "`", close: "`", escape: None, is_many_lines: true }],
    closing_pairs: WITH_BACKTICKS,
    surrounding_pairs: AROUND_BACKTICKS,
    words: words! {
        Keyword: "chan" "const" "false" "func" "import" "interface" "iota" "map" "nil" "package" "struct" "true" "type" "var";
        Value: "break" "case" "continue" "default" "defer" "else" "fallthrough" "for" "go" "goto" "if" "range" "return" "select" "switch";
        Kind: "any" "bool" "byte" "comparable" "complex64" "complex128" "error" "float32" "float64" "int" "int8" "int16" "int32" "int64" "rune" "string" "uint" "uint8" "uint16" "uint32" "uint64" "uintptr";
    },
    ..LIKE_C
};

pub static SWIFT: Language = Language {
    name: "Swift",
    endings: &["swift"],
    tags: &["swift"],
    quotes: &[Quote::new("\"\"\"").many_lines(), DOUBLE],
    closing_pairs: BRACKETS_AND_DOUBLE,
    nests_comments: true,
    has_hash_lines: true,
    annotation: Annotation::At,
    words: words! {
        Keyword: "actor" "any" "as" "associatedtype" "async" "class" "convenience" "deinit" "dynamic" "enum" "extension" "false" "fileprivate" "final" "func" "get" "import" "in" "indirect" "infix" "init" "inout" "internal" "is" "isolated" "lazy" "let" "mutating" "nil" "nonisolated" "nonmutating" "open" "operator" "optional" "override" "precedencegroup" "private" "protocol" "public" "required" "rethrows" "self" "Self" "set" "some" "static" "struct" "subscript" "super" "throws" "true" "try" "typealias" "unowned" "var" "weak" "willSet" "didSet";
        Value: "await" "break" "case" "catch" "continue" "default" "defer" "do" "else" "fallthrough" "for" "guard" "if" "repeat" "return" "switch" "throw" "where" "while";
    },
    ..LIKE_C
};

/// What Python and GDScript share.
const LIKE_PYTHON: Language = Language {
    line_comments: &["#"],
    quotes: &[Quote::new("\"\"\"").many_lines(), Quote::new("'''").many_lines(), DOUBLE, SINGLE],
    closing_pairs: BRACKETS_AND_QUOTES,
    surrounding_pairs: AROUND,
    deeper_after: ":",
    scan: Scan::Code,
    colors_names: true,
    annotation: Annotation::At,
    ..Language::PLAIN
};

pub static PYTHON: Language = Language {
    name: "Python",
    endings: &["py", "pyi", "pyw"],
    tags: &["python"],
    quote_prefixes: "rRbBfFuU",
    words: words! {
        Keyword: "and" "as" "async" "class" "def" "del" "False" "from" "global" "import" "in" "is" "lambda" "None" "nonlocal" "not" "or" "self" "cls" "True" "type";
        Value: "assert" "await" "break" "case" "continue" "elif" "else" "except" "finally" "for" "if" "match" "pass" "raise" "return" "try" "while" "with" "yield";
        Kind: "bool" "bytes" "dict" "float" "int" "list" "object" "set" "str" "tuple";
    },
    ..LIKE_PYTHON
};

pub static GDSCRIPT: Language = Language {
    name: "GDScript",
    endings: &["gd"],
    tags: &["gdscript"],
    quote_prefixes: "r",
    has_dollar_names: true,
    has_paths: true,
    words: words! {
        Keyword: "and" "as" "class" "class_name" "const" "enum" "extends" "false" "func" "in" "is" "namespace" "not" "null" "or" "preload" "self" "signal" "static" "super" "true" "var" "void" "INF" "NAN" "PI" "TAU";
        Value: "assert" "await" "break" "breakpoint" "continue" "elif" "else" "for" "if" "match" "pass" "return" "when" "while";
        Kind: "bool" "float" "int";
    },
    ..LIKE_PYTHON
};

pub static POWERSHELL: Language = Language {
    name: "PowerShell",
    endings: &["ps1", "psm1", "psd1"],
    tags: &["powershell", "pwsh"],
    line_comments: &["#"],
    block_comment: Some(("<#", "#>")),
    quotes: &[
        Quote { open: "@\"", close: "\"@", escape: None, is_many_lines: true },
        Quote { open: "@'", close: "'@", escape: None, is_many_lines: true },
        Quote { open: "\"", close: "\"", escape: Some('`'), is_many_lines: true },
        Quote { open: "'", close: "'", escape: None, is_many_lines: true },
    ],
    closing_pairs: BRACKETS_AND_QUOTES,
    surrounding_pairs: AROUND,
    scan: Scan::Code,
    colors_names: true,
    has_dollar_names: true,
    has_dash_words: true,
    has_commands: true,
    is_any_case: true,
    word_marks: "-",
    words: words! {
        Keyword: "begin" "class" "configuration" "data" "dynamicparam" "end" "enum" "filter" "function" "hidden" "in" "param" "process" "static" "using" "workflow";
        Value: "break" "catch" "continue" "do" "else" "elseif" "exit" "finally" "for" "foreach" "if" "return" "switch" "throw" "trap" "try" "until" "while";
        Kind: "array" "bool" "byte" "char" "datetime" "double" "hashtable" "int" "long" "object" "psobject" "string" "void";
    },
    ..Language::PLAIN
};

pub static SHELL: Language = Language {
    name: "Shell",
    endings: &["sh", "bash", "zsh", "ksh"],
    tags: &["shell", "shellscript", "console"],
    names: &[".bashrc", ".bash_profile", ".profile", ".zshrc", ".zprofile"],
    line_comments: &["#"],
    quotes: &[DOUBLE.many_lines(), Quote { open: "'", close: "'", escape: None, is_many_lines: true }, Quote::new("`")],
    closing_pairs: WITH_BACKTICKS,
    surrounding_pairs: AROUND_BACKTICKS,
    scan: Scan::Code,
    colors_names: true,
    is_comment_after_space: true,
    has_dollar_names: true,
    has_dash_words: true,
    has_commands: true,
    has_here_text: true,
    word_marks: "-",
    words: words! {
        Keyword: "alias" "declare" "export" "function" "in" "local" "readonly" "select" "set" "shift" "source" "trap" "typeset" "unset" "false" "true";
        Value: "break" "case" "continue" "do" "done" "elif" "else" "esac" "exit" "fi" "for" "if" "return" "then" "until" "while";
    },
    ..Language::PLAIN
};

pub static TOML: Language = Language {
    name: "TOML",
    endings: &["toml"],
    tags: &["toml"],
    names: &["cargo.lock"],
    line_comments: &["#"],
    quotes: &[Quote::new("\"\"\"").many_lines(), Quote { open: "'''", close: "'''", escape: None, is_many_lines: true }, DOUBLE, Quote { escape: None, ..SINGLE }],
    closing_pairs: BRACKETS_AND_QUOTES,
    surrounding_pairs: AROUND,
    scan: Scan::Code,
    annotation: Annotation::Brackets,
    key_mark: Some(b'='),
    is_key_anywhere: true,
    word_marks: "-.",
    words: words! { Keyword: "false" "inf" "nan" "true" },
    ..Language::PLAIN
};

pub static YAML: Language = Language {
    name: "YAML",
    endings: &["yaml", "yml"],
    tags: &["yaml"],
    line_comments: &["#"],
    quotes: &[DOUBLE.many_lines(), Quote { open: "'", close: "'", escape: None, is_many_lines: true }],
    closing_pairs: BRACKETS_AND_QUOTES,
    surrounding_pairs: AROUND,
    deeper_after: ":",
    scan: Scan::Yaml,
    key_mark: Some(b':'),
    words: words! { Keyword: "false" "False" "no" "null" "Null" "off" "on" "true" "True" "yes" "~" },
    ..Language::PLAIN
};

pub static JSON: Language = Language {
    name: "JSON",
    endings: &["json", "jsonc", "json5", "webmanifest"],
    tags: &["json"],
    line_comments: &["//"],
    block_comment: Some(("/*", "*/")),
    quotes: &[DOUBLE, SINGLE],
    closing_pairs: BRACKETS_AND_DOUBLE,
    surrounding_pairs: AROUND,
    scan: Scan::Code,
    key_mark: Some(b':'),
    is_key_anywhere: true,
    words: words! { Keyword: "false" "null" "true" },
    ..Language::PLAIN
};

pub static HTML: Language = Language {
    name: "HTML",
    endings: &["html", "htm", "xhtml", "xml", "xaml", "svg", "csproj", "props", "targets", "plist", "vue", "svelte", "resx"],
    tags: &["html", "xml"],
    block_comment: Some(("<!--", "-->")),
    quotes: &[DOUBLE, SINGLE],
    closing_pairs: BRACKETS_AND_QUOTES,
    surrounding_pairs: &[Pair::new("<", ">"), Pair::new("{", "}"), Pair::new("(", ")"), Pair::new("\"", "\""), Pair::new("'", "'")],
    scan: Scan::Page,
    ..Language::PLAIN
};

pub static CSS: Language = Language {
    name: "CSS",
    endings: &["css", "scss", "less"],
    tags: &["css"],
    block_comment: Some(("/*", "*/")),
    quotes: &[DOUBLE, SINGLE],
    closing_pairs: BRACKETS_AND_QUOTES,
    surrounding_pairs: AROUND,
    scan: Scan::Styles,
    ..Language::PLAIN
};

pub static WGSL: Language = Language {
    name: "WGSL",
    endings: &["wgsl"],
    tags: &["wgsl"],
    quotes: &[],
    closing_pairs: BRACKETS,
    nests_comments: true,
    annotation: Annotation::At,
    words: words! {
        Keyword: "alias" "const" "const_assert" "diagnostic" "enable" "false" "fn" "function" "let" "override" "private" "read" "read_write" "requires" "storage" "struct" "true" "uniform" "var" "workgroup" "write";
        Value: "break" "case" "continue" "continuing" "default" "discard" "else" "for" "if" "loop" "return" "switch" "while";
        Kind: "array" "atomic" "bool" "f16" "f32" "i32" "mat2x2" "mat2x3" "mat2x4" "mat3x2" "mat3x3" "mat3x4" "mat4x2" "mat4x3" "mat4x4" "ptr" "sampler" "sampler_comparison" "texture_1d" "texture_2d" "texture_2d_array" "texture_3d" "texture_cube" "texture_cube_array" "texture_depth_2d" "texture_depth_2d_array" "texture_depth_cube" "texture_external" "texture_multisampled_2d" "texture_storage_2d" "texture_storage_3d" "u32" "vec2" "vec2f" "vec2i" "vec2u" "vec3" "vec3f" "vec3i" "vec3u" "vec4" "vec4f" "vec4i" "vec4u" "mat4x4f" "mat3x3f";
    },
    ..LIKE_C
};

const BRACKETS: &[Pair] = &[Pair::new("{", "}"), Pair::new("[", "]"), Pair::new("(", ")")];

pub static HLSL: Language = Language {
    name: "HLSL",
    endings: &["hlsl", "hlsli", "fx", "cginc", "compute"],
    tags: &["hlsl"],
    has_hash_lines: true,
    annotation: Annotation::Brackets,
    words: words! {
        Keyword: "cbuffer" "centroid" "const" "extern" "false" "globallycoherent" "groupshared" "in" "inline" "inout" "linear" "namespace" "nointerpolation" "noperspective" "out" "packoffset" "precise" "register" "row_major" "column_major" "sample" "shared" "static" "struct" "tbuffer" "technique" "true" "typedef" "uniform" "volatile";
        Value: "break" "case" "continue" "default" "discard" "do" "else" "for" "if" "return" "switch" "while";
        Kind: "bool" "bool2" "bool3" "bool4" "double" "fixed" "fixed2" "fixed3" "fixed4" "float" "float2" "float2x2" "float3" "float3x3" "float3x4" "float4" "float4x3" "float4x4" "half" "half2" "half3" "half3x3" "half4" "half4x4" "int" "int2" "int3" "int4" "min16float" "sampler" "sampler2D" "sampler3D" "samplerCUBE" "uint" "uint2" "uint3" "uint4" "void";
    },
    ..LIKE_C
};

pub static GLSL: Language = Language {
    name: "Godot shader and GLSL",
    endings: &["gdshader", "gdshaderinc", "glsl", "vert", "frag", "comp", "geom"],
    tags: &["glsl", "gdshader"],
    has_hash_lines: true,
    words: words! {
        Keyword: "attribute" "binding" "buffer" "centroid" "coherent" "const" "false" "flat" "global" "group_uniforms" "highp" "in" "inout" "instance" "invariant" "layout" "location" "lowp" "mediump" "noperspective" "out" "precise" "precision" "readonly" "render_mode" "shader_type" "smooth" "struct" "true" "uniform" "varying" "writeonly" "canvas_item" "spatial" "particles" "sky" "fog" "unshaded" "source_color" "hint_range" "hint_screen_texture" "hint_default_white" "hint_default_black" "hint_normal" "filter_linear" "filter_nearest" "repeat_enable" "repeat_disable";
        Value: "break" "case" "continue" "default" "discard" "do" "else" "for" "if" "return" "switch" "while";
        Kind: "bool" "bvec2" "bvec3" "bvec4" "double" "float" "image2D" "int" "isampler2D" "ivec2" "ivec3" "ivec4" "mat2" "mat3" "mat4" "sampler2D" "sampler2DArray" "sampler3D" "samplerCube" "uint" "usampler2D" "uvec2" "uvec3" "uvec4" "vec2" "vec3" "vec4" "void";
        Style: "ALBEDO" "ALPHA" "COLOR" "EMISSION" "FRAGCOORD" "METALLIC" "NORMAL" "ROUGHNESS" "SCREEN_UV" "TEXTURE" "TEXTURE_PIXEL_SIZE" "TIME" "UV" "VERTEX" "gl_FragColor" "gl_FragCoord" "gl_Position" "gl_VertexID";
    },
    ..LIKE_C
};

pub static SHADERLAB: Language = Language {
    name: "Unity shader",
    endings: &["shader"],
    tags: &["shaderlab"],
    has_hash_lines: true,
    annotation: Annotation::Brackets,
    words: words! {
        Keyword: "Shader" "Properties" "SubShader" "Pass" "Tags" "Category" "Fallback" "FallBack" "CustomEditor" "UsePass" "GrabPass" "Name" "LOD" "Blend" "BlendOp" "Cull" "ZWrite" "ZTest" "ZClip" "Offset" "ColorMask" "Stencil" "Ref" "ReadMask" "WriteMask" "Comp" "Fail" "ZFail" "AlphaToMask" "Conservative" "HLSLPROGRAM" "HLSLINCLUDE" "ENDHLSL" "CGPROGRAM" "CGINCLUDE" "ENDCG" "cbuffer" "const" "extern" "false" "in" "inline" "inout" "out" "register" "static" "struct" "true" "typedef" "uniform";
        Value: "break" "case" "continue" "default" "discard" "do" "else" "for" "if" "return" "switch" "while";
        Kind: "2D" "3D" "Color" "Cube" "Float" "Int" "Range" "Vector" "bool" "fixed" "fixed2" "fixed3" "fixed4" "float" "float2" "float3" "float3x3" "float4" "float4x4" "half" "half2" "half3" "half4" "int" "int2" "int3" "int4" "sampler2D" "samplerCUBE" "uint" "uint2" "uint3" "uint4" "void";
        Reference: "CBUFFER_START" "CBUFFER_END" "TEXTURE2D" "SAMPLER" "SV_POSITION" "SV_Target" "POSITION" "NORMAL" "TEXCOORD0" "TEXCOORD1";
    },
    ..LIKE_C
};

pub static MARKDOWN: Language = Language {
    name: "Markdown",
    endings: &["md", "markdown", "mdx"],
    tags: &["markdown"],
    block_comment: Some(("<!--", "-->")),
    surrounding_pairs: &[Pair::new("*", "*"), Pair::new("_", "_"), Pair::new("`", "`"), Pair::new("~", "~"), Pair::new("(", ")"), Pair::new("[", "]"), Pair::new("{", "}"), Pair::new("\"", "\""), Pair::new("'", "'")],
    closing_pairs: BRACKETS,
    scan: Scan::Markdown,
    ..Language::PLAIN
};
