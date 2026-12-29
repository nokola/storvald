//! `TitleBar` and `WindowButton`: the row of a page that is its window's
//! title bar, and the buttons in it that minimize, maximize and close the
//! window.
//!
//! ```text
//! TitleBar bar width=fill, height=hug, show_under_system_title_bar_macos_linux=false {
//!     Label text="Settings", width=fill
//!     WindowButton close action=close, text="x"
//! }
//! ```
//!
//! gogo knows no window. It lays the bar out as a `Row`, each button takes a
//! press as a `Button` does, and the page says where its bar is
//! (`Page::title_bar`). The program that shows the page reads the rest here:
//! what each button does, and what the bar does where the system draws the
//! window's title bar.

use crate::page::{Kind, NodeId, Page, PropKey};
use crate::page::Value;
use crate::prop::{PropValue, WindowAction};

impl Page {
    /// What a press of the WindowButton `window_button` does to the window
    /// (`action=`), as its line writes it.
    ///
    /// Needed by the program that shows the page, when the button says
    /// `activate`.
    ///
    /// Returns `None` for a node that is no WindowButton.
    pub fn window_action(&self, window_button: NodeId) -> Option<WindowAction> {
        if self.nodes[window_button].kind != Kind::WindowButton {
            return None;
        }
        WindowAction::from_value(self.prop(window_button, PropKey::Action)?, self, PropKey::Action)
    }

    /// Whether the page's `TitleBar` shows in a window whose title bar the
    /// system draws, as a row under that bar
    /// (`show_under_system_title_bar_macos_linux=`), as its line writes it.
    ///
    /// Returns `None` for a page with no title bar.
    pub fn is_title_bar_shown_under_system(&self) -> Option<bool> {
        match self.prop(self.title_bar?, PropKey::ShowUnderSystemTitleBarMacosLinux)? {
            Value::VBool(is_shown) => Some(is_shown),
            _ => None,
        }
    }

    /// The WindowButtons of the page's `TitleBar`, in the file's order. None
    /// for a page with no title bar.
    ///
    /// Needed by the program that shows the page: it takes them away where
    /// the system draws the window's buttons, and tells the one that
    /// maximizes how large the window is (`Runtime::set_window_maximized`).
    pub fn window_buttons(&self) -> impl Iterator<Item = NodeId> + '_ {
        self.title_bar.into_iter().flat_map(|bar| self.descendants(bar)).filter(|node| self.nodes[*node].kind == Kind::WindowButton)
    }
}
