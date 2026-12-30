//! Puts headings and rows of settings under each other.

use rtk::{
    Align, Rect, Size,
    reader::PartKind,
    window::{Id, Ui},
};

use super::{
    ButtonKind, FieldEvent, HEADING_HEIGHT, RowContent, Style, TextField, button, card, heading, list_row, slider,
    switch,
};

pub const PAGE_MARGIN: f32 = 24.0;
const MAX_WIDTH: f32 = 620.0;
/// More than any page needs.
const MAX_HEIGHT: f32 = 100_000.0;
const GAP: f32 = 12.0;
const SLIDER_WIDTH: f32 = 220.0;
const BUTTON_HEIGHT: f32 = 32.0;
const MARK_SIZE: f32 = 16.0;
const NOTE_LINES: usize = 4;
const MESSAGE_SYMBOL_SIZE: f32 = 96.0;
/// Share of a row that its value may take.
const VALUE_SHARE: f32 = 0.55;

pub struct Page<'a, 'b> {
    pub ui: &'a mut Ui<'b>,
    pub style: &'a Style,
    /// What is still free below.
    rest: Rect,
    top: f32,
    rows: std::vec::IntoIter<Rect>,
    /// Keeps apart rows with the same title in different groups.
    group_title: String,
}

/// A button at the end of a row.
#[derive(Clone, Copy, Debug)]
pub struct RowButton<'a> {
    pub label: &'a str,
    pub kind: ButtonKind,
    pub width: f32,
}

impl<'a, 'b> Page<'a, 'b> {
    /// Starts at the top of an area, in a column that is easy to read.
    pub fn new(ui: &'a mut Ui<'b>, style: &'a Style, area: Rect) -> Self {
        let width = (area.width - PAGE_MARGIN * 2.0).min(MAX_WIDTH);
        let x = area.x + (area.width - width) / 2.0;
        Self {
            ui,
            style,
            // The scroll area cuts off what does not fit, and the height is known only after drawing.
            rest: Rect::new(x, area.y + GAP, width, MAX_HEIGHT),
            top: area.y,
            rows: Vec::new().into_iter(),
            group_title: String::new(),
        }
    }

    /// Returns how much of the area was used.
    pub fn height(&self) -> f32 {
        self.rest.y - self.top + PAGE_MARGIN
    }

    /// Takes free space for something special.
    pub fn space(&mut self, height: f32) -> Rect {
        let (place, rest) = self.rest.split_top(height);
        (_, self.rest) = rest.split_top(GAP);
        place
    }

    /// Takes a line of free space and splits it into equal places next to each other.
    pub fn columns(&mut self, count: usize, height: f32) -> Vec<Rect> {
        let line = self.space(height);
        let gaps = count.saturating_sub(1) as f32 * GAP;
        let width = (line.width - gaps) / count.max(1) as f32;
        let place = |index: usize| Rect::new(line.x + index as f32 * (width + GAP), line.y, width, height);
        (0..count).map(place).collect()
    }

    /// Returns whether something in the page can be seen now.
    pub fn is_visible(&self, place: Rect) -> bool {
        self.ui.is_visible(place)
    }

    /// Starts a group of rows, with a heading unless it is empty.
    pub fn group(&mut self, title: &str, row_count: usize) {
        if !title.is_empty() {
            self.rest = heading(self.ui, self.style, self.rest, title);
        }
        let (rows, rest) = card(self.ui, self.style, self.rest, row_count);
        self.rows = rows.into_iter();
        self.group_title = title.to_owned();
        (_, self.rest) = rest.split_top(GAP);
    }

    /// Shows a heading over something other than rows.
    pub fn title(&mut self, text: &str) {
        self.rest = heading(self.ui, self.style, self.rest, text);
    }

    fn id(&self, kind: &str, title: &str) -> Id {
        Id::new((kind, &self.group_title, title))
    }

