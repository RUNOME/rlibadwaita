//! Shows every control once.

use rlibadwaita::widgets::{
    Answer, ButtonKind, FieldEvent, HEADING_HEIGHT, HeaderBar, Menu, MenuItem, Question, ROW_HEIGHT, RowContent,
    ScrollArea, Style, StyleWatch, TabAction, TextField, button, card, heading, list_row, slider, switch, tab_bar,
};
use rtk::{
    Color, Rect, Size,
    window::{App, Id, Keysym, Modifiers, Request, Ui, WindowError, WindowOptions, run},
};

/// The width of a switch with the space before it.
const SWITCH_SPACE: f32 = 58.0;
const MARGIN: f32 = 18.0;
const FIELD_HEIGHT: f32 = 36.0;
const LIST_LENGTH: usize = 12;

#[derive(Clone, Copy, PartialEq)]
enum Action {
    Copy,
    Ask,
    Cancel,
    Quit,
}

struct Gallery {
    style: StyleWatch,
    field: TextField,
    scroll: ScrollArea,
    menu: Menu<()>,
    is_asking: bool,
    switches: [bool; LIST_LENGTH],
    level: f32,
    tab: usize,
}

impl Gallery {
    fn act(&mut self, action: Action, ui: &mut Ui) {
        self.is_asking = action == Action::Ask;
        match action {
            Action::Copy => ui.request(Request::Copy(self.field.text().to_owned())),
            Action::Quit => ui.request(Request::Close),
            Action::Ask | Action::Cancel => {}
        }
        ui.refresh();
    }

    fn content(&mut self, ui: &mut Ui, style: &Style) {
        let area = ui.area;
        let (mut header, rest) = HeaderBar::new(ui, style, area, true);
        let menu_place = header.free_area();
        if header.start_button(ui, style, "menu", "open-menu-symbolic").is_clicked {
            self.menu
                .toggle_below((), Rect::new(menu_place.x, menu_place.y, 0.0, menu_place.height));
        }
        header.finish(ui, style, "Gallery", Some("All controls"));
        let titles = ["First", "Second"].map(str::to_owned);
        let (rest, action) = tab_bar(ui, style, rest, &titles, self.tab);
        if let Some(TabAction::Select(tab)) = action {
            self.tab = tab;
        }
        let inside = rest.inset(MARGIN);
        let (top, rest) = inside.split_top(FIELD_HEIGHT);
        let (left, right) = top.split_left(top.width / 2.0);
        let field = Id::new("field");
        if self.field.show(ui, style, field, left, "Type here") == Some(FieldEvent::Submitted) {
            self.is_asking = true;
        }
        let (_, right) = right.split_left(MARGIN);
        let ask = button(ui, style, Id::new("ask"), right, "Ask", ButtonKind::Suggested);
        if ask.is_clicked {
            self.act(Action::Ask, ui);
        }
        let (level, rest) = rest.split_top(FIELD_HEIGHT);
        if let Some(value) = slider(ui, style, Id::new("level"), level, self.level) {
            self.level = value;
        }
        let height = MARGIN + HEADING_HEIGHT + LIST_LENGTH as f32 * ROW_HEIGHT;
        let Self { scroll, switches, .. } = self;
        scroll.show(ui, style, rest, height, |ui, content| {
            let below = heading(ui, style, content, "Switches");
            let (rows, _) = card(ui, style, below, LIST_LENGTH);
            for (index, row) in rows.into_iter().enumerate() {
                let content = RowContent {
                    symbol: Some("preferences-system-symbolic"),
                    title: &format!("Setting {}", index + 1),
                    subtitle: if index % 2 == 0 { "What it does" } else { "" },
                    ..RowContent::default()
                };
                let id = Id::new(("switch", index));
                let end = Rect::new(row.x, row.y, row.width - MARGIN, row.height);
                if switch(ui, style, id, end, switches[index]) {
                    switches[index] = !switches[index];
                }
                list_row(ui, style, row, content, SWITCH_SPACE);
            }
        });
    }
}

impl App for Gallery {
    fn title(&self) -> String {
        "Gallery".to_owned()
    }

    fn background(&self) -> Color {
        self.style.style().palette.window
    }

    fn show(&mut self, ui: &mut Ui) {
        let style = self.style.style();
        if ui.shortcut(Modifiers::CTRL, Keysym::q) {
            ui.request(Request::Close);
        }
        let is_covered = self.menu.is_open() || self.is_asking;
        ui.covered(is_covered, |ui| self.content(ui, &style));
        let items = [
            MenuItem::new("Copy", "Ctrl+C", Action::Copy),
            MenuItem::Line,
            MenuItem::new("Ask", "", Action::Ask),
            MenuItem::new("Not Now", "", Action::Quit).enabled_if(false),
            MenuItem::new("Quit", "Ctrl+Q", Action::Quit),
        ];
        if let Some(action) = self.menu.show(ui, &style, &items) {
            self.act(action, ui);
        }
        if self.is_asking {
            let answers = [
                Answer {
                    label: "Cancel",
                    kind: ButtonKind::Normal,
                    action: Action::Cancel,
                },
                Answer {
                    label: "Quit",
                    kind: ButtonKind::Destructive,
                    action: Action::Quit,
                },
            ];
            let question = Question {
                title: "Quit the Gallery?",
                body: "The text you typed is lost, because this program does not save anything at all.",
                answers: &answers,
            };
            if let Some(action) = question.show(ui, &style) {
                self.act(action, ui);
            }
        }
    }
}

fn main() -> Result<(), WindowError> {
    let options = WindowOptions {
        app_id: "org.runome.Gallery",
        size: Size::new(640.0, 520.0),
        min_size: Size::new(360.0, 300.0),
    };
    run(options, |waker| {
        Ok::<_, std::convert::Infallible>(Gallery {
            style: StyleWatch::start(waker),
            field: TextField::new(""),
            scroll: ScrollArea::default(),
            menu: Menu::default(),
            is_asking: false,
            switches: [false; LIST_LENGTH],
            level: 0.5,
            tab: 0,
        })
    })
}
