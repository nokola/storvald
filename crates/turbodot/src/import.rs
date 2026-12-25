//! The import: a program's asset files, as a person edits them, turned
//! into what the program carries. One library for the build
//! (`turbodot::build::pages`, through a build script) and for Storvald,
//! which imports a project's files while it runs, for its previews.
//!
//! Needed because a file an editor writes is not what a program should
//! read when it starts: an SVG is XML with styles, units and references
//! to resolve, and reading it takes a parser and a renderer. The import
//! does that once; a program you ship turns the cargo feature `import`
//! off and carries none of it.
//!
//! Today it imports SVG (`svg_outlines`, and `svg_kept_as_picture` for an
//! SVG the settings keep as a picture), with the settings of
//! `assets.toml` (`settings`). Its errors carry an `A` code, explained in
//! `docs/asset-errors.md`, and the line of the file they are about.

pub mod settings;

use std::io::Read;

use gogo_ui::Diagnostic;
use gogo_ui::outlines::{Circle, Command, Fill, Group, LinearGradient, Outlines, Paint, PastEnds, Path, Pixels, RadialGradient, Shape, Stops, Verb};
use gogo_ui::page::Color_Straight_Srgb_4xU8_RGBA;
use usvg::tiny_skia_path::{self, PathSegment};
use usvg::{Node, Transform};

/// How much finer than the picture's own pixels a stroke's outline is
/// made: a stroke becomes a filled shape at the import, and its curves
/// stay smooth when the picture is shown up to this many times its own
/// size.
const STROKE_DETAIL: f32 = 16.0;

/// Every `A` code the import gives, with its one-line meaning. The
/// catalog (`docs/asset-errors.md`) has an entry for each: a test holds
/// the two together.
pub const CODES: &[(&str, &str)] = &[
    ("A0001", "a file the import can't read as an SVG"),
    ("A0002", "an SVG filter, which the import does not draw yet"),
    ("A0003", "text in an SVG"),
    ("A0004", "a picture inside an SVG"),
    ("A0005", "a mask in an SVG"),
    ("A0006", "a pattern in an SVG"),
    ("A0007", "a blend mode in an SVG"),
    ("A0008", "a clip shape made of shapes that overlap"),
    ("A0009", "an SVG read by a program built without the import"),
    ("A0010", "a PNG or JPEG file with no picture in it"),
    ("A0101", "an `assets.toml` that is not TOML"),
    ("A0102", "a name in `assets.toml` that is no setting"),
    ("A0103", "a setting's value it does not take"),
    ("A0104", "a `[[rule]]` or a `[file.\"…\"]` written wrong"),
    ("A0105", "a rule or a file's entry that matches no file"),
    ("A0106", "two files of `assets/` with one Rust name"),
];

/// An SVG file read into outlines: the shapes it draws, filled, with
/// every style, unit and transform worked out, in the picture's own
/// pixels.
///
/// Refuses, with the line of the element: an SVG filter, text, a picture
/// inside the SVG, a mask, a pattern, a blend mode, and a clip shape
/// made of shapes that overlap. Each would draw wrong or not at all.
///
/// Returns the outlines, or the first error: a `Diagnostic` with an `A`
/// code and the SVG's line (0 when it has none), its file not named. A
/// caller names it (`Diagnostic::in_file`).
pub fn svg_outlines(svg: &[u8]) -> Result<Outlines, Diagnostic> {
    let text: &str = std::str::from_utf8(svg).map_err(|_| Diagnostic::error("A0001", 0, "the file is not UTF-8 text, so it is not an SVG"))?;
    let document: roxmltree::Document = roxmltree::Document::parse(text).map_err(|e| Diagnostic::error("A0001", e.pos().row, format!("the file is not an SVG the import can read: {e}")))?;
    refuse_what_is_not_drawn(&document, false)?;
    let tree: usvg::Tree = usvg::Tree::from_str(text, &usvg::Options::default(), &usvg::Resolvers::default()).map_err(|e| Diagnostic::error("A0001", 0, format!("the file is not an SVG the import can read: {e}")))?;
    let lines = Lines { document: &document };
    let mut commands: Vec<Command> = Vec::new();
    group_commands(tree.root(), Transform::identity(), &lines, &mut commands)?;
    let size = tree.size();
    Ok(Outlines { size: [size.width(), size.height()], commands })
}

