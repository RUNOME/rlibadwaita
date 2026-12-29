//! The field and buttons that go through the places where a text is found.

use rtk::{
    Rect,
    window::{Id, Ui},
};

use super::{FieldEvent, Style, TextField, symbol_button};

const BAR_HEIGHT: f32 = 46.0;
const PADDING: f32 = 6.0;
const FIELD_WIDTH: f32 = 220.0;
const FIELD: &str = "find field";

/// What the user wants from a search.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FindEvent {
    Find { is_backward: bool },
    Changed,
    Dismissed,
}

#[derive(Debug, Default)]
pub struct FindField {
    wanted: TextField,
    /// Whether Enter goes to the place before instead of the next one.
    is_backward: bool,
    pub is_missing: bool,
}

impl FindField {
    /// Makes a field that starts at the end, for text where the newest part matters most.
    pub fn backward() -> Self {
        Self {
            is_backward: true,
            ..Self::default()
        }
    }

    pub fn text(&self) -> &str {
        self.wanted.text()
    }

    /// Gives the field the keyboard, with the selected text in it if that is a single line.
    pub fn open(&mut self, ui: &mut Ui, selected: Option<String>) {
        self.is_missing = false;
        let selected = selected.filter(|text| !text.contains('\n'));
        let text = selected.unwrap_or_else(|| self.wanted.text().to_owned());
        self.wanted.set_text(text);
        ui.focus(Id::new(FIELD));
    }

    pub fn has_focus(&self, ui: &Ui) -> bool {
        ui.has_focus(Id::new(FIELD))
    }

    /// Returns the space for controls in a bar at the top of an area, and the rest of the area.
    pub fn bar(area: Rect) -> (Rect, Rect) {
        let (bar, rest) = area.split_top(BAR_HEIGHT);
        (bar.inset(PADDING), rest)
    }

    /// Takes the space for the next control from the left side of a bar.
    pub fn place(left: &mut Rect, width: f32) -> Rect {
        let (place, rest) = left.split_left(width);
        (_, *left) = rest.split_left(PADDING);
        place
    }

    /// Draws the field and its buttons, and leaves the rest of the bar for other controls.
    pub fn show(&mut self, ui: &mut Ui, style: &Style, left: &mut Rect) -> Option<FindEvent> {
        let field = Id::new(FIELD);
        let place = Self::place(left, FIELD_WIDTH);
        let mut result = self
            .wanted
            .show(ui, style, field, place, "Find")
            .map(|event| match event {
                FieldEvent::Submitted => FindEvent::Find {
                    is_backward: self.is_backward != ui.input.modifiers.is_shift,
                },
                FieldEvent::Dismissed => FindEvent::Dismissed,
                FieldEvent::Changed => FindEvent::Changed,
            });
        for (symbol, is_backward) in [("go-up-symbolic", true), ("go-down-symbolic", false)] {
            let place = Self::place(left, left.height);
            let button = symbol_button(ui, style, Id::new((FIELD, is_backward)), place, symbol, false);
            if button.is_clicked {
                result = Some(FindEvent::Find { is_backward });
                ui.focus(field);
            }
        }
        if result == Some(FindEvent::Changed) {
            self.is_missing = false;
        }
        result
    }

    /// Says that nothing was found, if that is so.
    pub fn show_result(&self, ui: &mut Ui, style: &Style, left: Rect) {
        if self.is_missing {
            ui.text.draw(ui.canvas, "Not found", left, style.small());
        }
    }
}
