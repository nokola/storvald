//! What a block of gogo code draws: its page with its pictures, or its mistakes
//! in words.

use std::path::{Path, PathBuf};
use std::sync::{Arc, OnceLock};

use turbodot::gogo::compile::WidgetInfo;
use turbodot::gogo::example::ExampleFile;
use turbodot::gogo::text_template::TemplateOf;
use turbodot::gogo::{Color_Straight_Srgb_4xU8_RGBA, CompileOptions, Compiled, Diagnostic, Epx, Kind, NO_STR, NodeId, Page, PropKey, RectEpx, Severity, compile_with, has_errors};
use turbodot::pages::PageUi;
use turbodot::{FileOnlyPage, MarkLook, PageWithFiles};

use crate::gogo_docs::file_of_docs;
use crate::message_text::markdown_from_message;
use crate::page_commands::pages_in;
use crate::preview_page::compiled::{NOTHING_TO_SHOW, Preview, compile_file, compile_or_crash, declares, widgets_page};
use crate::project_files::key_of;
use crate::typed_gogo::Texts;

/// The name of the file a block of code is compiled as.
const EXAMPLE: &str = "example.gogo";

/// What a block of gogo code draws. Neither: it has nothing to see, as `$values`
/// and styles alone.
#[derive(Default)]
pub(super) struct Drawn {
    pub page: Option<PageWithFiles>,
    /// Its mistakes, as Markdown; beside a page, what the compiler warns of.
    pub says: String,
}

/// What `code`, an example of gogo's docs, draws.
///
/// One that does not build by itself is tried with the values of the docs' theme
/// (`docs/examples/styles/theme.gogo`), then with all of that theme: its page
/// says `$ink` and `.Title` with no word on where they are from. The docs' tests
/// try the same.
///
/// `info` is what the docs say after the `gogo` over it: `error=G7003` for an
/// example that is wrong on purpose. One that is so only as a file, with no page
/// made for it, shows that.
///
/// A picture that an example names is one of two that stand in for all.
pub(super) fn of_docs(code: &str, info: &str) -> Drawn {
    let example: ExampleFile = ExampleFile::of(code);
    let (mut file, mut compiled): (ExampleFile, Compiled) = compile_shown(&example);
    if has_errors(&compiled.diags) && !example.uses_files() {
        let theme: &str = file_of_docs(THEME).unwrap_or_default();
        let values: String = theme.lines().filter(|line| line.starts_with('$')).map(|line| format!("{line}\n")).collect();
        for first in [values, format!("uses \"{THEME}\"\n")] {
            let (with_theme, tried): (ExampleFile, Compiled) = compile_shown(&example.clone().with_first_lines(&first));
            if errors_of(&tried).count() < errors_of(&compiled).count() {
                (file, compiled) = (with_theme, tried);
            }
            if !has_errors(&compiled.diags) {
                break;
            }
        }
    }
    if let Some(wrong) = info.strip_prefix("error=")
        && !errors_of(&compiled).any(|error| error.code == wrong)
    {
        file = ExampleFile::as_written(code);
        compiled = compile_with(&file.text, &load_of_docs, CompileOptions::default());
    }
    if has_errors(&compiled.diags) {
        return Drawn { page: None, says: as_markdown(errors_of(&compiled), &file) };
    }
    let says: String = as_markdown(compiled.diags.iter(), &file);
    if compiled.page.nodes.is_empty() {
        let own: Vec<&WidgetInfo> = compiled.widgets.iter().filter(|widget| declares(&file.text, &widget.name)).collect();
        if own.is_empty() {
            return Drawn { page: None, says };
        }
        let (shown, _) = widgets_page(EXAMPLE, &own);
        let load = |name: &str| if name == EXAMPLE { Some(file.text.clone()) } else { load_of_docs(name) };
        compiled = compile_with(&shown, &load, CompileOptions { shows_widgets: true, ..CompileOptions::default() });
        // One that cannot show alone: the page that places it does.
        if has_errors(&compiled.diags) {
            return Drawn { page: None, says };
        }
    }
    Drawn { page: Some(PageWithFiles::read_with(compiled, stand_in)), says }
}