/// What a program carries for the picture file `file`, read from the
/// disk, with its import settings (`None`: TurboDot's defaults): an
/// SVG's outlines, or its pixels when the settings keep it as a picture.
/// `None`: the file is carried as it is (a PNG, a JPEG), once its first bytes
/// say that it is a picture. The build calls it for each picture a page names
/// (`gogo_ui::BuildOptions::import`).
///
/// Returns the bytes, or the import's error with the file's line.
pub fn import_picture(file: &std::path::Path, settings: Option<&settings::AssetSettings>) -> Option<Result<Vec<u8>, Diagnostic>> {
    let is_svg: bool = file.extension().is_some_and(|e| e.eq_ignore_ascii_case("svg"));
    if !is_svg {
        let has_picture: bool = !file.extension().is_some_and(|e| ["png", "jpg", "jpeg"].iter().any(|one| e.eq_ignore_ascii_case(one))) || starts_as_picture(file);
        return (!has_picture).then(|| Err(Diagnostic::error("A0010", 0, "no picture can be read from the file: it is empty, damaged, or another kind of file")));
    }
    let svg: Vec<u8> = match std::fs::read(file) {
        Ok(svg) => svg,
        Err(e) => return Some(Err(Diagnostic::error("A0001", 0, format!("the file can't be read: {e}")))),
    };
    Some(match settings {
        Some(s) if s.svg.value == settings::SvgAs::Picture => svg_kept_as_picture(&svg, &s.picture_scales.value).map(|picture| picture.to_bytes()),
        _ => svg_outlines_bytes(&svg),
    })
}

/// Whether the start of a PNG or JPEG file says how big its picture is. True for
/// a WebP or a BMP with the ending of another: a program can read those too.
///
/// Needed so that a damaged file fails the build with its name. In the program
/// it is an empty place on the page.
fn starts_as_picture(file: &std::path::Path) -> bool {
    // Behind a photo's own notes and its small preview (64 KB each).
    const LONGEST_START: u64 = 1 << 20;
    let mut start: Vec<u8> = Vec::new();
    let is_read: bool = std::fs::File::open(file).and_then(|file| file.take(LONGEST_START).read_to_end(&mut start)).is_ok();
    is_read && (gogo_ui::atlas::picture_size(&start).is_some() || start.starts_with(b"RIFF") || start.starts_with(b"BM"))
}

/// The Rust names of a program's `assets/` files (`assets::icons::FOLDER`
/// for `icons/folder.svg`): a module for each folder in lowercase, a
/// constant for each file in capitals, each run of other characters one
/// `_` (`Storvald - System Active GOOD.mp3` is `STORVALD_SYSTEM_ACTIVE_GOOD`).
///
/// Returns each name with its asset, or an error for two files of one
/// folder with one name (`save.png` and `save.svg`).
pub fn asset_names(assets: &settings::AssetFolder) -> Result<Vec<(String, gogo_ui::AssetName)>, Vec<Diagnostic>> {
    let mut names: Vec<(String, gogo_ui::AssetName)> = Vec::new();
    let mut files_of: std::collections::HashMap<String, &str> = std::collections::HashMap::new();
    let mut errors: Vec<Diagnostic> = Vec::new();
    for inside in assets.files() {
        let (folder, file): (&str, &str) = inside.rsplit_once('/').unwrap_or(("", inside));
        let stem: &str = file.rsplit_once('.').map_or(file, |(stem, _)| stem);
        let mut modules: Vec<String> = folder.split('/').filter(|f| !f.is_empty()).map(|f| rust_word(f, false)).collect();
        modules.push(rust_word(stem, true));
        let name: String = modules.join("::");
        if let Some(other) = files_of.insert(name.clone(), inside) {
            errors.push(Diagnostic::error("A0106", 0, format!("`{other}` and `{inside}` would both be `assets::{name}` — rename one")).in_file(&assets.root().join(inside).display().to_string()));
            continue;
        }
        let res: String = format!("res://assets/{inside}");
        let asset: gogo_ui::AssetName = match settings::kind_of(file) {
            Some(settings::AssetKind::Picture) => gogo_ui::AssetName::Picture(res),
            _ => gogo_ui::AssetName::Bytes(res),
        };
        names.push((name, asset));
    }
    if errors.is_empty() { Ok(names) } else { Err(errors) }
}