    pub fn note(&mut self, text: &str) {
        let style = self.style.small();
        let height = self.ui.text.paragraph_height(text, style, self.rest.width, NOTE_LINES);
        let place = self.space(height);
        self.ui
            .text
            .draw_paragraph(self.ui.canvas, text, place, style, NOTE_LINES);
        self.ui.describe_text(place, PartKind::Text, text);
    }

    /// Shows a text in the middle of a page that has nothing else.
    pub fn message(&mut self, symbol: &str, title: &str, text: &str) {
        (_, self.rest) = self.rest.split_top(HEADING_HEIGHT);
        let place = self.space(MESSAGE_SYMBOL_SIZE);
        let size = Size::new(MESSAGE_SYMBOL_SIZE, MESSAGE_SYMBOL_SIZE);
        let picture = Rect::centered_at(place.center(), size);
        self.ui.describe_text(place, PartKind::Heading, title);
        self.ui.describe_text(place, PartKind::Text, text);
        self.style
            .picture(self.ui, symbol, picture, Some(self.style.palette.dim_text));
        let place = self.space(HEADING_HEIGHT * 2.0);
        let title_style = self.style.title().align(Align::Center);
        self.ui.text.draw(self.ui.canvas, title, place, title_style);
        let place = self.space(HEADING_HEIGHT * 2.0);
        let text_style = self.style.text().align(Align::Center);
        self.ui
            .text
            .draw_paragraph(self.ui.canvas, text, place, text_style, NOTE_LINES);
    }

    /// Draws the next row of the group and returns its inside.
    pub fn row(&mut self, content: RowContent) -> Rect {
        let inside = self.control_row(content);
        self.describe_row(inside, content, "");
        inside
    }

    /// Tells screen readers what a row without a control says.
    fn describe_row(&mut self, row: Rect, content: RowContent, value: &str) {
        let parts = [content.title, value, content.subtitle];
        let said: Vec<&str> = parts.into_iter().filter(|part| !part.is_empty()).collect();
        self.ui.describe_text(row, PartKind::Text, &said.join(", "));
    }

    /// Draws a row whose control has the title of the row as its name.
    fn control_row(&mut self, content: RowContent) -> Rect {
        let row = self.rows.next().unwrap_or_default();
        list_row(self.ui, self.style, row, content)
    }

    /// Draws a row with a switch and returns whether the user flipped it.
    pub fn switch(&mut self, content: RowContent, is_on: bool) -> bool {
        self.switch_named(content.title, content, is_on)
    }

    /// Draws a row with a switch in a group where titles may appear twice.
    pub fn switch_named(&mut self, name: &str, content: RowContent, is_on: bool) -> bool {
        let row = self.rows.next().unwrap_or_default();
        let inside = Rect::new(row.x, row.y, row.width - GAP, row.height);
        let switch_id = self.id("switch", name);
        self.ui.name_next(content.title);
        let is_flipped = switch(self.ui, self.style, switch_id, inside, is_on);
        let row_id = self.id("row", name);
        let response = self.ui.sense(row_id, row);
        list_row(self.ui, self.style, row, content);
        is_flipped || response.is_clicked
    }

    /// Draws a row with a slider and returns the value the user chose from 0 to 1.
    pub fn slider(&mut self, content: RowContent, value: f32) -> Option<f32> {
        let inside = self.control_row(content);
        let width = SLIDER_WIDTH.min(inside.width * VALUE_SHARE);
        let place = Rect::new(inside.right() - width, inside.y, width, inside.height);
        let slider_id = self.id("slider", content.title);
        self.ui.name_next(content.title);
        slider(self.ui, self.style, slider_id, place, value)
    }

    /// Draws a row with a field for text and returns what the user did in it.
    pub fn field(&mut self, content: RowContent, field: &mut TextField, hint: &str) -> Option<FieldEvent> {
        let inside = self.control_row(content);
        let width = inside.width * VALUE_SHARE;
        let top = inside.center().y - BUTTON_HEIGHT / 2.0;
        let place = Rect::new(inside.right() - width, top, width, BUTTON_HEIGHT);
        let field_id = self.id("field", content.title);
        self.ui.name_next(content.title);
        field.show(self.ui, self.style, field_id, place, hint)
    }

