//! Puts headings and rows of settings under each other.

use rtk::{
    Align, Color, Point, Rect, Size,
    reader::PartKind,
    window::{CursorIcon, Id, Ui},
};

use super::{
    ButtonKind, FieldEvent, HEADING_HEIGHT, RowContent, Style, TextField, button, card, heading, list::CARD_RADIUS,
    list::row_inside, list_row, radio_mark, slider, switch, symbol_button, toggle::SWITCH_WIDTH,
};

pub const PAGE_MARGIN: f32 = 24.0;
const MAX_WIDTH: f32 = 620.0;
/// More than any page needs.
const MAX_HEIGHT: f32 = 100_000.0;
const GAP: f32 = 12.0;
/// Between a group and what follows.
const GROUP_GAP: f32 = 24.0;
const DIALOG_TOP: f32 = 12.0;
const DIALOG_BOTTOM: f32 = 23.0;
const SLIDER_WIDTH: f32 = 220.0;
const BUTTON_HEIGHT: f32 = 32.0;
const MARK_SIZE: f32 = 16.0;
const NOTE_LINES: usize = 4;
const MESSAGE_SYMBOL_SIZE: f32 = 96.0;
/// Share of a row that its value may take.
const VALUE_SHARE: f32 = 0.55;
/// The place of what moves a row to another place.
const HANDLE_WIDTH: f32 = 34.0;

pub struct Page<'a, 'b> {
    pub ui: &'a mut Ui<'b>,
    pub style: &'a Style,
    /// What is still free below.
    rest: Rect,
    top: f32,
    rows: std::vec::IntoIter<Rect>,
    /// Keeps apart rows with the same title in different groups.
    group_title: String,
    /// What stays free below everything.
    bottom: f32,
    /// The space that the last thing wants below it.
    gap: f32,
    /// Whether the next field for text gets the keyboard.
    is_focus_wanted: bool,
    /// Whether the chosen row has to be made visible.
    reveals_choice: bool,
    wanted_row: Option<Rect>,
    is_submitted: bool,
    is_dismissed: bool,
}

