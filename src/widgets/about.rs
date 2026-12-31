//! Tells what a program is and which version runs.

use rtk::{Align, Rect, Size, window::Ui};

use super::{Dialog, SheetBar, SheetEvent, SheetRoom, Style};

const ICON_SIZE: f32 = 128.0;
const NAME_HEIGHT: f32 = 34.0;
const VERSION_WIDTH_ROOM: f32 = 28.0;
const VERSION_HEIGHT: f32 = 30.0;

#[derive(Clone, Copy, Debug)]
pub struct About<'a> {
    pub name: &'a str,
    pub icon: &'a str,
    pub version: &'a str,
    pub summary: &'a str,
}

#[derive(Debug, Default)]
pub struct AboutSheet(Dialog);

impl AboutSheet {
    /// Draws the dialog last, over everything else, and returns whether it was closed.
    pub fn show(&mut self, ui: &mut Ui, style: &Style, about: About) -> bool {
        let bar = SheetBar {
            title: "",
            room: SheetRoom::NARROW,
            start: None,
            end: None,
        };
        let ((), event) = self.0.show_sheet(ui, style, bar, |page| {
            let icon = page.space(ICON_SIZE);
            let icon = Rect::centered_at(icon.center(), Size::new(ICON_SIZE, ICON_SIZE));
            style.picture(page.ui, about.icon, icon, None);
            let name = page.space(NAME_HEIGHT);
            let title = style.title().align(Align::Center);
            page.ui.text.draw(page.ui.canvas, about.name, name, title);
            let line = page.space(VERSION_HEIGHT);
            let text = style.bold().align(Align::Center);
            let width = page.ui.text.measure(about.version, text).width + VERSION_WIDTH_ROOM;
            let pill = Rect::centered_at(line.center(), Size::new(width.ceil(), VERSION_HEIGHT));
            let radius = VERSION_HEIGHT / 2.0;
            page.ui.canvas.fill_rounded(pill, radius, style.palette.control);
            page.ui.text.draw(page.ui.canvas, about.version, pill, text);
            page.explanation(about.summary);
        });
        event == Some(SheetEvent::Closed)
    }
}
