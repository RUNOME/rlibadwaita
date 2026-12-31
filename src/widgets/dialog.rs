//! Dialogs with their answers in the title bar and rows below.

use rtk::{
    Align, Rect, Size,
    reader::PartKind,
    window::{Id, Keysym, Modifiers, Ui},
};

use super::{ButtonKind, Page, ScrollArea, Style, button, button::disabled_button, symbol_button};

const WIDTH: f32 = 460.0;
const EDGE_GAP: f32 = 20.0;
/// Small windows need their space for the rows.
const SMALL_EDGE_GAP: f32 = 6.0;
const SMALL_WINDOW: f32 = 480.0;
const RADIUS: f32 = 15.0;
const BAR_HEIGHT: f32 = 46.0;
const BAR_MARGIN: f32 = 6.0;
const BUTTON_HEIGHT: f32 = 34.0;
/// Beside the text of a button.
const BUTTON_PADDING: f32 = 17.0;
const CLOSE_SIZE: f32 = 24.0;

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

/// How much space a dialog has and leaves beside its rows.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SheetRoom {
    pub width: f32,
    pub margin: f32,
}

impl SheetRoom {
    /// For pages with many groups.
    pub const WIDE: Self = Self {
        width: 640.0,
        margin: 54.0,
    };
    /// For a few rows about one thing.
    pub const NARROW: Self = Self {
        width: 480.0,
        margin: 17.0,
    };
}

/// The title bar of a dialog whose changes count at once, so that it can only be closed.
#[derive(Clone, Copy, Debug)]
pub struct SheetBar<'a> {
    pub title: &'a str,
    pub room: SheetRoom,
    /// The symbol of a button at the start of the bar.
    pub start: Option<&'a str>,
    /// The symbol of a button beside the one that closes the dialog.
    pub end: Option<&'a str>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SheetEvent {
    Closed,
    Start,
    End,
}

#[derive(Debug, Default)]
pub struct Dialog {
    /// Is missing for the usual width.
    width: Option<f32>,
    /// How much space the rows took the last time.
    height: f32,
    scroll: ScrollArea,
}

/// What the rows of a dialog say.
struct Shown<T> {
    result: T,
    is_submitted: bool,
    is_dismissed: bool,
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

/// Draws the title bar of a dialog that can only be closed and returns what its buttons do.
fn draw_sheet_bar(ui: &mut Ui, style: &Style, place: Rect, bar: SheetBar) -> Option<SheetEvent> {
    let title = Rect::new(
        place.x + BAR_HEIGHT,
        place.y,
        place.width - BAR_HEIGHT * 2.0,
        place.height,
    );
    ui.text
        .draw(ui.canvas, bar.title, title, style.bold().align(Align::Center));
    let top = place.y + BAR_MARGIN;
    let square = |x: f32| Rect::new(x, top, BUTTON_HEIGHT, BUTTON_HEIGHT);
    let mut event = None;
    if let Some(symbol) = bar.start {
        let place = square(place.x + BAR_MARGIN);
        if symbol_button(ui, style, Id::new("sheet-start"), place, symbol, false).is_clicked {
            event = Some(SheetEvent::Start);
        }
    }
    let close = square(place.right() - BAR_MARGIN - BUTTON_HEIGHT);
    if let Some(symbol) = bar.end {
        let place = square(close.x - BAR_MARGIN - BUTTON_HEIGHT);
        if symbol_button(ui, style, Id::new("sheet-end"), place, symbol, false).is_clicked {
            event = Some(SheetEvent::End);
        }
    }
    let id = Id::new("sheet-close");
    let response = ui.control(id, close);
    ui.describe(id, close, PartKind::Button, "Close");
    let circle = Rect::centered_at(close.center(), Size::new(CLOSE_SIZE, CLOSE_SIZE));
    let radius = CLOSE_SIZE / 2.0;
    let color = style.control_color(response, style.palette.control);
    ui.canvas.fill_rounded(circle, radius, color);
    style.symbol(ui, "window-close-symbolic", circle, style.palette.text);
    style.focus_ring(ui, response, circle, radius);
    if response.is_clicked {
        event = Some(SheetEvent::Closed);
    }
    event
}

impl Dialog {
    /// Darkens the window, draws the empty dialog and returns the places of its bar and its rows.
    fn draw_frame(&self, ui: &mut Ui, style: &Style, title: &str, width: f32) -> (Rect, Rect) {
        let area = ui.area;
        Style::shade(ui);
        let is_small = area.width.min(area.height) < SMALL_WINDOW;
        let gap = if is_small { SMALL_EDGE_GAP } else { EDGE_GAP };
        let size = Size::new(
            width.min(area.width - gap * 2.0),
            (BAR_HEIGHT + self.height).min(area.height - gap * 2.0),
        );
        let rect = Rect::centered_at(area.center(), size);
        let rect = Rect::new(rect.x.round(), rect.y.round(), rect.width, rect.height);
        style.shadow(ui, rect, RADIUS);
        ui.canvas.fill_rounded(rect, RADIUS, style.palette.window);
        ui.canvas
            .stroke_rounded(rect, RADIUS, 1.0, style.palette.popover_border);
        ui.describe(Id::new("dialog"), rect, PartKind::Dialog, title);
        rect.split_top(BAR_HEIGHT)
    }