/// What happened to a row that can be moved.
#[derive(Clone, Copy, Debug)]
pub struct MovableRow {
    pub place: Rect,
    pub is_flipped: bool,
    /// Whether the pointer holds the row to move it.
    pub is_held: bool,
    /// Whether the user wants the menu with the ways to move it.
    pub is_more_wanted: bool,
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
            bottom: PAGE_MARGIN,
            gap: 0.0,
            is_focus_wanted: false,
            reveals_choice: false,
            wanted_row: None,
            is_submitted: false,
            is_dismissed: false,
        }
    }

    /// Starts below the title bar of a dialog.
    pub(super) fn in_dialog(ui: &'a mut Ui<'b>, style: &'a Style, area: Rect, margin: f32) -> Self {
        let width = area.width - margin * 2.0;
        let mut page = Self::new(ui, style, area);
        page.rest = Rect::new(area.x + margin, area.y + DIALOG_TOP, width, MAX_HEIGHT);
        page.bottom = DIALOG_BOTTOM;
        page
    }

    /// Gives the keyboard to the next field for text.
    pub fn focus_next(&mut self) {
        self.is_focus_wanted = true;
    }

    /// Scrolls to the chosen one of the next choices.
    pub fn reveal_choice(&mut self) {
        self.reveals_choice = true;
    }

    /// Returns the row that has to be visible.
    pub(super) fn wanted_row(&self) -> Option<Rect> {
        self.wanted_row
    }

    /// Returns whether the user pressed Enter in a field.
    pub(super) fn is_submitted(&self) -> bool {
        self.is_submitted
    }

    /// Returns whether the user pressed Escape in a field.
    pub(super) fn is_dismissed(&self) -> bool {
        self.is_dismissed
    }

    /// Returns how much of the area was used.
    pub fn height(&self) -> f32 {
        self.rest.y - self.top + self.bottom
    }

    /// Leaves the space that the last thing wants, up to a limit.
    fn skip_gap(&mut self, limit: f32) {
        let gap = std::mem::take(&mut self.gap).min(limit);
        (_, self.rest) = self.rest.split_top(gap);
    }

    /// Takes free space for something special.
    pub fn space(&mut self, height: f32) -> Rect {
        self.skip_gap(GROUP_GAP);
        self.take(height)
    }

    fn take(&mut self, height: f32) -> Rect {
        let (place, rest) = self.rest.split_top(height);
        self.rest = rest;
        self.gap = GAP;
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
        self.skip_gap(GROUP_GAP);
        if !title.is_empty() {
            self.rest = heading(self.ui, self.style, self.rest, title);
        }
        let (rows, rest) = card(self.ui, self.style, self.rest, row_count);
        self.rows = rows.into_iter();
        self.group_title = title.to_owned();
        self.rest = rest;
        self.gap = GROUP_GAP;
    }

    /// Starts a group with a button beside its heading and returns whether the button was used.
    pub fn group_with_button(&mut self, title: &str, row_count: usize, symbol: &str) -> bool {
        const BUTTON_SIZE: f32 = 32.0;
        self.skip_gap(GROUP_GAP);
        let top = self.rest;
        self.group(title, row_count);
        let place = Rect::new(top.right() - BUTTON_SIZE, top.y, BUTTON_SIZE, BUTTON_SIZE);
        let button = self.id("add", title);
        symbol_button(self.ui, self.style, button, place, symbol, false).is_clicked
    }

    /// Starts a group of rows with a text below its heading.
    pub fn explained_group(&mut self, title: &str, text: &str, row_count: usize) {
        const TEXT_GAP: f32 = 12.0;
        self.skip_gap(GROUP_GAP);
        let heading_height = self.style.bold().size.ceil() + TEXT_GAP;
        let place = self.take(heading_height);
        self.ui.text.draw(self.ui.canvas, title, place, self.style.bold());
        self.ui.describe_text(place, PartKind::Heading, title);
        self.gap = 0.0;
        let faded = rtk::TextStyle {
            color: self.style.palette.dim_text,
            ..self.style.text()
        };
        self.paragraph(text, faded);
        self.gap = TEXT_GAP;
        self.group("", row_count);
        title.clone_into(&mut self.group_title);
    }

    /// Fills the only row of a group that has nothing yet.
    pub fn nothing(&mut self, text: &str) {
        let row = self.rows.next().unwrap_or_default();
        let faded = rtk::TextStyle {
            color: self.style.palette.dim_text,
            ..self.style.text().align(Align::Center)
        };
        self.ui.text.draw(self.ui.canvas, text, row, faded);
        self.ui.describe_text(row, PartKind::Text, text);
    }

    /// Shows a heading over something other than rows.
    pub fn title(&mut self, text: &str) {
        self.skip_gap(GROUP_GAP);
        self.rest = heading(self.ui, self.style, self.rest, text);
    }

    fn id(&self, kind: &str, title: &str) -> Id {
        Id::new((kind, &self.group_title, title))
    }

    /// Shows a small text, close to the group above it.
    pub fn note(&mut self, text: &str) {
        self.paragraph(text, self.style.small());
    }

    /// Shows what a dialog is about, in its middle.
    pub fn explanation(&mut self, text: &str) {
        self.paragraph(text, self.style.text().align(Align::Center));
    }

    /// Shows a small text that says what has to change.
    pub fn problem(&mut self, text: &str) {
        let style = rtk::TextStyle {
            color: self.style.palette.error_text,
            ..self.style.small()
        };
        self.paragraph(text, style);
    }

    fn paragraph(&mut self, text: &str, style: rtk::TextStyle) {
        self.skip_gap(GAP);
        let height = self.ui.text.paragraph_height(text, style, self.rest.width, NOTE_LINES);
        let place = self.take(height);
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
        let row = self.rows.next().unwrap_or_default();
        let inside = list_row(self.ui, self.style, row, content, 0.0);
        self.describe_row(inside, content, "");
        inside
    }

    /// Tells screen readers what a row without a control says.
    fn describe_row(&mut self, row: Rect, content: RowContent, value: &str) {
        let parts = [content.title, value, content.subtitle];
        let said: Vec<&str> = parts.into_iter().filter(|part| !part.is_empty()).collect();
        self.ui.describe_text(row, PartKind::Text, &said.join(", "));
    }

    /// Draws a row whose control has the title of the row as its name, and returns the space for the control.
    fn control_row(&mut self, content: RowContent, wanted_width: f32) -> Rect {
        let row = self.rows.next().unwrap_or_default();
        let width = wanted_width.min(row_inside(row).width * VALUE_SHARE);
        let inside = list_row(self.ui, self.style, row, content, width + GAP);
        Rect::new(inside.right() - width, inside.y, width, inside.height)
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
        list_row(self.ui, self.style, row, content, SWITCH_WIDTH + GAP);
        is_flipped || response.is_clicked
    }

    /// Draws a row with a switch and a button for more, and returns whether each of them was used.
    pub fn switch_with_more(&mut self, name: &str, content: RowContent, is_on: bool) -> (bool, bool) {
        const MORE_SIZE: f32 = 34.0;
        let row = self.rows.next().unwrap_or_default();
        let more = Rect::new(
            row.right() - GAP - MORE_SIZE,
            row.center().y - MORE_SIZE / 2.0,
            MORE_SIZE,
            MORE_SIZE,
        );
        let inside = Rect::new(row.x, row.y, more.x - GAP / 2.0 - row.x, row.height);
        let switch_id = self.id("switch", name);
        self.ui.name_next(content.title);
        let is_flipped = switch(self.ui, self.style, switch_id, inside, is_on);
        let more_id = self.id("more", name);
        self.ui.name_next(&format!("{} Options", content.title));
        let more = symbol_button(self.ui, self.style, more_id, more, "emblem-system-symbolic", false);
        list_row(self.ui, self.style, inside, content, SWITCH_WIDTH + GAP);
        (is_flipped, more.is_clicked)
    }

    /// Draws a row that stays where it is among those that can be moved.
    pub fn unmovable_row(&mut self, content: RowContent) {
        let place = self.rows.next().unwrap_or_default();
        self.describe_row(place, content, "");
        let (_, rest) = place.split_left(HANDLE_WIDTH - GAP);
        list_row(self.ui, self.style, rest, content, 0.0);
    }

    /// Draws a row with a switch that can be moved by its handle or a menu, in a group where titles may appear twice.
    pub fn movable_switch(&mut self, name: &str, content: RowContent, is_on: bool) -> MovableRow {
        const MORE_SIZE: f32 = 34.0;
        const SYMBOL_BUTTON_GAP: f32 = 6.0;
        let place = self.rows.next().unwrap_or_default();
        let (handle, rest) = place.split_left(HANDLE_WIDTH);
        let handle_id = self.id("handle", name);
        let is_held = self.ui.sense(handle_id, handle).is_held;
        if is_held || self.ui.input.pointer.is_some_and(|at| handle.contains(at)) {
            let cursor = if is_held {
                CursorIcon::Grabbing
            } else {
                CursorIcon::Grab
            };
            self.ui.set_cursor(cursor);
        }
        let ink = self.style.palette.dim_text;
        self.style.symbol(self.ui, "list-drag-handle-symbolic", handle, ink);
        let more_center = Point::new(rest.right() - SYMBOL_BUTTON_GAP - MORE_SIZE / 2.0, rest.center().y);
        let more = Rect::centered_at(more_center, Size::new(MORE_SIZE, MORE_SIZE));
        let more_id = self.id("more", name);
        self.ui.name_next(&format!("Move {}", content.title));
        let more_button = symbol_button(self.ui, self.style, more_id, more, "view-more-symbolic", false);
        let inside = Rect::new(rest.x - GAP, rest.y, more.x - rest.x + GAP / 2.0, rest.height);
        let switch_id = self.id("switch", name);
        self.ui.name_next(content.title);
        let is_flipped = switch(self.ui, self.style, switch_id, inside, is_on);
        list_row(self.ui, self.style, inside, content, SWITCH_WIDTH + GAP);
        MovableRow {
            place,
            is_flipped,
            is_held,
            is_more_wanted: more_button.is_clicked,
        }
    }

    /// Draws a row that is a button as a whole, with symbols and a button for more, and returns whether each was used.
    pub fn button_with_more(
        &mut self,
        name: &str,
        content: RowContent,
        symbols: &[&str],
        has_more: bool,
    ) -> (bool, bool) {
        let label = format!("{} Options", content.title);
        let more = has_more.then_some(("emblem-system-symbolic", label.as_str()));
        self.button_with_end(name, content, symbols, more)
    }

    /// Draws a row that is a button as a whole, with symbols and another button that has a symbol and a name.
    pub fn button_with_end(
        &mut self,
        name: &str,
        content: RowContent,
        symbols: &[&str],
        end_button: Option<(&str, &str)>,
    ) -> (bool, bool) {
        const MORE_SIZE: f32 = 34.0;
        let row = self.rows.next().unwrap_or_default();
        let more_center = Point::new(row.right() - GAP - MORE_SIZE / 2.0, row.center().y);
        let more_place = Rect::centered_at(more_center, Size::new(MORE_SIZE, MORE_SIZE));
        let more_id = self.id("more", name);
        let more = end_button.map(|end_button| (self.ui.control(more_id, more_place), end_button));
        let id = self.id("button-row", name);
        let control = self.ui.control(id, row);
        self.ui
            .describe_more(id, row, PartKind::Button, content.title, content.subtitle);
        let color = self.style.control_color(control, Color::TRANSPARENT);
        self.ui.canvas.fill_rounded(row, CARD_RADIUS, color);
        self.style.focus_ring(self.ui, control, row, CARD_RADIUS);
        // The symbols of all rows stand below each other, whether there is a button after them or not.
        let mut end = more_center.x - MORE_SIZE / 2.0 - GAP / 2.0;
        for symbol in symbols.iter().rev() {
            let place = Rect::new(end - MARK_SIZE, row.y, MARK_SIZE, row.height);
            self.style.symbol(self.ui, symbol, place, self.style.palette.text);
            end = place.x - GAP;
        }
        let inside = Rect::new(row.x, row.y, end - row.x, row.height);
        list_row(self.ui, self.style, inside, content, 0.0);
        let Some((more, (more_symbol, label))) = more else {
            return (control.is_clicked, false);
        };
        self.ui.describe(more_id, more_place, PartKind::Button, label);
        let color = self.style.control_color(more, Color::TRANSPARENT);
        self.ui.canvas.fill_rounded(more_place, CARD_RADIUS, color);
        self.style.focus_ring(self.ui, more, more_place, CARD_RADIUS);
        let symbol = Rect::centered_at(more_center, Size::new(MARK_SIZE, MARK_SIZE));
        let ink = self.style.palette.text;
        self.style.symbol(self.ui, more_symbol, symbol, ink);
        (control.is_clicked, more.is_clicked)
    }

    /// Draws a row that is a button as a whole, in the color of a warning if it deletes something.
    pub fn button_row(&mut self, label: &str, kind: ButtonKind) -> bool {
        let row = self.rows.next().unwrap_or_default();
        let id = self.id("button-row", label);
        let control = self.ui.control(id, row);
        self.ui.describe(id, row, PartKind::Button, label);
        let color = self.style.control_color(control, Color::TRANSPARENT);
        self.ui.canvas.fill_rounded(row, CARD_RADIUS, color);
        self.style.focus_ring(self.ui, control, row, CARD_RADIUS);
        let ink = match kind {
            ButtonKind::Normal => self.style.palette.text,
            ButtonKind::Suggested => self.style.palette.accent,
            ButtonKind::Destructive => self.style.palette.error_text,
        };
        let text = rtk::TextStyle {
            color: ink,
            ..self.style.bold().align(Align::Center)
        };
        self.ui.text.draw(self.ui.canvas, label, row, text);
        control.is_clicked
    }

    /// Draws a row with a slider and returns the value the user chose from 0 to 1.
    pub fn slider(&mut self, content: RowContent, value: f32) -> Option<f32> {
        let place = self.control_row(content, SLIDER_WIDTH);
        let slider_id = self.id("slider", content.title);
        self.ui.name_next(content.title);
        slider(self.ui, self.style, slider_id, place, value)
    }

    /// Draws a row with a field for text and returns what the user did in it.
    pub fn field(&mut self, content: RowContent, field: &mut TextField, hint: &str) -> Option<FieldEvent> {
        let space = self.control_row(content, f32::INFINITY);
        let top = space.center().y - BUTTON_HEIGHT / 2.0;
        let place = Rect::new(space.x, top, space.width, BUTTON_HEIGHT);
        let field_id = self.id("field", content.title);
        self.ui.name_next(content.title);
        field.show(self.ui, self.style, field_id, place, hint)
    }

    /// Draws a row that is a field for text with its name above, and returns what the user did in it.
    pub fn entry(&mut self, label: &str, field: &mut TextField) -> Option<FieldEvent> {
        const MARGIN: f32 = 14.0;
        const LABEL_TOP: f32 = 7.0;
        const LABEL_HEIGHT: f32 = 18.0;
        const LINE_HEIGHT: f32 = 22.0;
        const ICON_PLACE: f32 = 34.0;
        const ICON_GAP: f32 = 6.0;
        const RING_OPACITY: f32 = 0.55;
        const RING_WIDTH: f32 = 2.0;
        let row = self.rows.next().unwrap_or_default();
        let id = self.id("entry", label);
        if std::mem::take(&mut self.is_focus_wanted) {
            self.ui.focus(id);
        }
        let is_active = self.ui.has_focus(id) && self.ui.input.has_focus;
        let middle = row.center().y - ICON_PLACE / 2.0;
        let mut end = row.right() - ICON_GAP;
        let mut take_place = || {
            end -= ICON_PLACE;
            Rect::new(end, middle, ICON_PLACE, ICON_PLACE)
        };
        let eye = field.is_password().then(&mut take_place);
        if !is_active {
            let pencil = take_place();
            let color = self.style.palette.dim_text;
            self.style.symbol(self.ui, "document-edit-symbolic", pencil, color);
        }
        let end = take_place().right();
        let line = Rect::new(row.x + MARGIN, row.y, end - row.x - MARGIN, row.height);
        let is_label_small = is_active || !field.text().is_empty();
        let (label_place, label_style) = if is_label_small {
            let place = Rect::new(line.x, line.y + LABEL_TOP, line.width, LABEL_HEIGHT);
            (place, self.style.small())
        } else {
            let faded = rtk::TextStyle {
                color: self.style.palette.dim_text,
                ..self.style.text()
            };
            (line, faded)
        };
        self.ui.text.draw(self.ui.canvas, label, label_place, label_style);
        let text = Rect::new(line.x, line.y + LABEL_TOP + LABEL_HEIGHT, line.width, LINE_HEIGHT);
        self.ui.name_next(label);
        let reaction = Rect::new(row.x, row.y, end - row.x, row.height);
        let event = field.show_plain(self.ui, self.style, id, reaction, text);
        if is_active {
            let color = self.style.palette.accent.with_opacity(RING_OPACITY);
            self.ui.canvas.stroke_rounded(row, CARD_RADIUS, RING_WIDTH, color);
        }
        // The Tab key goes from the text to the eye.
        if let Some(place) = eye {
            self.show_eye(label, place, field);
        }
        self.is_submitted |= event == Some(FieldEvent::Submitted);
        self.is_dismissed |= event == Some(FieldEvent::Dismissed);
        if event == Some(FieldEvent::Changed) {
            // What the rest of the page makes of the text was found before this letter.
            self.ui.refresh();
        }
        event
    }

    /// Draws the button that shows or hides a password.
    fn show_eye(&mut self, label: &str, place: Rect, field: &mut TextField) {
        let symbol = if field.is_secret() {
            "view-reveal-symbolic"
        } else {
            "view-conceal-symbolic"
        };
        let id = self.id("eye", label);
        if symbol_button(self.ui, self.style, id, place, symbol, false).is_clicked {
            field.set_secret(!field.is_secret());
            self.ui.refresh();
        }
    }

    /// Draws a row with a text at its end.
    pub fn value(&mut self, content: RowContent, value: &str) {
        let row = self.rows.next().unwrap_or_default();
        let control_width = self.value_width(row, value);
        let inside = list_row(self.ui, self.style, row, content, control_width);
        self.describe_row(inside, content, value);
        self.end_text(inside, value, self.style.palette.dim_text);
    }

    /// Returns how much of a row belongs to the text at its end, with the space before it.
    fn value_width(&mut self, row: Rect, value: &str) -> f32 {
        if value.is_empty() {
            return 0.0;
        }
        let width = self.ui.text.measure(value, self.style.text()).width;
        width.min(row_inside(row).width * VALUE_SHARE) + GAP
    }

    fn end_text(&mut self, inside: Rect, value: &str, color: Color) {
        let width = inside.width * VALUE_SHARE;
        let place = Rect::new(inside.right() - width, inside.y, width, inside.height);
        let style = rtk::TextStyle {
            color,
            ..self.style.text().align(Align::End)
        };
        self.ui.text.draw(self.ui.canvas, value, place, style);
    }

    /// Draws a row that leads to more choices and returns whether it was used.
    pub fn choice(&mut self, content: RowContent, value: &str) -> bool {
        self.choice_with_room(content, value).0
    }

    /// Draws a row with a list of values that opens below it, and returns whether it was used.
    pub fn drop_down(&mut self, content: RowContent, value: &str) -> bool {
        let color = self.style.palette.text;
        self.leading_row(content, value, "pan-down-symbolic", color).0
    }

    /// Draws a row that leads to more choices and returns whether it was used, with the space before its arrow.
    pub fn choice_with_room(&mut self, content: RowContent, value: &str) -> (bool, Rect) {
        let color = self.style.palette.dim_text;
        self.leading_row(content, value, "go-next-symbolic", color)
    }

    fn leading_row(&mut self, content: RowContent, value: &str, symbol: &str, value_color: Color) -> (bool, Rect) {
        let row = self.rows.next().unwrap_or_default();
        let id = self.id("choice", content.title);
        let control = self.ui.control(id, row);
        let detail = [value, content.subtitle].join(" ");
        self.ui
            .describe_more(id, row, PartKind::Button, content.title, detail.trim());
        let color = self.style.control_color(control, rtk::Color::TRANSPARENT);
        self.ui.canvas.fill_rounded(row, GAP, color);
        self.style.focus_ring(self.ui, control, row, GAP);
        let control_width = self.value_width(row, value) + MARK_SIZE + GAP;
        let inside = list_row(self.ui, self.style, row, content, control_width);
        let arrow = Rect::new(inside.right() - MARK_SIZE, inside.y, MARK_SIZE, inside.height);
        self.style.symbol(self.ui, symbol, arrow, self.style.palette.text);
        let (text, _) = inside.split_left(inside.width - MARK_SIZE - GAP);
        self.end_text(text, value, value_color);
        (control.is_clicked, text)
    }

    /// Draws a row that is one of several choices and returns whether it was picked.
    pub fn option(&mut self, content: RowContent, is_chosen: bool) -> bool {
        let row = self.rows.next().unwrap_or_default();
        if is_chosen && self.reveals_choice {
            self.wanted_row = Some(row);
        }
        let option_id = self.id("option", content.title);
        let control = self.ui.control(option_id, row);
        let kind = PartKind::Choice(is_chosen);
        self.ui
            .describe_more(option_id, row, kind, content.title, content.subtitle);
        let color = self.style.control_color(control, rtk::Color::TRANSPARENT);
        self.ui.canvas.fill_rounded(row, GAP, color);
        self.style.focus_ring(self.ui, control, row, GAP);
        let inside = list_row(self.ui, self.style, row, content, MARK_SIZE + GAP);
        if is_chosen {
            let mark = Rect::new(inside.right() - MARK_SIZE, inside.y, MARK_SIZE, inside.height);
            self.style
                .symbol(self.ui, "object-select-symbolic", mark, self.style.palette.text);
        }
        control.is_clicked && !is_chosen
    }

    /// Draws a row with a circle at its start that is one of several choices, and returns whether it was picked.
    pub fn radio(&mut self, content: RowContent, is_chosen: bool) -> bool {
        const CIRCLE_PLACE: f32 = 38.0;
        const CIRCLE_CENTER: f32 = 27.0;
        let row = self.rows.next().unwrap_or_default();
        let id = self.id("radio", content.title);
        let control = self.ui.control(id, row);
        self.ui
            .describe_more(id, row, PartKind::Choice(is_chosen), content.title, content.subtitle);
        let color = self.style.control_color(control, Color::TRANSPARENT);
        self.ui.canvas.fill_rounded(row, CARD_RADIUS, color);
        self.style.focus_ring(self.ui, control, row, CARD_RADIUS);
        let (circle, rest) = row.split_left(CIRCLE_PLACE);
        list_row(self.ui, self.style, rest, content, 0.0);
        let center = rtk::Point::new(circle.x + CIRCLE_CENTER, row.center().y);
        radio_mark(self.ui, self.style, center, is_chosen);
        control.is_clicked && !is_chosen
    }

    /// Draws a row with a few choices next to each other and returns the one that was picked.
    pub fn toggles(&mut self, content: RowContent, names: &[&str], chosen: usize) -> Option<usize> {
        const PADDING: f32 = 12.0;
        const RADIUS: f32 = 9.0;
        const EDGE: f32 = 2.0;
        let widths: Vec<f32> = names
            .iter()
            .map(|name| self.ui.text.measure(name, self.style.bold()).width.ceil() + PADDING * 2.0)
            .collect();
        let whole_width = widths.iter().sum::<f32>() + EDGE * 2.0;
        let row = self.rows.next().unwrap_or_default();
        let inside = list_row(self.ui, self.style, row, content, whole_width + GAP);
        let top = inside.center().y - BUTTON_HEIGHT / 2.0;
        let whole = Rect::new(inside.right() - whole_width, top, whole_width, BUTTON_HEIGHT);
        let palette = &self.style.palette;
        self.ui.canvas.fill_rounded(whole, RADIUS, palette.control);
        let mut x = whole.x + EDGE;
        let mut picked = None;
        for (index, (name, width)) in names.iter().zip(widths).enumerate() {
            let place = Rect::new(x, whole.y + EDGE, width, whole.height - EDGE * 2.0);
            x += width;
            let id = self.id("toggle", name);
            let control = self.ui.control(id, place);
            self.ui
                .describe_more(id, place, PartKind::Choice(index == chosen), name, content.title);
            let at_rest = if index == chosen {
                palette.control_hover
            } else {
                Color::TRANSPARENT
            };
            let color = self.style.control_color(control, at_rest);
            self.ui.canvas.fill_rounded(place, RADIUS - EDGE, color);
            self.style.focus_ring(self.ui, control, place, RADIUS - EDGE);
            let text = self.style.bold().align(Align::Center);
            self.ui.text.draw(self.ui.canvas, name, place, text);
            if control.is_clicked && index != chosen {
                picked = Some(index);
            }
        }
        picked
    }

    /// Draws a row that tells something, with its name above it.
    pub fn property(&mut self, name: &str, value: &str) {
        const EDGE: f32 = 7.0;
        const NAME_HEIGHT: f32 = 18.0;
        const VALUE_HEIGHT: f32 = 22.0;
        let row = self.rows.next().unwrap_or_default();
        let inside = Rect::new(row.x + GAP, row.y + EDGE, row.width - GAP * 2.0, row.height - EDGE);
        let (top, rest) = inside.split_top(NAME_HEIGHT);
        let (bottom, _) = rest.split_top(VALUE_HEIGHT);
        self.ui.text.draw(self.ui.canvas, name, top, self.style.small());
        self.ui.text.draw(self.ui.canvas, value, bottom, self.style.text());
        self.ui.describe_text(row, PartKind::Text, &format!("{name}, {value}"));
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
        list_row(self.ui, self.style, text, content, 0.0);
        used
    }
}
