//! Rows of settings and other lists.

use rtk::{Rect, reader::PartKind, window::Ui};

use super::Style;

pub const ROW_HEIGHT: f32 = 54.0;
pub const HEADING_HEIGHT: f32 = 38.0;
/// The part of a heading that holds its text, which leaves some space over the rows.
const HEADING_LINE_HEIGHT: f32 = 32.0;
const MARGIN: f32 = 14.0;
const ICON_SIZE: f32 = 16.0;
const APP_ICON_SIZE: f32 = 32.0;
pub(super) const CARD_RADIUS: f32 = 12.0;

/// What a row shows, where empty texts are left out.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct RowContent<'a> {
    pub symbol: Option<&'a str>,
    /// The name of a picture in color, such as the icon of an application.
    pub icon: Option<&'a str>,
    pub title: &'a str,
    pub subtitle: &'a str,
}

/// Draws the bold text over a group of rows and returns what is below.
pub fn heading(ui: &mut Ui, style: &Style, area: Rect, text: &str) -> Rect {
    let (whole, rest) = area.split_top(HEADING_HEIGHT);
    let (line, _) = whole.split_top(HEADING_LINE_HEIGHT);
    ui.text.draw(ui.canvas, text, line, style.bold());
    ui.describe_text(line, PartKind::Heading, text);
    rest
}

/// Draws the background for some rows and returns the rows with what is below.
pub fn card(ui: &mut Ui, style: &Style, area: Rect, row_count: usize) -> (Vec<Rect>, Rect) {
    let (whole, rest) = area.split_top(row_count as f32 * ROW_HEIGHT);
    let outside = whole.inset(-1.0);
    ui.canvas
        .stroke_rounded(outside, CARD_RADIUS + 1.0, 1.0, style.palette.card_edge);
    ui.canvas.fill_rounded(whole, CARD_RADIUS, style.palette.card);
    let rows: Vec<Rect> = (0..row_count)
        .map(|index| Rect::new(whole.x, whole.y + index as f32 * ROW_HEIGHT, whole.width, ROW_HEIGHT))
        .collect();
    for row in rows.iter().skip(1) {
        let line = Rect::new(row.x, row.y, row.width, 1.0);
        ui.canvas.fill(line, style.palette.card_line);
    }
    (rows, rest)
}

/// Returns the part of a row between its margins.
pub(super) fn row_inside(row: Rect) -> Rect {
    Rect::new(row.x + MARGIN, row.y, row.width - MARGIN * 2.0, row.height)
}

/// Draws one row with texts that end before the control at its end, and returns the space between its margins.
pub fn list_row(ui: &mut Ui, style: &Style, row: Rect, content: RowContent, control_width: f32) -> Rect {
    let whole = row_inside(row);
    let (mut inside, _) = whole.split_left((whole.width - control_width).max(0.0));
    if let Some(symbol) = content.symbol {
        let (icon, rest) = inside.split_left(ICON_SIZE + MARGIN);
        let icon = Rect::new(icon.x, icon.y, ICON_SIZE, icon.height);
        style.symbol(ui, symbol, icon, style.palette.text);
        inside = rest;
    }
    if let Some(name) = content.icon {
        let (icon, rest) = inside.split_left(APP_ICON_SIZE + MARGIN);
        let icon = Rect::centered_at(
            rtk::Point::new(icon.x + APP_ICON_SIZE / 2.0, icon.center().y),
            rtk::Size::new(APP_ICON_SIZE, APP_ICON_SIZE),
        );
        style.picture(ui, name, icon, None);
        inside = rest;
    }
    if content.subtitle.is_empty() {
        ui.text.draw(ui.canvas, content.title, inside, style.text());
    } else {
        const EDGE: f32 = 8.0;
        let (_, inside) = inside.split_top(EDGE);
        let (top, bottom) = inside.split_top((ROW_HEIGHT - EDGE * 2.0) / 2.0);
        let (bottom, _) = bottom.split_top(top.height);
        ui.text.draw(ui.canvas, content.title, top, style.text());
        ui.text.draw(ui.canvas, content.subtitle, bottom, style.small());
    }
    whole
}