/// Compiles `file`, its boxes one under another where they build so, and as they
/// are where not. Returns the file that was compiled, too.
fn compile_shown(file: &ExampleFile) -> (ExampleFile, Compiled) {
    let in_column: Option<(ExampleFile, Compiled)> = file.in_column().map(|shown| {
        let compiled: Compiled = compile_with(&shown.text, &load_of_docs, CompileOptions::default());
        (shown, compiled)
    });
    in_column.filter(|(_, compiled)| compiled.diags.is_empty()).unwrap_or_else(|| (file.clone(), compile_with(&file.text, &load_of_docs, CompileOptions::default())))
}

fn load_of_docs(name: &str) -> Option<String> {
    file_of_docs(name).map(str::to_string)
}

/// How a box shows that code fills, a `Surface` or a `ChildPage`: its place, in
/// Storvald's blue.
const FILLED_BY_CODE: MarkLook = MarkLook { line: Color_Straight_Srgb_4xU8_RGBA([0x4D, 0x8D, 0xFF, 0x80]), thickness: Epx(1.0), tint: Color_Straight_Srgb_4xU8_RGBA([0x4D, 0x8D, 0xFF, 0x1F]) };

/// How many made-up rows each `repeat` of a page shows.
const SAMPLE_ROWS: usize = 3;

/// `page`, as it shows with no code of its own: made-up rows in its lists, and
/// the place of each box that code fills. gogo's named colors are the dark ones:
/// `panel` is white in the light, and words with no color are white in both.
pub(super) fn shown(page: PageWithFiles) -> FileOnlyPage {
    let marks: Vec<(NodeId, MarkLook)> = [Kind::Surface, Kind::ChildPage].into_iter().flat_map(|kind| nodes_of(page.page(), kind)).map(|node| (node, FILLED_BY_CODE)).collect();
    FileOnlyPage::with_files(page).with_accent(None).with_sample_rows(SAMPLE_ROWS).with_marks(marks).with_theme_variant("dark")
}

/// Whether the page in `ui` has anything to see where it is laid out.
///
/// Needed for an example whose code shows its boxes later, or that leaves out
/// what is in them: an empty plate beside it says nothing.
///
/// Gotcha: a box that is see-through, as one that an animation fades in, counts.
pub(super) fn shows_something(ui: &PageUi) -> bool {
    let (Some(layout), look) = (ui.layout(), ui.runtime.resolved()) else { return false };
    let page: RectEpx = layout.rect(NodeId::new(0));
    (0..ui.page.nodes.len()).map(NodeId::from_index).any(|node| {
        let rect: RectEpx = layout.rect(node).intersect(&page);
        let is_seen = || rect.w > Epx::ZERO && rect.h > Epx::ZERO && !look.hidden(&ui.page, node);
        let has_plate = || [PropKey::Background, PropKey::BorderThickness, PropKey::OutlineThickness].into_iter().any(|key| look.prop(&ui.page, node, key).is_some());
        is_seen() && (!is_plain(ui.page.nodes[node.index()].kind) || has_plate())
    })
}

/// Whether a box of this kind draws nothing but the plate its line says.
fn is_plain(kind: Kind) -> bool {
    matches!(kind, Kind::View | Kind::Layers | Kind::Panel | Kind::Row | Kind::Column | Kind::Flow | Kind::Tiles | Kind::Grid | Kind::GridRow | Kind::Scroll | Kind::List | Kind::ListItem | Kind::Tree | Kind::TreeItem | Kind::Tabs | Kind::Tab | Kind::Choice | Kind::Repeat | Kind::Custom | Kind::Slot | Kind::Empty | Kind::Seat | Kind::Popup | Kind::Menu | Kind::Toolbar)
}

fn nodes_of(page: &Page, kind: Kind) -> impl Iterator<Item = NodeId> {
    (0..page.nodes.len()).map(NodeId::from_index).filter(move |node| page.nodes[node.index()].kind == kind)
}

/// Writes a made-up text into each Document of a page that shows with no code of
/// its own (`shown`): one with no text, whose text code gives it.
pub(super) fn write_samples(ui: &mut PageUi) {
    for document in nodes_of(&ui.page, Kind::Document).collect::<Vec<NodeId>>() {
        if ui.source_of(document).is_none_or(str::is_empty) && ui.text_of(document).is_none_or(str::is_empty) {
            ui.set_markdown(document, &sample_text(&ui.page, document));
        }
    }
}

