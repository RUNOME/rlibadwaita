//! Switches and sliders.

use rtk::{
    Color, Point, Rect, Size,
    reader::PartKind,
    window::{Id, Keysym, Modifiers, Ui},
};

use super::Style;

pub const SWITCH_WIDTH: f32 = 46.0;
pub const SWITCH_HEIGHT: f32 = 26.0;
const KNOB_GAP: f32 = 3.0;
const TRACK_HEIGHT: f32 = 6.0;
const KNOB_EDGE_OPACITY: f32 = 0.22;
const KNOB_RADIUS: f32 = 9.0;
/// How much one arrow key moves a slider.
const KEY_STEP: f32 = 0.05;

/// Draws a switch at the right end of an area and returns whether the user flipped it.
pub fn switch(ui: &mut Ui, style: &Style, id: Id, area: Rect, is_on: bool) -> bool {
    let y = area.center().y - SWITCH_HEIGHT / 2.0;
    let rect = Rect::new(area.right() - SWITCH_WIDTH, y, SWITCH_WIDTH, SWITCH_HEIGHT);
    let response = ui.control(id, rect);
    ui.describe(id, rect, PartKind::Switch(is_on), "");
    let radius = SWITCH_HEIGHT / 2.0;
    let color = if is_on {
        style.palette.accent
    } else {
        style.control_color(response, style.palette.control_hover)
    };
    ui.canvas.fill_rounded(rect, radius, color);
    let knob_x = if is_on { rect.right() - radius } else { rect.x + radius };
    ui.canvas
        .fill_circle(Point::new(knob_x, rect.center().y), radius - KNOB_GAP, Color::WHITE);
    style.outer_focus_ring(ui, response, rect, radius);
    response.is_clicked
}

/// Draws a slider for a value from 0 to 1 and returns the value the user chose.
pub fn slider(ui: &mut Ui, style: &Style, id: Id, area: Rect, value: f32) -> Option<f32> {
    let response = ui.control(id, area);
    ui.describe(id, area, PartKind::Slider(value), "");
    let start = area.x + KNOB_RADIUS;
    let length = (area.width - KNOB_RADIUS * 2.0).max(1.0);
    let mut chosen = ui.take_wanted_value(id);
    if let (true, Some(pointer)) = (response.is_held, ui.input.pointer) {
        chosen = Some((pointer.x - start) / length);
    }
    if response.is_focused {
        let steps = [(Keysym::Left, -KEY_STEP), (Keysym::Right, KEY_STEP)];
        for (key, step) in steps {
            while ui.shortcut(Modifiers::NONE, key) {
                chosen = Some(chosen.unwrap_or(value) + step);
            }
        }
    }
    let chosen = chosen.map(|chosen| chosen.clamp(0.0, 1.0));
    let shown = chosen.unwrap_or(value).clamp(0.0, 1.0);
    let middle = area.center().y;
    let track = Rect::new(start, middle - TRACK_HEIGHT / 2.0, length, TRACK_HEIGHT);
    let radius = TRACK_HEIGHT / 2.0;
    ui.canvas.fill_rounded(track, radius, style.palette.control_hover);
    let (filled, _) = track.split_left(length * shown);
    ui.canvas.fill_rounded(filled, radius, style.palette.accent);
    let knob = Point::new(start + length * shown, middle);
    // The edge keeps the knob visible on a white page.
    let edge = Color::BLACK.with_opacity(KNOB_EDGE_OPACITY);
    ui.canvas.fill_circle(knob, KNOB_RADIUS + 1.0, edge);
    ui.canvas.fill_circle(knob, KNOB_RADIUS, Color::WHITE);
    style.focus_ring(ui, response, area, KNOB_RADIUS);
    chosen.filter(|chosen| *chosen != value)
}

/// Draws the box of something that is on or off.
pub fn check_mark(ui: &mut Ui, style: &Style, center: Point, is_on: bool) {
    const SIZE: f32 = 20.0;
    const RADIUS: f32 = 6.0;
    const BORDER_WIDTH: f32 = 2.0;
    let place = Rect::centered_at(center, Size::new(SIZE, SIZE));
    if is_on {
        ui.canvas.fill_rounded(place, RADIUS, style.palette.accent);
        style.symbol(ui, "object-select-symbolic", place, style.palette.accent_text);
    } else {
        ui.canvas
            .stroke_rounded(place, RADIUS, BORDER_WIDTH, style.palette.control_hover);
    }
}

/// Draws the circle of one of several choices.
pub fn radio_mark(ui: &mut Ui, style: &Style, center: Point, is_chosen: bool) {
    const RADIUS: f32 = 10.0;
    const RING_WIDTH: f32 = 2.0;
    const DOT_RADIUS: f32 = 4.0;
    let palette = &style.palette;
    if is_chosen {
        ui.canvas.fill_circle(center, RADIUS, palette.accent);
        ui.canvas.fill_circle(center, DOT_RADIUS, palette.accent_text);
    } else {
        let ring = Rect::centered_at(center, Size::new(RADIUS * 2.0, RADIUS * 2.0));
        ui.canvas
            .stroke_rounded(ring, RADIUS, RING_WIDTH, palette.control_hover);
    }
}
