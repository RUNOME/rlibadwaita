//! A dialog to pick any color.

use rtk::{
    Align, Color, Point, Rect, Size,
    reader::PartKind,
    window::{Id, Keysym, Modifiers, Ui},
};

use super::{ButtonKind, FieldEvent, Style, TextField, button, question::draw_dialog};

const DIALOG_SIZE: Size = Size::new(340.0, 420.0);
const PADDING: f32 = 18.0;
const GAP: f32 = 12.0;
const TITLE_HEIGHT: f32 = 26.0;
const HUE_HEIGHT: f32 = 18.0;
const CONTROL_HEIGHT: f32 = 34.0;
/// The size of the squares of one color that the areas are made of.
const STEP: f32 = 4.0;
const MARK_RADIUS: f32 = 7.0;
const MARK_WIDTH: f32 = 2.0;
const RADIUS: f32 = 9.0;
/// How far one arrow key moves the mark.
const KEY_STEP: f32 = 0.02;
const FULL_CIRCLE: f32 = 360.0;

/// A color the way people look for it.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Tint {
    /// The place in the rainbow, from 0 to 1.
    hue: f32,
    saturation: f32,
    brightness: f32,
}

impl Tint {
    fn new(color: Color) -> Self {
        const SIXTH: f32 = 1.0 / 6.0;
        let share = |channel: u8| f32::from(channel) / f32::from(u8::MAX);
        let (red, green, blue) = (share(color.red), share(color.green), share(color.blue));
        let brightness = red.max(green).max(blue);
        let range = brightness - red.min(green).min(blue);
        let sixths = if range == 0.0 {
            0.0
        } else if brightness == red {
            (green - blue) / range
        } else if brightness == green {
            (blue - red) / range + 2.0
        } else {
            (red - green) / range + 4.0
        };
        Self {
            hue: (sixths * SIXTH).rem_euclid(1.0),
            saturation: if brightness == 0.0 { 0.0 } else { range / brightness },
            brightness,
        }
    }

    fn color(self) -> Color {
        const SIXTHS: f32 = 6.0;
        const RED_OFFSET: f32 = 5.0;
        const GREEN_OFFSET: f32 = 3.0;
        const BLUE_OFFSET: f32 = 1.0;
        let channel = |offset: f32| {
            let place = (offset + self.hue * SIXTHS) % SIXTHS;
            let missing = place.min(4.0 - place).clamp(0.0, 1.0);
            let share = self.brightness * (1.0 - self.saturation * missing);
            (share * f32::from(u8::MAX)).round() as u8
        };
        Color::from_channels(
            channel(RED_OFFSET),
            channel(GREEN_OFFSET),
            channel(BLUE_OFFSET),
            u8::MAX,
        )
    }
}

/// What the user decided.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ColorEvent {
    Chosen(Color),
    Cancelled,
}

#[derive(Debug)]
pub struct ColorPicker {
    title: String,
    tint: Tint,
    /// The color as text, which can also be typed.
    code: TextField,
}

impl ColorPicker {
    pub fn new(title: impl Into<String>, color: Color) -> Self {
        Self {
            title: title.into(),
            tint: Tint::new(color),
            code: TextField::new(color.to_hex()),
        }
    }

    fn set_tint(&mut self, tint: Tint) {
        if tint != self.tint {
            self.tint = tint;
            self.code.set_text(tint.color().to_hex());
        }
    }

    /// Draws the dialog last, over everything else.
    pub fn show(&mut self, ui: &mut Ui, style: &Style) -> Option<ColorEvent> {
        let rect = draw_dialog(ui, style, DIALOG_SIZE);
        ui.describe(Id::new("color picker"), rect, PartKind::Dialog, &self.title);
        let (title, rest) = rect.inset(PADDING).split_top(TITLE_HEIGHT);
        ui.text
            .draw(ui.canvas, &self.title, title, style.bold().align(Align::Center));
        let (_, rest) = rest.split_top(GAP / 2.0);
        let below = HUE_HEIGHT + CONTROL_HEIGHT * 2.0 + GAP * 3.0;
        let (shades, rest) = rest.split_top(rest.height - below);
        let (_, rest) = rest.split_top(GAP);
        let (hues, rest) = rest.split_top(HUE_HEIGHT);
        let (_, rest) = rest.split_top(GAP);
        let (values, rest) = rest.split_top(CONTROL_HEIGHT);
        let (_, answers) = rest.split_top(GAP);
        self.show_shades(ui, style, shades);
        self.show_hues(ui, style, hues);
        let event = self.show_code(ui, style, values);
        self.show_answers(ui, style, answers).or(event)
    }

    /// Shows every shade of the hue, from gray to full color and from black up.
    fn show_shades(&mut self, ui: &mut Ui, style: &Style, area: Rect) {
        let mut tint = self.tint;
        let place = follow_mark(
            ui,
            style,
            "Shade",
            area,
            Point::new(tint.saturation, 1.0 - tint.brightness),
        );
        (tint.saturation, tint.brightness) = (place.x, 1.0 - place.y);
        self.set_tint(tint);
        draw_squares(ui, area, |share| {
            let shade = Tint {
                hue: tint.hue,
                saturation: share.x,
                brightness: 1.0 - share.y,
            };
            shade.color()
        });
        draw_mark(ui, area, place, tint.color());
    }

