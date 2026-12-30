//! Buttons with text or a symbol.

use rtk::{
    Align, Color, Rect,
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

/// Draws a button that shows its background only under the pointer or while it is on.
pub fn symbol_button(ui: &mut Ui, style: &Style, id: Id, rect: Rect, symbol: &str, is_on: bool) -> Response {
    let response = ui.control(id, rect);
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
