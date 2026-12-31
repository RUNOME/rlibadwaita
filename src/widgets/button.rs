//! Buttons with text or a symbol.

use rtk::{
    Align, Color, Rect,
    reader::PartKind,
    window::{Id, Response, Ui},
};

use super::Style;

const RADIUS: f32 = 9.0;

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
    let strong = match kind {
        ButtonKind::Normal => None,
        ButtonKind::Suggested => Some(palette.accent),
        ButtonKind::Destructive => Some(palette.destructive),
    };
    let text = match strong {
        Some(color) => {
            ui.canvas.fill_rounded(rect, RADIUS, color);
            if response.is_hovered {
                let light = Color::WHITE.with_opacity(LIGHTER_OPACITY);
                ui.canvas.fill_rounded(rect, RADIUS, light);
            }
            Color::WHITE
        }
        None => {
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
        ButtonKind::Destructive => (style.palette.destructive.with_opacity(FADED_OPACITY), Color::WHITE),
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

/// Draws a button that shows its background only under the pointer or while it is on.
pub fn symbol_button(ui: &mut Ui, style: &Style, id: Id, rect: Rect, symbol: &str, is_on: bool) -> Response {
    let response = ui.control(id, rect);
    let kind = if is_on {
        PartKind::Toggle(true)
    } else {
        PartKind::Button
    };
    ui.describe(id, rect, kind, symbol_name(symbol));
    let at_rest = if is_on {
        style.palette.control
    } else {
        Color::TRANSPARENT
    };
    let color = style.control_color(response, at_rest);
    ui.canvas.fill_rounded(rect, RADIUS, color);
    style.symbol(ui, symbol, rect, style.palette.text);
    style.focus_ring(ui, response, rect, RADIUS);
    response
}
