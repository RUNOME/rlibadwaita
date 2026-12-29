//! The bar at the top of a window with its title and buttons.

use rtk::{
    Align, Point, Rect, Size,
    window::{Id, Request, Response, Ui},
};

use super::{Style, button::symbol_button};

const HEIGHT: f32 = 47.0;
const BUTTON_SIZE: f32 = 34.0;
const GAP: f32 = 6.0;
const CLOSE_CIRCLE_SIZE: f32 = 24.0;
const TITLE_GAP: f32 = 12.0;
const INACTIVE_TITLE_OPACITY: f32 = 0.5;

/// Places buttons from both ends, then the title in what is left.
pub struct HeaderBar {
    bar: Rect,
    start: f32,
    end: f32,
}

impl HeaderBar {
    pub const HEIGHT: f32 = HEIGHT;
    pub const BUTTON_SIZE: f32 = BUTTON_SIZE;

    /// Draws the bar at the top of an area and returns it with the rest of the area.
    pub fn new(ui: &mut Ui, style: &Style, area: Rect, has_close_button: bool) -> (Self, Rect) {
        let (bar, rest) = area.split_top(HEIGHT);
        let mut header = Self {
            bar,
            start: bar.x + GAP,
            end: bar.right() - GAP,
        };
        if has_close_button && !ui.window.is_fullscreen {
            header.close_button(ui, style);
        }
        (header, rest)
    }

    fn close_button(&mut self, ui: &mut Ui, style: &Style) {
        let rect = self.place_end(BUTTON_SIZE);
        // The close button is not a stop for the Tab key, because Alt+F4 does the same.
        let response = ui.sense(Id::new("window-close"), rect);
        let circle = Rect::centered_at(rect.center(), Size::new(CLOSE_CIRCLE_SIZE, CLOSE_CIRCLE_SIZE));
        let color = style.control_color(response, style.palette.control);
        ui.canvas.fill_rounded(circle, CLOSE_CIRCLE_SIZE / 2.0, color);
        style.symbol(ui, "window-close-symbolic", circle, style.palette.text);
        if response.is_clicked {
            ui.request(Request::Close);
        }
    }

    fn centered(&self, x: f32, width: f32) -> Rect {
        Rect::new(x, self.bar.y + (HEIGHT - BUTTON_SIZE) / 2.0, width, BUTTON_SIZE)
    }

    /// Reserves space for a control at the start.
    pub fn place_start(&mut self, width: f32) -> Rect {
        let rect = self.centered(self.start, width);
        self.start += width + GAP;
        rect
    }

    /// Reserves space for a control at the end.
    pub fn place_end(&mut self, width: f32) -> Rect {
        self.end -= width;
        let rect = self.centered(self.end, width);
        self.end -= GAP;
        rect
    }

    pub fn start_button(&mut self, ui: &mut Ui, style: &Style, name: &str, symbol: &str) -> Response {
        let rect = self.place_start(BUTTON_SIZE);
        symbol_button(ui, style, Id::new(name), rect, symbol, false)
    }

    pub fn end_button(&mut self, ui: &mut Ui, style: &Style, name: &str, symbol: &str) -> Response {
        let rect = self.place_end(BUTTON_SIZE);
        symbol_button(ui, style, Id::new(name), rect, symbol, false)
    }

    /// Returns what is left between the buttons.
    pub fn free_area(&self) -> Rect {
        self.centered(self.start, (self.end - self.start).max(0.0))
    }

    /// Draws the title in the middle of the bar and lets the free space move the window.
    pub fn finish(self, ui: &mut Ui, style: &Style, title: &str, subtitle: Option<&str>) {
        let taken = (self.start - self.bar.x).max(self.bar.right() - self.end) + TITLE_GAP;
        let width = (self.bar.width - taken * 2.0).max(0.0);
        let area = Rect::new(self.bar.x + taken, self.bar.y, width, self.bar.height);
        let is_active = ui.window.is_active;
        let fade = |mut text: rtk::TextStyle| {
            if !is_active {
                text.color = text.color.with_opacity(INACTIVE_TITLE_OPACITY);
            }
            text.align(Align::Center)
        };
        match subtitle {
            Some(subtitle) => {
                const TITLE_SHARE: f32 = 0.55;
                let (top, bottom) = area.inset(GAP).split_top((HEIGHT - GAP * 2.0) * TITLE_SHARE);
                ui.text.draw(ui.canvas, title, top, fade(style.bold()));
                ui.text.draw(ui.canvas, subtitle, bottom, fade(style.small()));
            }
            None => ui.text.draw(ui.canvas, title, area, fade(style.bold())),
        }
        self.move_window(ui);
    }

    /// Lets the free space of the bar move the window, for bars without a title.
    pub fn move_window(&self, ui: &mut Ui) {
        let response = ui.sense(Id::new(("window-bar", self.bar.x.to_bits())), self.bar);
        if response.is_double_clicked {
            ui.request(Request::ToggleMaximize);
        } else if response.pressed.is_some() {
            ui.request(Request::Move);
        }
        if let Some(Point { x, y }) = response.menu_at {
            ui.request(Request::ShowMenu(Point::new(x, y)));
        }
    }
}