/// The Rust code of how a program's pictures load, as a build writes it
/// beside its pages: `PICTURE_LOADS` (`turbodot::PictureLoads`), with
/// each picture of `assets/` that is `loading = "lazy"` or in a
/// `load_group`, and a module `load_groups` with each group's Rust name,
/// its name in capitals (`load_groups::FOREST` for `load_group =
/// "forest"`).
///
/// Needed so code names a group in Rust: a group renamed in
/// `assets.toml` is a build error where code asks for it.
///
/// Gotcha: `loading` and `load_group` are for pictures. A sound's are
/// read, shown by `why`, and not used: a sound is read from the
/// program's file when it plays.
pub fn picture_loads_code(assets: &settings::AssetFolder) -> String {
    let mut loads: Vec<(&str, gogo_ui::prop::Loading, Option<String>)> = Vec::new();
    for inside in assets.files() {
        let file: &str = inside.rsplit_once('/').map_or(inside.as_str(), |(_, file)| file);
        if settings::kind_of(file) != Some(settings::AssetKind::Picture) {
            continue;
        }
        let settings: settings::AssetSettings = assets.settings_of(inside);
        if settings.loading.value == gogo_ui::prop::Loading::Lazy || settings.load_group.value.is_some() {
            loads.push((inside, settings.loading.value, settings.load_group.value));
        }
    }
    let mut groups: Vec<&str> = loads.iter().filter_map(|(_, _, group)| group.as_deref()).collect();
    groups.sort_unstable();
    groups.dedup();
    let mut code: String = String::from("/// How the pictures of `assets/` load, as their `assets.toml` says: each one that is `loading = \"lazy\"` or in a `load_group`, and the load groups.\npub static PICTURE_LOADS: turbodot::PictureLoads = turbodot::PictureLoads { pictures: &[");
    for (inside, loading, group) in &loads {
        let loading: &str = match loading {
            gogo_ui::prop::Loading::Lazy => "Lazy",
            gogo_ui::prop::Loading::Eager => "Eager",
        };
        let group: String = match group {
            Some(name) => format!("Some(turbodot::LoadGroup::from_index({}))", groups.iter().position(|group| group == name).unwrap_or(0)),
            None => "None".to_string(),
        };
        code.push_str(&format!("({:?}, turbodot::PictureLoad {{ loading: turbodot::gogo::prop::Loading::{loading}, load_group: {group} }}), ", format!("res://assets/{inside}")));
    }
    code.push_str("], groups: &[");
    for group in &groups {
        code.push_str(&format!("{group:?}, "));
    }
    code.push_str("] };\n\n");
    if !groups.is_empty() {
        code.push_str("/// The program's load groups by name (`assets.toml`'s `load_group = \"forest\"` is `FOREST`): what `host.assets.load_group` takes.\n#[allow(dead_code)]\npub mod load_groups {\n");
        for (index, group) in groups.iter().enumerate() {
            code.push_str(&format!("    /// `load_group = {group:?}`\n    pub const {}: turbodot::LoadGroup = turbodot::LoadGroup::from_index({index});\n", group.to_ascii_uppercase()));
        }
        code.push_str("}\n\n");
    }
    code
}

/// `word` as a Rust name: capitals for a constant, else lowercase; each
/// run of characters that are not letters or digits one `_`; a digit
/// first gets a `_` before it, and a word Rust keeps for itself an `r#`.
fn rust_word(word: &str, is_constant: bool) -> String {
    let mut out: String = String::with_capacity(word.len());
    for c in word.chars() {
        if c.is_ascii_alphanumeric() {
            out.push(if is_constant { c.to_ascii_uppercase() } else { c.to_ascii_lowercase() });
        } else if !out.ends_with('_') {
            out.push('_');
        }
    }
    let out: String = out.trim_matches('_').to_string();
    if out.is_empty() || out.starts_with(|c: char| c.is_ascii_digit()) {
        return format!("_{out}");
    }
    const KEYWORDS: &[&str] = &["as", "async", "await", "break", "const", "continue", "crate", "dyn", "else", "enum", "extern", "false", "fn", "for", "gen", "if", "impl", "in", "let", "loop", "match", "mod", "move", "mut", "pub", "ref", "return", "static", "struct", "trait", "true", "type", "unsafe", "use", "where", "while", "abstract", "become", "box", "do", "final", "macro", "override", "priv", "try", "typeof", "unsized", "virtual", "yield"];
    if KEYWORDS.contains(&out.as_str()) { format!("r#{out}") } else { out }
}

/// `svg_outlines`, as the bytes a program carries.
pub fn svg_outlines_bytes(svg: &[u8]) -> Result<Vec<u8>, Diagnostic> {
    svg_outlines(svg).map(|outlines| outlines.to_bytes())
}

/// An SVG kept as a picture (`svg = "picture"`): drawn into pixels by
/// `resvg` at each of `scales` times its own size, filters and all. Its
/// own size stays the SVG's, so a box that hugs it is as big as with
/// outlines; the text engine scales the nearest pixels to the size shown.
///
/// Refuses text and a picture inside the SVG, as outlines do: neither is
/// drawn without fonts and decoders the import does not carry.
///
/// Returns the picture, or why the SVG did not draw: a `Diagnostic` with
/// an `A` code.
pub fn svg_kept_as_picture(svg: &[u8], scales: &[f32]) -> Result<Outlines, Diagnostic> {
    let text: &str = std::str::from_utf8(svg).map_err(|_| Diagnostic::error("A0001", 0, "the file is not UTF-8 text, so it is not an SVG"))?;
    let document: roxmltree::Document = roxmltree::Document::parse(text).map_err(|e| Diagnostic::error("A0001", e.pos().row, format!("the file is not an SVG the import can read: {e}")))?;
    refuse_what_is_not_drawn(&document, true)?;
    let tree: usvg::Tree = usvg::Tree::from_str(text, &usvg::Options::default(), &usvg::Resolvers::default()).map_err(|e| Diagnostic::error("A0001", 0, format!("the file is not an SVG the import can read: {e}")))?;
    let size = tree.size();
    let mut sizes: Vec<Pixels> = Vec::with_capacity(scales.len());
    for scale in scales {
        let (w, h): (u32, u32) = ((size.width() * scale).round().max(1.0) as u32, (size.height() * scale).round().max(1.0) as u32);
        let mut pixmap = resvg::tiny_skia::Pixmap::new(w, h).ok_or_else(|| Diagnostic::error("A0001", 0, format!("the picture would be {w}x{h} pixels, too big to draw")))?;
        resvg::render(&tree, resvg::tiny_skia::Transform::from_scale(w as f32 / size.width(), h as f32 / size.height()), &mut pixmap.as_mut());
        sizes.push(Pixels { size: [w, h], rgba: pixmap.take() });
    }
    sizes.sort_by_key(|p| p.size[0]);
    Ok(Outlines { size: [size.width(), size.height()], commands: vec![Command::Pixels(sizes)] })
}