    /// Draws a row with a text at its end.
    pub fn value(&mut self, content: RowContent, value: &str) {
        let inside = self.control_row(content);
        self.describe_row(inside, content, value);
        self.end_text(inside, value);
    }

    fn end_text(&mut self, inside: Rect, value: &str) {
        let width = inside.width * VALUE_SHARE;
        let place = Rect::new(inside.right() - width, inside.y, width, inside.height);
        let style = rtk::TextStyle {
            color: self.style.palette.dim_text,
            ..self.style.text().align(Align::End)
        };
        self.ui.text.draw(self.ui.canvas, value, place, style);
    }

    /// Draws a row that leads to more choices and returns whether it was used.
    pub fn choice(&mut self, content: RowContent, value: &str) -> bool {
        self.choice_with_room(content, value).0
    }

    /// Draws a row that leads to more choices and returns whether it was used, with the space before its arrow.
    pub fn choice_with_room(&mut self, content: RowContent, value: &str) -> (bool, Rect) {
        let row = self.rows.next().unwrap_or_default();
        let id = self.id("choice", content.title);
        let control = self.ui.control(id, row);
        let detail = [value, content.subtitle].join(" ");
        self.ui
            .describe_more(id, row, PartKind::Button, content.title, detail.trim());
        let color = self.style.control_color(control, rtk::Color::TRANSPARENT);
        self.ui.canvas.fill_rounded(row, GAP, color);
        self.style.focus_ring(self.ui, control, row, GAP);
        let inside = list_row(self.ui, self.style, row, content);
        let arrow = Rect::new(inside.right() - MARK_SIZE, inside.y, MARK_SIZE, inside.height);
        self.style
            .symbol(self.ui, "go-next-symbolic", arrow, self.style.palette.dim_text);
        let (text, _) = inside.split_left(inside.width - MARK_SIZE - GAP);
        self.end_text(text, value);
        (control.is_clicked, text)
    }

    /// Draws a row that is one of several choices and returns whether it was picked.
    pub fn option(&mut self, content: RowContent, is_chosen: bool) -> bool {
        let row = self.rows.next().unwrap_or_default();
        let option_id = self.id("option", content.title);
        let control = self.ui.control(option_id, row);
        let kind = PartKind::Choice(is_chosen);
        self.ui
            .describe_more(option_id, row, kind, content.title, content.subtitle);
        let color = self.style.control_color(control, rtk::Color::TRANSPARENT);
        self.ui.canvas.fill_rounded(row, GAP, color);
        self.style.focus_ring(self.ui, control, row, GAP);
        let inside = list_row(self.ui, self.style, row, content);
        if is_chosen {
            let mark = Rect::new(inside.right() - MARK_SIZE, inside.y, MARK_SIZE, inside.height);
            self.style
                .symbol(self.ui, "object-select-symbolic", mark, self.style.palette.text);
        }
        control.is_clicked && !is_chosen
    }

    /// Draws a row with buttons at its end and returns which one was used.
    pub fn buttons(&mut self, name: &str, content: RowContent, buttons: &[RowButton]) -> Option<usize> {
        let row = self.rows.next().unwrap_or_default();
        self.describe_row(row, content, "");
        let mut end = row.right() - GAP;
        let mut used = None;
        for (index, wanted) in buttons.iter().enumerate().rev() {
            let center_y = row.center().y;
            let size = Size::new(wanted.width, BUTTON_HEIGHT);
            let place = Rect::new(end - size.width, center_y - size.height / 2.0, size.width, size.height);
            end = place.x - GAP / 2.0;
            let id = Id::new(("row button", name, index));
            self.ui.name_next(&format!("{} {}", wanted.label, content.title));
            if button(self.ui, self.style, id, place, wanted.label, wanted.kind).is_clicked {
                used = Some(index);
            }
        }
        let text = Rect::new(row.x, row.y, end - row.x, row.height);
        list_row(self.ui, self.style, text, content);
        used
    }
}
