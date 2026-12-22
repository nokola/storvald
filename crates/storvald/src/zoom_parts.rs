//! The parts of Storvald that have a zoom level of their own: the text of
//! files, Markdown as it reads, the project's tree, tabs, the preview of a page,
//! terminals and chats. Their levels are in `AppState::settings`
//! (`turbodot::ZoomLevels`), and each page follows the ones it shows.

use turbodot::ZoomPart;

/// Files shown as text, a Markdown file as it is written too.
pub const TEXT: ZoomPart = ZoomPart::new("text");
/// The side pane of a project: its tree, and its name over it.
pub const PROJECT_TREE: ZoomPart = ZoomPart::new("project_tree");
/// The tabs of the window, and those of a project's panes.
pub const TABS: ZoomPart = ZoomPart::new("tabs");
/// The page a `.gogo` file makes. It is looked at closely, or whole when it is
/// large.
pub const UI_PREVIEW: ZoomPart = ZoomPart::new("ui_preview").between(0.25, 8.0);
/// Markdown files as they read.
pub const MARKDOWN_PREVIEW: ZoomPart = ZoomPart::new("markdown_preview");
pub const TERMINAL: ZoomPart = ZoomPart::new("terminal");
/// Chats.
pub const AI_SESSIONS: ZoomPart = ZoomPart::new("ai_sessions");

/// Every part with what Settings calls it, in the order Settings lists them.
pub const ALL: [(ZoomPart, &str); 7] = [(TEXT, "Text"), (PROJECT_TREE, "Project Tree"), (TABS, "Tabs"), (UI_PREVIEW, "UI Preview"), (MARKDOWN_PREVIEW, "Markdown Preview"), (TERMINAL, "Terminal"), (AI_SESSIONS, "AI Sessions")];
