//! A short message at the bottom of a window that goes away on its own.

use std::time::{Duration, Instant};

use rtk::{
    Rect, Size,
    reader::PartKind,
    window::{Id, Ui},
};

use super::{ButtonKind, Style, button, symbol_button};

const SHOWN_FOR: Duration = Duration::from_secs(5);
const HEIGHT: f32 = 46.0;
const BUTTON_HEIGHT: f32 = 34.0;
const EDGE: f32 = 6.0;
const TEXT_MARGIN: f32 = 18.0;
const BUTTON_PADDING: f32 = 17.0;
const WINDOW_GAP: f32 = 24.0;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ToastEvent {
    /// The user wants what the button says.
    Used,
    Gone,
}

#[derive(Clone, Debug)]
pub struct Toast {
    text: String,
    /// What the button says, if there is one.
    button: Option<&'static str>,
    ends_at: Instant,
    /// Where the message was drawn, which keeps the pointer from what is below.
    pub place: Option<Rect>,
}

impl Toast {
    pub fn new(text: impl Into<String>, button: Option<&'static str>) -> Self {
        Self {
            text: text.into(),
            button,
            ends_at: Instant::now() + SHOWN_FOR,
            place: None,
        }
    }

    /// Draws the message over the bottom of an area.
    pub fn show(&mut self, ui: &mut Ui, style: &Style, area: Rect) -> Option<ToastEvent> {
        let text_width = ui.text.measure(&self.text, style.bold()).width.ceil();
        let label_width = self
            .button
            .map(|label| ui.text.measure(label, style.bold()).width.ceil() + BUTTON_PADDING * 2.0 + EDGE);
        let ends = TEXT_MARGIN * 2.0 + BUTTON_HEIGHT + EDGE;
        let wanted = text_width + label_width.unwrap_or_default() + ends;
        let size = Size::new(wanted.min(area.width - WINDOW_GAP * 2.0), HEIGHT);
        let x = (area.center().x - size.width / 2.0).round();
        let place = Rect::new(x, area.bottom() - WINDOW_GAP - HEIGHT, size.width, HEIGHT);
        self.place = Some(place);
        let radius = HEIGHT / 2.0;
        style.shadow(ui, place, radius);
        ui.canvas.fill_rounded(place, radius, style.palette.popover);
        ui.canvas
            .stroke_rounded(place, radius, 1.0, style.palette.popover_border);
        ui.describe_text(place, PartKind::Text, &self.text);

        let mut event = None;
        let top = place.y + EDGE;
        let close = Rect::new(place.right() - EDGE - BUTTON_HEIGHT, top, BUTTON_HEIGHT, BUTTON_HEIGHT);
        if symbol_button(ui, style, Id::new("toast-close"), close, "window-close-symbolic", false).is_clicked {
            event = Some(ToastEvent::Gone);
        }
        let mut end = close.x - EDGE;
        if let (Some(label), Some(width)) = (self.button, label_width) {
            let width = width - EDGE;
            let use_place = Rect::new(end - width, top, width, BUTTON_HEIGHT);
            end = use_place.x - EDGE;
            if button(ui, style, Id::new("toast-use"), use_place, label, ButtonKind::Normal).is_clicked {
                event = Some(ToastEvent::Used);
            }
        }
        let text = Rect::new(place.x + TEXT_MARGIN, place.y, end - place.x - TEXT_MARGIN, HEIGHT);
        ui.text.draw(ui.canvas, &self.text, text, style.bold());
        let now = ui.input.now;
        // A message stays as long as the user points at it.
        if ui.pointer_in(place).is_some() {
            self.ends_at = self.ends_at.max(now + SHOWN_FOR);
        }
        if now >= self.ends_at {
            event = event.or(Some(ToastEvent::Gone));
        }
        ui.redraw_after(self.ends_at.saturating_duration_since(now));
        event
    }
}