/// Finds an element's line in the SVG's text, by its `id`.
struct Lines<'a, 'input> {
    document: &'a roxmltree::Document<'input>,
}

impl Lines<'_, '_> {
    /// The line of the element whose `id` is `id`: 0 when no element
    /// has it (usvg made the element, or it has no id).
    fn of_id(&self, id: &str) -> u32 {
        if id.is_empty() {
            return 0;
        }
        self.document.descendants().find(|n| n.attribute("id") == Some(id)).map_or(0, |n| line_of(self.document, n))
    }
}

fn line_of(document: &roxmltree::Document, node: roxmltree::Node) -> u32 {
    document.text_pos_at(node.range().start).row
}

/// The value of a presentation property on `node`: its attribute, or
/// its `style=`'s declaration of the same name.
fn property<'a>(node: roxmltree::Node<'a, '_>, name: &str) -> Option<&'a str> {
    if let Some(value) = node.attribute(name) {
        return Some(value);
    }
    let style: &str = node.attribute("style")?;
    style.split(';').find_map(|declaration| {
        let (key, value) = declaration.split_once(':')?;
        (key.trim() == name).then(|| value.trim())
    })
}

/// Refuses, with its line, the first element the outlines can't hold:
/// usvg would read it, and drawing would leave it out or draw it wrong.
/// `is_picture`: the SVG is kept as a picture, drawn by resvg, which
/// draws all but text and pictures inside it.
fn refuse_what_is_not_drawn(document: &roxmltree::Document, is_picture: bool) -> Result<(), Diagnostic> {
    for node in document.descendants().filter(|n| n.is_element()) {
        let line: u32 = line_of(document, node);
        let tag: &str = node.tag_name().name();
        match tag {
            "text" => return Err(Diagnostic::error("A0003", line, "`<text>`: an SVG's text is not drawn — turn the text into outlines in your editor (in Inkscape, Path > Object to Path; in Figma, Outline stroke and Flatten)")),
            "image" => return Err(Diagnostic::error("A0004", line, "`<image>`: a picture inside an SVG is not drawn — show it with an `Image` of its own")),
            "foreignObject" => return Err(Diagnostic::error("A0004", line, "`<foreignObject>`: what an SVG holds that is not SVG is not drawn")),
            _ => {}
        }
        if is_picture {
            continue;
        }
        if property(node, "filter").is_some_and(|v| v != "none") {
            return Err(Diagnostic::error("A0002", line, format!("`filter` on `<{tag}>`: SVG filters (a blur, a shadow) are not drawn yet — remove it, or keep this SVG as a picture (`svg = \"picture\"` in `assets.toml`)")));
        }
        if property(node, "mask").is_some_and(|v| v != "none") {
            return Err(Diagnostic::error("A0005", line, format!("`mask` on `<{tag}>`: a mask is not drawn — use a `clip-path`, or keep this SVG as a picture (`svg = \"picture\"` in `assets.toml`)")));
        }
        if property(node, "mix-blend-mode").is_some_and(|v| v != "normal") {
            return Err(Diagnostic::error("A0007", line, format!("`mix-blend-mode` on `<{tag}>`: a blend mode is not drawn — keep this SVG as a picture (`svg = \"picture\"` in `assets.toml`)")));
        }
    }
    Ok(())
}

