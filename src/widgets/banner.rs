//! A message across the top of a page that stays until the user answers it.

use rtk::{
    Color, Rect,
    reader::PartKind,
    window::{Id, Ui},
};

use super::{ButtonKind, Style, button, symbol_button};

const HEIGHT: f32 = 56.0;
const MARGIN: f32 = 12.0;
const GAP: f32 = 6.0;
const BUTTON_HEIGHT: f32 = 34.0;
const BUTTON_PADDING: f32 = 17.0;
const WARNING: Color = Color::from_rgb(0xe5_a5_0a);
const WARNING_SHARE: f32 = 0.25;

#[derive(Clone, Copy, Debug)]
pub struct Banner<'a> {
    pub title: &'a str,
    pub text: &'a str,
    pub buttons: &'a [(&'a str, ButtonKind)],
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BannerEvent {
    /// The user took the button at this place.
    Used(usize),
    Closed,
}

impl Banner<'_> {
    /// Draws the message at the top of an area and returns the rest of the area.
    pub fn show(self, ui: &mut Ui, style: &Style, area: Rect) -> (Rect, Option<BannerEvent>) {
        let (bar, rest) = area.split_top(HEIGHT);
        ui.canvas.fill(bar, style.palette.view.mix(WARNING, WARNING_SHARE));
        ui.sense(Id::new("banner"), bar);
        let top = bar.center().y - BUTTON_HEIGHT / 2.0;
        let close = Rect::new(bar.right() - GAP - BUTTON_HEIGHT, top, BUTTON_HEIGHT, BUTTON_HEIGHT);
        let mut event = None;
        if symbol_button(
            ui,
            style,
            Id::new("banner-close"),
            close,
            "window-close-symbolic",
            false,
        )
        .is_clicked
        {
            event = Some(BannerEvent::Closed);
        }
        let mut end = close.x - GAP;
        for (index, (label, kind)) in self.buttons.iter().enumerate().rev() {
            let width = ui.text.measure(label, style.bold()).width.ceil() + BUTTON_PADDING * 2.0;
            let place = Rect::new(end - width, top, width, BUTTON_HEIGHT);
            end = place.x - GAP;
            if button(ui, style, Id::new(("banner-button", index)), place, label, *kind).is_clicked {
                event = Some(BannerEvent::Used(index));
            }
        }
        let texts = Rect::new(
            bar.x + MARGIN,
            bar.y + GAP,
            end - bar.x - MARGIN,
            bar.height - GAP * 2.0,
        );
        let (title_row, text_row) = texts.split_top(texts.height / 2.0);
        ui.text.draw(ui.canvas, self.title, title_row, style.bold());
        ui.text.draw(ui.canvas, self.text, text_row, style.text());
        ui.describe_text(title_row, PartKind::Text, self.title);
        ui.describe_text(text_row, PartKind::Text, self.text);
        (rest, event)
    }
}