/// A text with something for each `template` of `document`, and a little of all
/// else for one with none.
fn sample_text(page: &Page, document: NodeId) -> String {
    let templates: Vec<(TemplateOf, &str)> = page.text_templates.iter().filter(|template| template.document == document).map(|template| (template.of, if template.for_type == NO_STR { "" } else { page.str(template.for_type) })).collect();
    if templates.is_empty() {
        return "# A title\n\nWords, **bold** ones, `code` and [a link](https://example.com).\n\n- [x] Done\n- [ ] To do".to_string();
    }
    let texts: Vec<String> = templates
        .iter()
        .map(|(of, name)| match of {
            TemplateOf::CodeBlock => format!("```{name}\n{}\n```", if *name == "gogo" { "Label hello text=\"Hello\"" } else { "cargo test" }),
            TemplateOf::Bullet if name.is_empty() => "- An item".to_string(),
            TemplateOf::Bullet => format!("- [{name}] An item, `{name}`"),
        })
        .collect();
    texts.join("\n\n")
}

/// The theme of gogo's docs, among `file_of_docs`.
const THEME: &str = "styles/theme.gogo";

fn errors_of(compiled: &Compiled) -> impl Iterator<Item = &Diagnostic> {
    compiled.diags.iter().filter(|said| said.severity == Severity::Error)
}

/// A picture that stands in for `name`, one an example of the docs names: an icon
/// for an `.svg`, a landscape for a photo. No file stands in for a font: the
/// program's own shows.
fn stand_in(name: &str) -> (PathBuf, Option<Vec<u8>>) {
    let ending: &str = name.rsplit_once('.').map_or("", |(_, ending)| ending);
    match ending {
        "svg" => (PathBuf::from("icon.svg"), Some(include_bytes!("../../assets/docs/icon.svg").to_vec())),
        "png" | "jpg" | "jpeg" | "webp" => (PathBuf::from("photo.svg"), Some(include_bytes!("../../assets/docs/photo.svg").to_vec())),
        _ => (PathBuf::from(name), None),
    }
}

/// What `code`, in a text about the project in `folder`, draws. The files it
/// `uses` and its pictures are the project's. `near`: the folder in the project
/// where such a file is looked for first, and then in those over it.
///
/// Code that says `$ink` or `.Title` with no word on where they are from, as most
/// do in a README, is tried with the project's file that has them.
///
/// `typed`: what the files say that are typed in, in place of the disk's.
///
/// WARNING: reads the disk: call it on a thread.
pub(super) fn of_project(code: &str, folder: &Path, near: &str, mut typed: Texts, pages: &ProjectPages) -> Drawn {
    let mut file: ExampleFile = ExampleFile::of(code);
    let mut draw_in = |place: &str, file: &ExampleFile| -> Preview {
        let path: String = if place.is_empty() { EXAMPLE.to_string() } else { format!("{place}/{EXAMPLE}") };
        let mut draw = |file: &ExampleFile| -> Preview {
            typed.insert(folder.join(&path), Arc::from(file.text.as_str()));
            compile_or_crash(|| compile_file(folder, &path, &typed, false))
        };
        // Its boxes one under another, where they build so.
        let in_column: Option<Preview> = file.in_column().map(|shown| draw(&shown)).filter(|preview| preview.page.is_some());
        in_column.unwrap_or_else(|| draw(file))
    };
    let place: Option<String> = first_used(&file.text).and_then(|used| pages.folder_with(folder, near, used));
    let mut preview: Preview = draw_in(place.as_deref().unwrap_or(near), &file);
    if !file.uses_files()
        && let Some((place, look)) = pages.look_with(folder, near, &names_missed(&preview.errors))
    {
        let with_look: ExampleFile = file.clone().with_first_lines(&format!("uses \"{look}\"\n"));
        let tried: Preview = draw_in(place, &with_look);
        if tried.errors.len() < preview.errors.len() {
            (file, preview) = (with_look, tried);
        }
    }
    let Preview { page, problem, errors, .. } = preview;
    let says: String = match problem {
        _ if !errors.is_empty() => as_markdown(errors.iter(), &file),
        // Nothing to see: who asked says so.
        Some(problem) if problem != NOTHING_TO_SHOW => markdown_from_message(&problem),
        _ => String::new(),
    };
    Drawn { page, says }
}

/// The first file that `text`, a `.gogo` file, `uses`.
fn first_used(text: &str) -> Option<&str> {
    text.lines().find_map(|line| line.trim_start().strip_prefix("uses \"")?.split('"').next())
}

/// The `$values` and `.Styles` that code names and nothing says, by the
/// compiler's `errors`.
fn names_missed(errors: &[Diagnostic]) -> Vec<&str> {
    errors.iter().filter(|error| matches!(error.code.as_str(), "G6001" | "G5002")).filter_map(|error| error.message.split('`').nth(1)).collect()
}