    fn show_hues(&mut self, ui: &mut Ui, style: &Style, area: Rect) {
        const MIDDLE: f32 = 0.5;
        const LAST_HUE: f32 = (FULL_CIRCLE - 1.0) / FULL_CIRCLE;
        let pure = |hue: f32| Tint {
            hue,
            saturation: 1.0,
            brightness: 1.0,
        };
        let place = follow_mark(ui, style, "Hue", area, Point::new(self.tint.hue, MIDDLE));
        // The end of the rainbow is red again, where the mark would jump back to the start.
        let hue = place.x.min(LAST_HUE);
        self.set_tint(Tint { hue, ..self.tint });
        draw_squares(ui, area, |share| pure(share.x).color());
        draw_mark(ui, area, Point::new(hue, MIDDLE), pure(hue).color());
    }

    fn show_code(&mut self, ui: &mut Ui, style: &Style, area: Rect) -> Option<ColorEvent> {
        let (sample, field) = area.split_left(area.width / 2.0);
        let (sample, _) = sample.split_left(sample.width - GAP / 2.0);
        ui.canvas.fill_rounded(sample, RADIUS, self.tint.color());
        ui.canvas
            .stroke_rounded(sample, RADIUS, 1.0, style.palette.popover_border);
        let (_, field) = field.split_left(GAP / 2.0);
        match self.code.show(ui, style, Id::new("color-code"), field, "#RRGGBB")? {
            FieldEvent::Changed => {
                if let Some(color) = Color::from_hex(self.code.text()) {
                    self.tint = Tint::new(color);
                    ui.refresh();
                }
                None
            }
            FieldEvent::Submitted => Some(ColorEvent::Chosen(self.tint.color())),
            FieldEvent::Dismissed => Some(ColorEvent::Cancelled),
        }
    }

    fn show_answers(&self, ui: &mut Ui, style: &Style, area: Rect) -> Option<ColorEvent> {
        let width = (area.width - GAP) / 2.0;
        let (left, right) = area.split_left(width);
        let (_, right) = right.split_left(GAP);
        let cancel = button(ui, style, Id::new("color-cancel"), left, "Cancel", ButtonKind::Normal);
        let choose = button(
            ui,
            style,
            Id::new("color-choose"),
            right,
            "Choose",
            ButtonKind::Suggested,
        );
        if cancel.is_clicked || ui.shortcut(Modifiers::NONE, Keysym::Escape) {
            Some(ColorEvent::Cancelled)
        } else if choose.is_clicked || ui.shortcut(Modifiers::NONE, Keysym::Return) {
            Some(ColorEvent::Chosen(self.tint.color()))
        } else {
            None
        }
    }
}

/// Moves a mark with the pointer or the arrow keys, where 0 and 1 are the sides of the area.
fn follow_mark(ui: &mut Ui, style: &Style, name: &str, area: Rect, mut place: Point) -> Point {
    let id = Id::new(("color area", name));
    let response = ui.control(id, area);
    ui.describe(id, area, PartKind::Slider(place.x), name);
    if let (true, Some(pointer)) = (response.is_held, ui.input.pointer) {
        place = Point::new((pointer.x - area.x) / area.width, (pointer.y - area.y) / area.height);
    }
    if response.is_focused {
        let steps = [
            (Keysym::Left, -KEY_STEP, 0.0),
            (Keysym::Right, KEY_STEP, 0.0),
            (Keysym::Up, 0.0, -KEY_STEP),
            (Keysym::Down, 0.0, KEY_STEP),
        ];
        for (key, x, y) in steps {
            while ui.shortcut(Modifiers::NONE, key) {
                place = Point::new(place.x + x, place.y + y);
            }
        }
    }
    style.focus_ring(ui, response, area.inset(-MARK_WIDTH * 2.0), RADIUS);
    Point::new(place.x.clamp(0.0, 1.0), place.y.clamp(0.0, 1.0))
}

/// Fills an area with small squares whose color depends on where they are.
fn draw_squares(ui: &mut Ui, area: Rect, color: impl Fn(Point) -> Color) {
    let (columns, rows) = (
        (area.width / STEP).ceil() as usize,
        (area.height / STEP).ceil() as usize,
    );
    for row in 0..rows {
        for column in 0..columns {
            let at = Point::new(column as f32 * STEP, row as f32 * STEP);
            let size = Size::new(STEP.min(area.width - at.x), STEP.min(area.height - at.y));
            let share = Point::new(column as f32 / (columns - 1) as f32, row as f32 / (rows - 1) as f32);
            ui.canvas.fill(
                Rect::new(area.x + at.x, area.y + at.y, size.width, size.height),
                color(share),
            );
        }
    }
}

fn draw_mark(ui: &mut Ui, area: Rect, place: Point, color: Color) {
    let center = Point::new(area.x + place.x * area.width, area.y + place.y * area.height);
    ui.canvas.fill_circle(center, MARK_RADIUS + MARK_WIDTH, Color::BLACK);
    ui.canvas
        .fill_circle(center, MARK_RADIUS + MARK_WIDTH / 2.0, Color::WHITE);
    ui.canvas.fill_circle(center, MARK_RADIUS - MARK_WIDTH / 2.0, color);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn colors_survive_the_way_through_the_picker() {
        for code in [
            0x00_00_00, 0xff_ff_ff, 0xb7_41_0e, 0x12_34_56, 0x0a_b9_dc, 0x98_41_bb, 0x57_e3_89,
        ] {
            let color = Color::from_rgb(code);
            assert_eq!(Tint::new(color).color(), color);
        }
    }

    #[test]
    fn the_rainbow_starts_with_red() {
        let pure = |hue| {
            let tint = Tint {
                hue,
                saturation: 1.0,
                brightness: 1.0,
            };
            tint.color()
        };
        assert_eq!(pure(0.0), Color::from_rgb(0xff_00_00));
        assert_eq!(pure(1.0 / 3.0), Color::from_rgb(0x00_ff_00));
        assert_eq!(pure(2.0 / 3.0), Color::from_rgb(0x00_00_ff));
    }
}