    fn show_rows<T>(
        &mut self,
        ui: &mut Ui,
        style: &Style,
        body: Rect,
        margin: f32,
        rows: impl FnOnce(&mut Page) -> T,
    ) -> Shown<T> {
        let shown_height = self.height;
        let (shown, height, wanted) = self.scroll.show(ui, style, body, shown_height, |ui, content| {
            let mut page = Page::in_dialog(ui, style, content, margin);
            let result = rows(&mut page);
            let shown = Shown {
                result,
                is_submitted: page.is_submitted(),
                is_dismissed: page.is_dismissed(),
            };
            let wanted = page.wanted_row().map(|row| (row.y - content.y, row.height));
            (shown, page.height(), wanted)
        });
        if let Some((top, height)) = wanted {
            self.scroll.reveal(top, height, body.height);
        }
        // The height is known only after drawing, so a change needs another look.
        if height != shown_height {
            self.height = height;
            ui.refresh();
        }
        shown
    }

    pub fn with_width(width: f32) -> Self {
        Self {
            width: Some(width),
            ..Self::default()
        }
    }

    /// Draws the dialog last, over everything else, and returns what the rows and the user say.
    pub fn show<T>(
        &mut self,
        ui: &mut Ui,
        style: &Style,
        bar: DialogBar,
        rows: impl FnOnce(&mut Page) -> T,
    ) -> (T, Option<DialogEvent>) {
        const MARGIN: f32 = 14.0;
        let (top, body) = self.draw_frame(ui, style, bar.title, self.width.unwrap_or(WIDTH));
        let mut event = draw_bar(ui, style, top, bar);
        let shown = self.show_rows(ui, style, body, MARGIN, rows);
        // Enter works without a field too, for which no control may have used it.
        let is_entered = [Keysym::Return, Keysym::KP_Enter]
            .into_iter()
            .any(|key| ui.shortcut(Modifiers::NONE, key));
        if shown.is_dismissed || ui.shortcut(Modifiers::NONE, Keysym::Escape) {
            event = Some(DialogEvent::Cancelled);
        } else if bar.is_ready && (shown.is_submitted || is_entered) {
            event = Some(DialogEvent::Accepted);
        }
        (shown.result, event)
    }

    /// Draws a dialog that can only be closed last, over everything else.
    pub fn show_sheet<T>(
        &mut self,
        ui: &mut Ui,
        style: &Style,
        bar: SheetBar,
        rows: impl FnOnce(&mut Page) -> T,
    ) -> (T, Option<SheetEvent>) {
        let (top, body) = self.draw_frame(ui, style, bar.title, bar.room.width);
        let mut event = draw_sheet_bar(ui, style, top, bar);
        let shown = self.show_rows(ui, style, body, bar.room.margin, rows);
        if shown.is_dismissed || ui.shortcut(Modifiers::NONE, Keysym::Escape) {
            event = Some(SheetEvent::Closed);
        }
        (shown.result, event)
    }

    /// Shows the rows from the top again, for a dialog that goes to other rows.
    pub fn scroll_to_top(&mut self) {
        self.scroll.scroll_to(0.0);
    }
}