/// The `.gogo` files of a project, read once a block of code asks: on its thread.
///
/// Needed in one place for the blocks of a text: it walks the project's folders.
#[derive(Default)]
pub(super) struct ProjectPages(OnceLock<Vec<ProjectPage>>);

struct ProjectPage {
    /// The folder it is in, from the project's.
    folder: String,
    name: String,
    /// The `$values` and `.Styles` that it gives a file that `uses` it; none for a
    /// page, which no file uses.
    gives: Vec<String>,
}

impl ProjectPages {
    fn all(&self, folder: &Path) -> &[ProjectPage] {
        self.0.get_or_init(|| {
            let read = |page: &PathBuf| -> Option<ProjectPage> {
                let key: String = key_of(folder, page)?;
                let (place, name): (&str, &str) = key.rsplit_once('/').unwrap_or(("", &key));
                Some(ProjectPage { folder: place.to_string(), name: name.to_string(), gives: names_given(&std::fs::read_to_string(page).unwrap_or_default()) })
            };
            pages_in(folder).iter().filter_map(read).collect()
        })
    }

    /// The folder in the project in `folder` from which `used` is found, when none
    /// from `near` up has it: `crates/app/ui` for `look.gogo` there.
    ///
    /// Needed for code in a chat, which says `uses "look.gogo"` and not where its
    /// page would lie.
    fn folder_with(&self, folder: &Path, near: &str, used: &str) -> Option<String> {
        let mut at: Option<&str> = Some(near);
        while let Some(place) = at {
            if folder.join(place).join(used).is_file() {
                return None;
            }
            at = place.rsplit_once('/').map(|(over, _)| over).or((!place.is_empty()).then_some(""));
        }
        self.all(folder).iter().find_map(|page| {
            let path: String = format!("{}/{}", page.folder, page.name);
            Some(path.strip_suffix(used)?.strip_suffix('/')?.trim_start_matches('/').to_string())
        })
    }

    /// The file of the project in `folder` that gives the most of `missed`, its
    /// folder and its name: of two alike the one nearer to `near`. `None` when no
    /// file has any.
    fn look_with(&self, folder: &Path, near: &str, missed: &[&str]) -> Option<(&str, &str)> {
        if missed.is_empty() {
            return None;
        }
        let shared = |page: &ProjectPage| page.folder.split('/').zip(near.split('/')).take_while(|(a, b)| a == b).count();
        let has = |page: &ProjectPage| missed.iter().filter(|name| page.gives.iter().any(|given| given == **name)).count();
        let best: &ProjectPage = self.all(folder).iter().rev().max_by_key(|page| (has(page), shared(page)))?;
        (has(best) > 0).then_some((best.folder.as_str(), best.name.as_str()))
    }
}

/// The `$values` and `.Styles` that `text`, a `.gogo` file, has at its top level;
/// none for a page.
fn names_given(text: &str) -> Vec<String> {
    let is_page = |line: &str| line.starts_with("View ") || line.starts_with("page ");
    if text.lines().any(is_page) {
        return Vec::new();
    }
    let word = |line: &str| line.split(|letter: char| letter.is_whitespace() || letter == '=').next().unwrap_or_default().to_string();
    text.lines().filter_map(|line| if line.starts_with('$') { Some(word(line)) } else { line.strip_prefix("style ").map(|line| format!(".{}", word(line.trim_start()))) }).collect()
}