/// The commands that draw `group` and what it holds. `transform`: from
/// the group's parent to the picture's pixels.
fn group_commands(group: &usvg::Group, transform: Transform, lines: &Lines, out: &mut Vec<Command>) -> Result<(), Diagnostic> {
    let transform: Transform = transform.pre_concat(group.transform());
    if !group.filters().is_empty() {
        return Err(Diagnostic::error("A0002", lines.of_id(group.id()), "an SVG filter is not drawn yet"));
    }
    if group.mask().is_some() {
        return Err(Diagnostic::error("A0005", lines.of_id(group.id()), "a mask is not drawn"));
    }
    if group.blend_mode() != usvg::BlendMode::Normal {
        return Err(Diagnostic::error("A0007", lines.of_id(group.id()), "a blend mode is not drawn"));
    }
    // A group is drawn on its own, then shown through its opacity and
    // clip, only when it has either: otherwise its shapes are drawn
    // straight onto the picture, which is the same and costs nothing.
    let opacity: f32 = group.opacity().get();
    let mut ends: usize = 0;
    if let Some(clip) = group.clip_path() {
        // A clip shape can be clipped itself: each is a group of its own,
        // and the picture shows inside both.
        let mut next: Option<&usvg::ClipPath> = Some(clip);
        while let Some(clip) = next {
            let shape: Shape = clip_shape(clip, transform, lines)?;
            out.push(Command::Group(Group { opacity: 1.0, clip: Some(shape) }));
            ends += 1;
            next = clip.clip_path();
        }
    }
    if opacity < 1.0 {
        out.push(Command::Group(Group { opacity, clip: None }));
        ends += 1;
    }
    for node in group.children() {
        match node {
            Node::Group(g) => group_commands(g, transform, lines, out)?,
            Node::Path(path) => path_commands(path, transform, lines, out)?,
            Node::Image(image) => return Err(Diagnostic::error("A0004", lines.of_id(image.id()), "a picture inside an SVG is not drawn")),
            Node::Text(text) => return Err(Diagnostic::error("A0003", lines.of_id(text.id()), "an SVG's text is not drawn — turn it into outlines in your editor")),
        }
    }
    out.extend(std::iter::repeat_n(Command::End, ends));
    Ok(())
}

/// The commands that draw one path: its fill and its stroke, in the
/// order its `paint-order` says, the stroke as the shape it covers.
fn path_commands(path: &usvg::Path, transform: Transform, lines: &Lines, out: &mut Vec<Command>) -> Result<(), Diagnostic> {
    if !path.is_visible() {
        return Ok(());
    }
    let crisp: bool = !path.rendering_mode().use_shape_antialiasing();
    let line = || lines.of_id(path.id());
    let fill = |out: &mut Vec<Command>| -> Result<(), Diagnostic> {
        let Some(fill) = path.fill() else { return Ok(()) };
        let bounds = path.data().bounds();
        // As resvg: a fill with no area draws nothing.
        if bounds.width() == 0.0 || bounds.height() == 0.0 {
            return Ok(());
        }
        let paint: Paint = paint(fill.paint(), fill.opacity().get(), transform, line)?;
        let shape = Shape { path: outline_path(path.data(), transform), even_odd: fill.rule() == usvg::FillRule::EvenOdd, crisp };
        out.push(Command::Fill(Fill { shape, paint }));
        Ok(())
    };
    let stroke = |out: &mut Vec<Command>| -> Result<(), Diagnostic> {
        let Some(stroke) = path.stroke() else { return Ok(()) };
        let paint: Paint = paint(stroke.paint(), stroke.opacity().get(), transform, line)?;
        let mut how: tiny_skia_path::Stroke = stroke.to_tiny_skia();
        let detail: f32 = tiny_skia_path::PathStroker::compute_resolution_scale(&transform) * STROKE_DETAIL;
        let dashed: Option<tiny_skia_path::Path> = match how.dash.take() {
            Some(dash) => path.data().dash(&dash, detail),
            None => None,
        };
        let data: &tiny_skia_path::Path = dashed.as_ref().unwrap_or(path.data());
        let Some(covered) = data.stroke(&how, detail) else { return Ok(()) };
        out.push(Command::Fill(Fill { shape: Shape { path: outline_path(&covered, transform), even_odd: false, crisp }, paint }));
        Ok(())
    };
    if path.paint_order() == usvg::PaintOrder::FillAndStroke {
        fill(out)?;
        stroke(out)
    } else {
        stroke(out)?;
        fill(out)
    }
}

/// A clip shape: what `clip` holds, as one shape in the picture's
/// pixels. `transform`: the clipped group's, to the picture's pixels.
fn clip_shape(clip: &usvg::ClipPath, transform: Transform, lines: &Lines) -> Result<Shape, Diagnostic> {
    let transform: Transform = transform.pre_concat(clip.transform());
    let mut parts: Vec<(Path, bool, tiny_skia_path::Rect)> = Vec::new();
    clip_parts(clip.root(), transform, clip, lines, &mut parts)?;
    // The parts of a clip add up. Drawn as one path, two that overlap
    // could take each other out where they cross; apart they can't.
    for (i, a) in parts.iter().enumerate() {
        for b in &parts[i + 1..] {
            if a.2.intersect(&b.2).is_some() {
                return Err(Diagnostic::error("A0008", lines.of_id(clip.id()), "a `clipPath` of shapes that overlap — join them into one path in your editor"));
            }
        }
    }
    let even_odd: bool = parts.first().is_some_and(|p| p.1);
    if parts.iter().any(|p| p.1 != even_odd) && parts.len() > 1 {
        return Err(Diagnostic::error("A0008", lines.of_id(clip.id()), "a `clipPath` whose shapes have different `clip-rule`s — give them one"));
    }
    let mut path: Path = Path::default();
    for (part, _, _) in parts {
        path.verbs.extend(part.verbs);
        path.points.extend(part.points);
    }
    Ok(Shape { path, even_odd, crisp: false })
}

