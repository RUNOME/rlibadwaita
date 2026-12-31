//! Rows of a menu that hold several buttons, for the zoom and for the light or dark style.

use rtk::{
    Align, Color, Point, Rect, Size,
    reader::PartKind,
    window::{Id, Keysym, Modifiers, Ui},
};

use super::{Style, symbol_button};
use crate::ColorScheme;

pub(super) const LOOKS_HEIGHT: f32 = 64.0;
pub(super) const ZOOM_HEIGHT: f32 = 34.0;
/// The narrowest menu in which the buttons have room.
pub(super) const BUTTONS_WIDTH: f32 = 190.0;
const CIRCLE_SIZE: f32 = 46.0;
const RING_WIDTH: f32 = 2.0;
const ROW_RADIUS: f32 = 9.0;

/// Whether a program follows the style of the desktop or has its own.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum LookChoice {
    #[default]
    Follow,
    Light,
    Dark,
}

impl LookChoice {
    const ALL: [Self; 3] = [Self::Follow, Self::Light, Self::Dark];

    /// Returns the style of the program while the desktop has this one.
    pub fn apply(self, desktop: Style) -> Style {
        match self {
            Self::Follow => desktop,
            Self::Light => desktop.in_scheme(ColorScheme::Light),
            Self::Dark => desktop.in_scheme(ColorScheme::Dark),
        }
    }

    fn name(self) -> &'static str {
        match self {
            Self::Follow => "Follow System Style",
            Self::Light => "Light Style",
            Self::Dark => "Dark Style",
        }
    }
}

/// Returns the lower right half of a circle.
fn half_circle(center: Point, radius: f32) -> Vec<Point> {
    const STEPS: usize = 32;
    const START_DEGREES: f32 = -45.0;
    const HALF_TURN_DEGREES: f32 = 180.0;
    let point = |step: usize| {
        let angle = (START_DEGREES + HALF_TURN_DEGREES * step as f32 / STEPS as f32).to_radians();
        Point::new(center.x + radius * angle.cos(), center.y + radius * angle.sin())
    };
    (0..=STEPS).map(point).collect()
}

fn draw_circle(ui: &mut Ui, style: &Style, look: LookChoice, place: Rect) {
    const LIGHT: Color = Color::WHITE;
    const DARK: Color = Color::from_rgb(0x20_20_20);
    let (center, radius) = (place.center(), place.width / 2.0);
    let color = if look == LookChoice::Dark { DARK } else { LIGHT };
    ui.canvas.fill_circle(center, radius, color);
    if look == LookChoice::Follow {
        ui.canvas.fill_shape(&half_circle(center, radius), DARK);
    }
    ui.canvas
        .stroke_rounded(place, radius, 1.0, style.palette.control_hover);
}

fn draw_chosen_mark(ui: &mut Ui, style: &Style, circle: Rect) {
    const BADGE_SIZE: f32 = 18.0;
    const CHECK_SIZE: f32 = 12.0;
    ui.canvas
        .stroke_rounded(circle, circle.width / 2.0, RING_WIDTH, style.palette.accent);
    let corner = Point::new(circle.right() - BADGE_SIZE / 2.0, circle.bottom() - BADGE_SIZE / 2.0);
    ui.canvas.fill_circle(corner, BADGE_SIZE / 2.0, style.palette.accent);
    let check = Rect::centered_at(corner, Size::new(CHECK_SIZE, CHECK_SIZE));
    style.symbol(ui, "object-select-symbolic", check, style.palette.accent_text);
}

/// Draws the three styles and returns the one the user took.
pub(super) fn show_looks(
    ui: &mut Ui,
    style: &Style,
    chosen: LookChoice,
    is_selected: bool,
    row: Rect,
) -> Option<usize> {
    let at = LookChoice::ALL
        .iter()
        .position(|look| *look == chosen)
        .unwrap_or_default();
    let mut used = None;
    for (index, look) in LookChoice::ALL.into_iter().enumerate() {
        let column = row.width / LookChoice::ALL.len() as f32;
        let center = Point::new(row.x + column * (index as f32 + 0.5), row.center().y);
        let circle = Rect::centered_at(center, Size::new(CIRCLE_SIZE, CIRCLE_SIZE));
        let id = Id::new(("menu-look", index));
        let response = ui.sense(id, circle);
        ui.describe(id, circle, PartKind::Choice(look == chosen), look.name());
        draw_circle(ui, style, look, circle);
        if look == chosen {
            draw_chosen_mark(ui, style, circle);
        } else if response.is_hovered {
            ui.canvas
                .stroke_rounded(circle, CIRCLE_SIZE / 2.0, RING_WIDTH, style.palette.control_hover);
        }
        if response.is_clicked {
            used = Some(index);
        }
    }
    if is_selected {
        ui.canvas
            .stroke_rounded(row, ROW_RADIUS, 1.0, style.palette.control_hover);
        if ui.shortcut(Modifiers::NONE, Keysym::Left) {
            used = at.checked_sub(1);
        }
        if ui.shortcut(Modifiers::NONE, Keysym::Right) {
            used = Some(at + 1).filter(|next| *next < LookChoice::ALL.len());
        }
    }
    used
}

/// What the user did with the row for the zoom.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum ZoomEvent {
    Less,
    Reset,
    More,
}

/// Draws the buttons around the zoom in percent, where the number leads back to the usual size.
pub(super) fn show_zoom(ui: &mut Ui, style: &Style, percent: u32, is_selected: bool, row: Rect) -> Option<ZoomEvent> {
    const USUAL_PERCENT: u32 = 100;
    let is_usual = percent == USUAL_PERCENT;
    let (less, rest) = row.split_left(LOOKS_HEIGHT);
    let (middle, more) = rest.split_left(rest.width - LOOKS_HEIGHT);
    let mut used = None;
    let ends = [
        (less, "list-remove-symbolic", "Zoom Out", ZoomEvent::Less),
        (more, "list-add-symbolic", "Zoom In", ZoomEvent::More),
    ];
    for (place, symbol, name, event) in ends {
        let button = Rect::centered_at(place.center(), Size::new(ZOOM_HEIGHT, ZOOM_HEIGHT));
        ui.name_next(name);
        if symbol_button(ui, style, Id::new(name), button, symbol, false).is_clicked {
            used = Some(event);
        }
    }
    let id = Id::new("menu-zoom");
    let label = format!("{percent}%");
    let response = ui.sense(id, middle);
    ui.describe_more(id, middle, PartKind::Button, "Reset Zoom", &label);
    if response.is_hovered && !is_usual {
        ui.canvas.fill_rounded(middle, ROW_RADIUS, style.palette.control);
    }
    let color = if is_usual {
        style.palette.dim_text
    } else {
        style.palette.text
    };
    let text = rtk::TextStyle {
        color,
        ..style.bold().align(Align::Center)
    };
    ui.text.draw(ui.canvas, &label, middle, text);
    if response.is_clicked {
        used = Some(ZoomEvent::Reset);
    }
    if is_selected {
        ui.canvas
            .stroke_rounded(row, ROW_RADIUS, 1.0, style.palette.control_hover);
        let keys = [
            (Keysym::Left, ZoomEvent::Less),
            (Keysym::Right, ZoomEvent::More),
            (Keysym::Return, ZoomEvent::Reset),
        ];
        let pressed = keys.into_iter().find(|(key, _)| ui.shortcut(Modifiers::NONE, *key));
        used = pressed.map(|(_, event)| event).or(used);
    }
    used
}