/// What `said` says of `file`, a line of Markdown each, with the line of the
/// code as the reader sees it: `**Line 3, G2001:** unknown property …`.
fn as_markdown<'a>(said: impl Iterator<Item = &'a Diagnostic>, file: &ExampleFile) -> String {
    let lines: Vec<String> = said
        .map(|said| {
            let line: u32 = if said.file.is_empty() { file.lines.get((said.line as usize).wrapping_sub(1)).copied().unwrap_or(0) } else { said.line };
            let place: String = match (said.file.as_str(), line) {
                ("", 0) => said.code.clone(),
                ("", line) => format!("Line {line}, {}", said.code),
                (other, line) => format!("{}, line {line}, {}", markdown_from_message(other), said.code),
            };
            format!("**{place}:** {}", markdown_from_message(&said.message))
        })
        .collect();
    lines.join("\n\n")
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The examples of `book`, Markdown: the words after `gogo` on the line that
    /// starts each, and its code.
    fn examples(book: &str) -> Vec<(&str, &str)> {
        let mut examples: Vec<(&str, &str)> = Vec::new();
        let mut rest: &str = book;
        while let Some(at) = rest.find("```gogo") {
            let (info, code): (&str, &str) = rest[at + "```gogo".len()..].split_once('\n').expect("its code");
            let end: usize = code.find("```").expect("its end");
            examples.push((info.trim(), &code[..end]));
            rest = &code[end + 3..];
        }
        examples
    }

    /// Every example of the cards, the cookbook and the error catalog shows what
    /// the docs say of it: a page, or, for one written wrong on purpose, that
    /// mistake.
    ///
    /// Red when an example that builds shows a mistake, as one that names a color
    /// of the docs' theme, and when a wrong one shows none or another one.
    #[test]
    fn each_example_of_the_docs_draws_or_says_its_mistake() {
        let (mut pages, mut mistakes): (usize, usize) = (0, 0);
        for (info, code) in examples(include_str!("../../assets/gogo-docs.md")).into_iter().chain(examples(include_str!("../../assets/gogo-errors.md"))) {
            let drawn: Drawn = of_docs(code, info);
            if let Some((sort, wrong)) = info.split_once('=') {
                assert!(drawn.says.contains(&format!("{wrong}:**")), "{info}: {}\n{code}", drawn.says);
                assert_eq!(drawn.page.is_none(), sort == "error", "{info}\n{code}");
                mistakes += 1;
            } else if info.is_empty() {
                assert_eq!(drawn.says, "", "{code}");
                pages += usize::from(drawn.page.is_some());
            }
        }
        assert!(pages > 500 && mistakes > 110, "{pages} pages, {mistakes} mistakes");
    }

    /// Code of a project finds the files it `uses` where the project has them, as
    /// they are typed in, and a mistake names the line of the code.
    ///
    /// Red when `uses "look.gogo"` in a chat does not find `app/ui/look.gogo`.
    #[test]
    fn code_of_a_project_finds_its_files() {
        let folder: PathBuf = std::env::temp_dir().join(format!("storvald_code_{}", std::process::id()));
        std::fs::create_dir_all(folder.join("app/ui")).expect("the folder can be made");
        let look: PathBuf = folder.join("app/ui/look.gogo");
        std::fs::write(&look, "style Big font_size=20\n").expect("written");
        let code: &str = "uses \"look.gogo\"\nLabel one .Big, text=\"a\"\nLabel two .Small, text=\"b\"\n";
        let wrong: Drawn = of_project(code, &folder, "ui", Texts::default(), &ProjectPages::default());
        assert!(wrong.page.is_none() && wrong.says.starts_with("**Line 3, G"), "{}", wrong.says);
        let typed: Texts = Texts::from([(look.clone(), Arc::from("style Big font_size=20\nstyle Small font_size=10\n"))]);
        let right: Drawn = of_project(code, &folder, "ui", typed, &ProjectPages::default());
        assert!(right.page.is_some() && right.says.is_empty(), "{}", right.says);
        // With no word on where its names are from: the file that has them, of two
        // the nearer one, and never a page.
        std::fs::create_dir_all(folder.join("docs")).expect("the folder can be made");
        std::fs::write(folder.join("docs/theme.gogo"), "$ink = #112233\nstyle Title font_size=20\n").expect("written");
        std::fs::write(folder.join("app/ui/page.gogo"), "$ink = #445566\nstyle Title font_size=30\nView page { }\n").expect("written");
        std::fs::write(&look, "$ink = #778899\nstyle Title font_size=40\n").expect("written");
        let pages: ProjectPages = ProjectPages::default();
        let titled: Drawn = of_project("Label one .Title, text=\"a\", font_color=$ink\n", &folder, "docs", Texts::default(), &pages);
        assert_eq!((titled.page.is_some(), titled.says.as_str(), pages.look_with(&folder, "docs", &[".Title", "$ink"])), (true, "", Some(("docs", "theme.gogo"))));
        assert_eq!(pages.look_with(&folder, "app/ui", &[".Title"]), Some(("app/ui", "look.gogo")));
        let unknown: Drawn = of_project("Label one .Nowhere, text=\"a\"\n", &folder, "docs", Texts::default(), &pages);
        assert!(unknown.says.starts_with("**Line 1, G5002:**"), "{}", unknown.says);
        std::fs::remove_dir_all(&folder).expect("it was made here");
    }
}
