//! A dialog with its answers in the title bar and rows below.

use rtk::{
    Align, Color, Rect, Size,
    reader::PartKind,
    window::{Id, Keysym, Modifiers, Ui},
};

use super::{ButtonKind, Page, ScrollArea, Style, button, button::disabled_button};

const WIDTH: f32 = 460.0;
const EDGE_GAP: f32 = 12.0;
const RADIUS: f32 = 15.0;
const BAR_HEIGHT: f32 = 46.0;
const BAR_MARGIN: f32 = 6.0;
const BUTTON_HEIGHT: f32 = 34.0;
/// Beside the text of a button.
const BUTTON_PADDING: f32 = 17.0;
const SHADE_OPACITY: f32 = 0.5;

/// The title bar of a dialog.
#[derive(Clone, Copy, Debug)]
pub struct DialogBar<'a> {
    pub title: &'a str,
    /// The answer that uses what the user entered.
    pub accept: &'a str,
    pub kind: ButtonKind,
    /// Whether the rows hold something that can be used.
    pub is_ready: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DialogEvent {
    Accepted,
    Cancelled,
}

#[derive(Debug, Default)]
pub struct Dialog {
    /// How much space the rows took the last time.
    height: f32,
    scroll: ScrollArea,
}

/// Draws the title bar and returns what its buttons do.
fn draw_bar(ui: &mut Ui, style: &Style, place: Rect, bar: DialogBar) -> Option<DialogEvent> {
    const CANCEL: &str = "Cancel";
    let mut width_of = |label: &str| ui.text.measure(label, style.bold()).width.ceil() + BUTTON_PADDING * 2.0;
    let (cancel_width, accept_width) = (width_of(CANCEL), width_of(bar.accept));
    let top = place.y + BAR_MARGIN;
    let left = Rect::new(place.x + BAR_MARGIN, top, cancel_width, BUTTON_HEIGHT);
    let right = place.right() - BAR_MARGIN - accept_width;
    let right = Rect::new(right, top, accept_width, BUTTON_HEIGHT);
    // The title moves aside when it does not fit in the middle.
    let title_width = ui.text.measure(bar.title, style.bold()).width.ceil();
    let room = (left.right() + BAR_MARGIN, right.x - BAR_MARGIN);
    let title_x = (place.center().x - title_width / 2.0)
        .min(room.1 - title_width)
        .max(room.0);
    let title = Rect::new(title_x, top, (room.1 - title_x).max(0.0), BUTTON_HEIGHT);
    ui.text
        .draw(ui.canvas, bar.title, title, style.bold().align(Align::Start));

    let cancel = button(ui, style, Id::new("dialog-cancel"), left, CANCEL, ButtonKind::Normal);
    if cancel.is_clicked {
        return Some(DialogEvent::Cancelled);
    }
    let accept = Id::new("dialog-accept");
    if !bar.is_ready {
        disabled_button(ui, style, accept, right, bar.accept, bar.kind);
        return None;
    }
    let is_accepted = button(ui, style, accept, right, bar.accept, bar.kind).is_clicked;
    is_accepted.then_some(DialogEvent::Accepted)
}

impl Dialog {
    /// Draws the dialog last, over everything else, and returns what the rows and the user say.
    pub fn show<T>(
        &mut self,
        ui: &mut Ui,
        style: &Style,
        bar: DialogBar,
        rows: impl FnOnce(&mut Page) -> T,
    ) -> (T, Option<DialogEvent>) {
        let area = ui.area;
        ui.canvas.fill(area, Color::BLACK.with_opacity(SHADE_OPACITY));
        let size = Size::new(
            WIDTH.min(area.width - EDGE_GAP * 2.0),
            (BAR_HEIGHT + self.height).min(area.height - EDGE_GAP * 2.0),
        );
        let rect = Rect::centered_at(area.center(), size);
        style.shadow(ui, rect, RADIUS);
        ui.canvas.fill_rounded(rect, RADIUS, style.palette.window);
        ui.canvas
            .stroke_rounded(rect, RADIUS, 1.0, style.palette.popover_border);
        ui.describe(Id::new("dialog"), rect, PartKind::Dialog, bar.title);
        let (top, body) = rect.split_top(BAR_HEIGHT);
        let mut event = draw_bar(ui, style, top, bar);

        let shown_height = self.height;
        let (result, height, is_submitted, is_dismissed) =
            self.scroll.show(ui, style, body, shown_height, |ui, content| {
                let mut page = Page::in_dialog(ui, style, content);
                let result = rows(&mut page);
                (result, page.height(), page.is_submitted(), page.is_dismissed())
            });
        // The height is known only after drawing, so a change needs another look.
        if height != shown_height {
            self.height = height;
            ui.refresh();
        }
        // Enter works without a field too, for which no control may have used it.
        let is_entered = [Keysym::Return, Keysym::KP_Enter]
            .into_iter()
            .any(|key| ui.shortcut(Modifiers::NONE, key));
        if is_dismissed || ui.shortcut(Modifiers::NONE, Keysym::Escape) {
            event = Some(DialogEvent::Cancelled);
        } else if bar.is_ready && (is_submitted || is_entered) {
            event = Some(DialogEvent::Accepted);
        }
        (result, event)
    }
}