fn clip_parts(group: &usvg::Group, transform: Transform, clip: &usvg::ClipPath, lines: &Lines, parts: &mut Vec<(Path, bool, tiny_skia_path::Rect)>) -> Result<(), Diagnostic> {
    for node in group.children() {
        match node {
            Node::Path(path) => {
                let Some(fill) = path.fill() else { continue };
                if !path.is_visible() {
                    continue;
                }
                let outline: Path = outline_path(path.data(), transform);
                let Some(bounds) = path.data().clone().transform(transform).map(|p| p.bounds()) else { continue };
                parts.push((outline, fill.rule() == usvg::FillRule::EvenOdd, bounds));
            }
            Node::Group(g) => {
                if g.clip_path().is_some() {
                    return Err(Diagnostic::error("A0008", lines.of_id(clip.id()), "a `clipPath` with a clipped shape inside — join its shapes into one path in your editor"));
                }
                clip_parts(g, transform.pre_concat(g.transform()), clip, lines, parts)?;
            }
            Node::Text(_) => return Err(Diagnostic::error("A0003", lines.of_id(clip.id()), "text in a `clipPath` is not drawn")),
            Node::Image(_) => return Err(Diagnostic::error("A0004", lines.of_id(clip.id()), "a picture in a `clipPath` is not drawn")),
        }
    }
    Ok(())
}

/// A tiny-skia path in the picture's pixels.
fn outline_path(data: &tiny_skia_path::Path, transform: Transform) -> Path {
    let mut out: Path = Path { verbs: Vec::with_capacity(data.len()), points: Vec::with_capacity(data.points().len()) };
    let mut point = |p: tiny_skia_path::Point| {
        let mut p = p;
        transform.map_point(&mut p);
        out.points.push([p.x, p.y]);
    };
    let mut verbs: Vec<Verb> = Vec::with_capacity(data.len());
    for segment in data.segments() {
        match segment {
            PathSegment::MoveTo(p) => {
                verbs.push(Verb::Move);
                point(p);
            }
            PathSegment::LineTo(p) => {
                verbs.push(Verb::Line);
                point(p);
            }
            PathSegment::QuadTo(c, p) => {
                verbs.push(Verb::Quad);
                point(c);
                point(p);
            }
            PathSegment::CubicTo(c1, c2, p) => {
                verbs.push(Verb::Cubic);
                point(c1);
                point(c2);
                point(p);
            }
            PathSegment::Close => verbs.push(Verb::Close),
        }
    }
    out.verbs = verbs;
    out
}

fn color(c: usvg::Color, alpha: f32) -> Color_Straight_Srgb_4xU8_RGBA {
    Color_Straight_Srgb_4xU8_RGBA([c.red, c.green, c.blue, (alpha.clamp(0.0, 1.0) * 255.0).round() as u8])
}

/// A usvg paint as outlines' paint, `opacity` (the fill's or the
/// stroke's) in its colors. `transform`: the path's, to the picture's
/// pixels.
fn paint(paint: &usvg::Paint, opacity: f32, transform: Transform, line: impl Fn() -> u32) -> Result<Paint, Diagnostic> {
    match paint {
        usvg::Paint::Color(c) => Ok(Paint::Solid(color(*c, opacity))),
        usvg::Paint::LinearGradient(g) => Ok(Paint::Linear(LinearGradient { start: [g.x1(), g.y1()], end: [g.x2(), g.y2()], stops: stops(g, opacity, transform) })),
        usvg::Paint::RadialGradient(g) => Ok(Paint::Radial(RadialGradient { focal: Circle { center: [g.fx(), g.fy()], radius: g.fr().get() }, outer: Circle { center: [g.cx(), g.cy()], radius: g.r().get() }, stops: stops(g, opacity, transform) })),
        usvg::Paint::Pattern(_) => Err(Diagnostic::error("A0006", line(), "a pattern paint is not drawn — keep this SVG as a picture (`svg = \"picture\"` in `assets.toml`)")),
    }
}

