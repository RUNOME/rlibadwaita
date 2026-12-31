//! Buttons with text or a symbol.

use rtk::{
    Align, Color, Rect,
    reader::PartKind,
    window::{Id, Response, Ui},
};

use super::Style;

const RADIUS: f32 = 9.0;
/// How much of the warning color lies behind the text of a button that deletes something.
const WARNING_OPACITY: f32 = 0.15;
const WARNING_HOVER_OPACITY: f32 = 0.25;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum ButtonKind {
    #[default]
    Normal,
    /// The answer most people want.
    Suggested,
    /// Deletes something.
    Destructive,
}

/// Draws a button with text and returns what happens to it.
pub fn button(ui: &mut Ui, style: &Style, id: Id, rect: Rect, label: &str, kind: ButtonKind) -> Response {
    const LIGHTER_OPACITY: f32 = 0.12;
    let response = ui.control(id, rect);
    ui.describe(id, rect, PartKind::Button, label);
    let palette = style.palette;
    let text = match kind {
        ButtonKind::Suggested => {
            ui.canvas.fill_rounded(rect, RADIUS, palette.accent);
            if response.is_hovered {
                let light = Color::WHITE.with_opacity(LIGHTER_OPACITY);
                ui.canvas.fill_rounded(rect, RADIUS, light);
            }
            Color::WHITE
        }
        ButtonKind::Destructive => {
            let opacity = if response.is_hovered || response.is_held {
                WARNING_HOVER_OPACITY
            } else {
                WARNING_OPACITY
            };
            let color = palette.error_text.with_opacity(opacity);
            ui.canvas.fill_rounded(rect, RADIUS, color);
            palette.error_text
        }
        ButtonKind::Normal => {
            let color = style.control_color(response, palette.control);
            ui.canvas.fill_rounded(rect, RADIUS, color);
            palette.text
        }
    };
    let label_style = rtk::TextStyle {
        color: text,
        ..style.bold().align(Align::Center)
    };
    ui.text.draw(ui.canvas, label, rect, label_style);
    style.outer_focus_ring(ui, response, rect, RADIUS);
    response
}

/// Draws a button that cannot be used now.
pub fn disabled_button(ui: &mut Ui, style: &Style, id: Id, rect: Rect, label: &str, kind: ButtonKind) {
    const FADED_OPACITY: f32 = 0.5;
    ui.describe_more(id, rect, PartKind::Button, label, "Not available");
    let (color, text) = match kind {
        ButtonKind::Normal => (style.palette.control, style.palette.text),
        ButtonKind::Suggested => (style.palette.accent.with_opacity(FADED_OPACITY), Color::WHITE),
        ButtonKind::Destructive => (
            style.palette.error_text.with_opacity(WARNING_OPACITY * FADED_OPACITY),
            style.palette.error_text,
        ),
    };
    ui.canvas.fill_rounded(rect, RADIUS, color);
    let label_style = rtk::TextStyle {
        color: text.with_opacity(FADED_OPACITY),
        ..style.bold().align(Align::Center)
    };
    ui.text.draw(ui.canvas, label, rect, label_style);
}

/// Returns what a button with a symbol does, for people who cannot see it.
pub(super) fn symbol_name(symbol: &str) -> &str {
    match symbol {
        "edit-find-symbolic" => "Find",
        "list-add-symbolic" => "Add",
        "folder-new-symbolic" => "New Folder",
        "go-down-symbolic" => "Down",
        "go-next-symbolic" => "Forward",
        "go-previous-symbolic" => "Back",
        "go-up-symbolic" => "Up",
        "open-menu-symbolic" => "Menu",
        "pan-down-symbolic" => "More",
        "non-starred-symbolic" => "Star",
        "starred-symbolic" => "Unstar",
        "folder-open-symbolic" => "Open Folder",
        "view-more-symbolic" => "Menu of the Folder",
        "folder-saved-search-symbolic" => "Search in This Folder",
        "tab-new-symbolic" => "New Tab",
        "view-conceal-symbolic" => "Hide",
        "view-grid-symbolic" => "Show as Icons",
        "view-list-symbolic" => "Show as List",
        "view-reveal-symbolic" => "Show",
        "window-close-symbolic" => "Close",
        "window-maximize-symbolic" => "Maximize",
        "window-minimize-symbolic" => "Minimize",
        "window-restore-symbolic" => "Restore",
        _ => symbol.trim_end_matches("-symbolic"),
    }
}

/// A button without a background of its own, on which the caller draws a symbol.
pub fn flat_button(ui: &mut Ui, style: &Style, id: Id, rect: Rect, name: &str, is_on: bool) -> Response {
    let response = ui.control(id, rect);
    let kind = if is_on {
        PartKind::Toggle(true)
    } else {
        PartKind::Button
    };
    ui.describe(id, rect, kind, name);
    let at_rest = if is_on {
        style.palette.control
    } else {
        Color::TRANSPARENT
    };
    let color = style.control_color(response, at_rest);
    ui.canvas.fill_rounded(rect, RADIUS, color);
    style.focus_ring(ui, response, rect, RADIUS);
    response
}

/// Draws a button that shows its background only under the pointer or while it is on.
pub fn symbol_button(ui: &mut Ui, style: &Style, id: Id, rect: Rect, symbol: &str, is_on: bool) -> Response {
    let response = flat_button(ui, style, id, rect, symbol_name(symbol), is_on);
    style.symbol(ui, symbol, rect, style.palette.text);
    response
}