fn stops(gradient: &usvg::BaseGradient, opacity: f32, transform: Transform) -> Stops {
    let t: Transform = transform.pre_concat(gradient.transform());
    let past_ends: PastEnds = match gradient.spread_method() {
        usvg::SpreadMethod::Pad => PastEnds::Pad,
        usvg::SpreadMethod::Reflect => PastEnds::Reflect,
        usvg::SpreadMethod::Repeat => PastEnds::Repeat,
    };
    let stops = gradient.stops().iter().map(|s| (s.offset().get(), color(s.color(), s.opacity().get() * opacity))).collect();
    Stops { transform: [t.sx, t.ky, t.kx, t.sy, t.tx, t.ty], past_ends, stops }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_square_becomes_one_fill_in_its_own_pixels() {
        let outlines = svg_outlines(br##"<svg xmlns="http://www.w3.org/2000/svg" width="32" height="16" viewBox="0 0 16 8"><rect x="1" y="1" width="2" height="2" fill="#ff0000"/></svg>"##).expect("reads");
        assert_eq!(outlines.size, [32.0, 16.0]);
        let [Command::Fill(fill)] = outlines.commands.as_slice() else { panic!("one fill: {:?}", outlines.commands) };
        assert_eq!(fill.paint, Paint::Solid(Color_Straight_Srgb_4xU8_RGBA([255, 0, 0, 255])));
        // The view box is half the size: every point doubled.
        assert!(fill.shape.path.points.contains(&[2.0, 2.0]) && fill.shape.path.points.contains(&[6.0, 6.0]), "{:?}", fill.shape.path.points);
    }

    #[test]
    fn a_stroke_becomes_a_filled_shape() {
        let outlines = svg_outlines(br##"<svg xmlns="http://www.w3.org/2000/svg" width="16" height="16"><path d="M2 8H14" stroke="#000" stroke-width="2" fill="none"/></svg>"##).expect("reads");
        let [Command::Fill(fill)] = outlines.commands.as_slice() else { panic!("one fill: {:?}", outlines.commands) };
        assert!(!fill.shape.even_odd);
        let ys: Vec<f32> = fill.shape.path.points.iter().map(|p| p[1]).collect();
        assert!(ys.iter().any(|y| (*y - 7.0).abs() < 0.01) && ys.iter().any(|y| (*y - 9.0).abs() < 0.01), "covers 7 to 9: {ys:?}");
    }

    #[test]
    fn what_is_not_drawn_is_refused_with_its_line() {
        let cases: [(&[u8], &str, u32); 5] = [
            (b"<svg xmlns=\"http://www.w3.org/2000/svg\" width=\"8\" height=\"8\">\n<text>Hi</text></svg>", "A0003", 2),
            (b"<svg xmlns=\"http://www.w3.org/2000/svg\" width=\"8\" height=\"8\">\n<defs><filter id=\"f\"><feGaussianBlur stdDeviation=\"1\"/></filter></defs>\n<rect width=\"4\" height=\"4\" filter=\"url(#f)\"/></svg>", "A0002", 3),
            (b"<svg xmlns=\"http://www.w3.org/2000/svg\" width=\"8\" height=\"8\">\n\n<g style=\"mix-blend-mode:multiply\"><rect width=\"4\" height=\"4\"/></g></svg>", "A0007", 3),
            (b"<svg xmlns=\"http://www.w3.org/2000/svg\" width=\"8\" height=\"8\"><image width=\"4\" height=\"4\" href=\"a.png\"/></svg>", "A0004", 1),
            (b"not an svg", "A0001", 1),
        ];
        for (svg, code, line) in cases {
            let e = svg_outlines(svg).expect_err("refused");
            assert_eq!((e.code.as_str(), e.line), (code, line), "{}", e.message);
        }
    }

    #[test]
    fn a_picture_file_with_no_picture_is_refused() {
        let folder: std::path::PathBuf = std::env::temp_dir().join(format!("turbodot_no_picture_{}", std::process::id()));
        std::fs::create_dir_all(&folder).expect("made");
        let picture: Vec<u8> = std::fs::read(concat!(env!("CARGO_MANIFEST_DIR"), "/tests/live_page/moon.png")).expect("there");
        let cases: [(&str, &[u8], Option<&str>); 6] = [("whole.png", &picture, None), ("Empty.PNG", b"", Some("A0010")), ("cut.png", &picture[..20], Some("A0010")), ("words.jpg", b"not a picture", Some("A0010")), ("other.png", b"RIFF\0\0\0\0WEBP", None), ("sound.wav", b"", None)];
        for (name, bytes, code) in cases {
            std::fs::write(folder.join(name), bytes).expect("written");
            let refused: Option<Diagnostic> = import_picture(&folder.join(name), None).map(|imported| imported.expect_err("a PNG is carried as it is"));
            assert_eq!(refused.map(|e| e.code).as_deref(), code, "{name}");
        }
        std::fs::remove_dir_all(&folder).expect("nobody reads it");
    }

    #[test]
    fn each_file_gets_a_rust_name() {
        assert_eq!(rust_word("Storvald - System Active GOOD", true), "STORVALD_SYSTEM_ACTIVE_GOOD");
        assert_eq!(rust_word("folder-open", true), "FOLDER_OPEN");
        assert_eq!(rust_word("Level 2", false), "level_2");
        assert_eq!(rust_word("2d", false), "_2d");
        assert_eq!(rust_word("type", false), "r#type");
    }

    /// Two files of one folder whose names differ by their ending alone
    /// would have one Rust name: an error that names both.
    #[test]
    fn two_files_with_one_rust_name_are_an_error() {
        let root: std::path::PathBuf = std::env::temp_dir().join(format!("turbodot_asset_names_{}", std::process::id())).join("assets");
        let _ = std::fs::remove_dir_all(&root);
        for name in ["assets.toml", "icons/save.png", "icons/save.svg", "icons/open.svg"] {
            let path: std::path::PathBuf = root.join(name);
            std::fs::create_dir_all(path.parent().expect("in a folder")).expect("made");
            std::fs::write(path, "").expect("written");
        }
        let assets: settings::AssetFolder = settings::AssetFolder::read(&root).expect("reads");
        let errors: Vec<Diagnostic> = asset_names(&assets).expect_err("one name for two files");
        let _ = std::fs::remove_dir_all(root.parent().expect("a folder of this test"));
        assert_eq!(errors.len(), 1);
        assert_eq!(errors[0].code, "A0106");
        assert!(errors[0].message.contains("`icons/save.png` and `icons/save.svg` would both be `assets::icons::SAVE`"), "{}", errors[0].message);
    }

    /// A picture of `assets/` that is `loading = "lazy"` or in a
    /// `load_group` is in the build's `PICTURE_LOADS`, with both, and each
    /// group gets a Rust name; a sound's settings are left out.
    #[test]
    fn the_build_names_each_load_group_and_each_picture_that_loads_late() {
        let root: std::path::PathBuf = std::env::temp_dir().join(format!("turbodot_picture_loads_{}", std::process::id())).join("assets");
        let _ = std::fs::remove_dir_all(&root);
        for (name, text) in [
            ("assets.toml", "[[rule]]\nfiles = \"sky.png\"\nloading = \"lazy\"\n"),
            ("sky.png", ""),
            ("icon.svg", ""),
            ("levels/cave/assets.toml", "load_group = \"cave\"\nloading = \"lazy\"\n"),
            ("levels/cave/rock.png", ""),
            ("levels/forest/assets.toml", "load_group = \"forest\"\n"),
            ("levels/forest/tree.png", ""),
            ("levels/forest/wind.ogg", ""),
        ] {
            let path: std::path::PathBuf = root.join(name);
            std::fs::create_dir_all(path.parent().expect("in a folder")).expect("made");
            std::fs::write(path, text).expect("written");
        }
        let assets: settings::AssetFolder = settings::AssetFolder::read(&root).expect("reads");
        let code: String = picture_loads_code(&assets);
        let _ = std::fs::remove_dir_all(root.parent().expect("a folder of this test"));
        assert!(code.contains(r#"pictures: &[("res://assets/levels/cave/rock.png", turbodot::PictureLoad { loading: turbodot::gogo::prop::Loading::Lazy, load_group: Some(turbodot::LoadGroup::from_index(0)) }), ("res://assets/levels/forest/tree.png", turbodot::PictureLoad { loading: turbodot::gogo::prop::Loading::Eager, load_group: Some(turbodot::LoadGroup::from_index(1)) }), ("res://assets/sky.png", turbodot::PictureLoad { loading: turbodot::gogo::prop::Loading::Lazy, load_group: None }), ], groups: &["cave", "forest", ] }"#), "{code}");
        assert!(code.contains("pub const CAVE: turbodot::LoadGroup = turbodot::LoadGroup::from_index(0);") && code.contains("pub const FOREST: turbodot::LoadGroup = turbodot::LoadGroup::from_index(1);"), "{code}");
        assert!(!code.contains("wind") && !code.contains("icon.svg"), "a sound's settings are not used, and an eager picture in no group needs no line: {code}");
    }

    #[test]
    fn a_clipped_see_through_group_is_two_groups() {
        let outlines = svg_outlines(br##"<svg xmlns="http://www.w3.org/2000/svg" width="16" height="16"><defs><clipPath id="c"><circle cx="8" cy="8" r="6"/></clipPath></defs><g clip-path="url(#c)" opacity="0.5"><rect width="16" height="16" fill="blue"/></g></svg>"##).expect("reads");
        let kinds: Vec<&str> = outlines.commands.iter().map(|c| match c {
            Command::Group(g) if g.clip.is_some() => "clip",
            Command::Group(_) => "opacity",
            Command::Fill(_) => "fill",
            Command::End => "end",
            Command::Pixels(_) => "pixels",
        }).collect();
        assert_eq!(kinds, ["clip", "opacity", "fill", "end", "end"]);
    }
}
