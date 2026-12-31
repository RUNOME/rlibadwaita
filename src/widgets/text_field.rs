//! One line of text the user can edit.

use std::time::Duration;

use rtk::{
    Align, Rect,
    reader::{Caret, PartKind, ReadableText},
    window::{Copied, CursorIcon, DropKind, Id, KeyPress, Keysym, Modifiers, Request, TextEvent, Ui},
};

use super::{Style, dragged_text};

const RADIUS: f32 = 9.0;
const PADDING: f32 = 10.0;
const CARET_WIDTH: f32 = 1.5;
const CARET_INSET: f32 = 7.0;
const SELECTION_OPACITY: f32 = 0.4;
const FOCUS_WIDTH: f32 = 2.0;
/// Room around the caret in a line that has no box.
const PLAIN_CARET_INSET: f32 = 2.0;
/// Stands for a letter of a password.
const DOT: char = '•';
/// How long the caret is shown and hidden in turn.
const BLINK_TIME: Duration = Duration::from_millis(600);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FieldEvent {
    Changed,
    /// The user pressed Enter.
    Submitted,
    /// The user pressed Escape.
    Dismissed,
}

/// What a field shows beside its text.
#[derive(Clone, Copy, Debug)]
pub struct FieldEnds<'a> {
    pub symbol: &'a str,
    pub note: &'a str,
    /// Stands in for the text while there is none.
    pub hint: &'a str,
}

#[derive(Debug, Default)]
pub struct TextField {
    text: String,
    /// The byte in the text where letters are added.
    caret: usize,
    /// The other end of the selection.
    anchor: usize,
    /// How much text is hidden at the start of a long line.
    hidden: f32,
    /// Whether the text is a password, even while it is shown.
    is_password: bool,
    /// Whether dots stand for the letters.
    is_secret: bool,
    grip: Grip,
}

/// Where a field is and what is around its text.
#[derive(Clone, Copy)]
struct Outline {
    /// The part that reacts to the pointer.
    whole: Rect,
    /// The line with the text.
    line: Rect,
    has_box: bool,
    caret_inset: f32,
}

/// What the user does with the selected text under the pointer.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
enum Grip {
    #[default]
    None,
    /// The button is down and may be released without a move.
    Held,
    /// The text left with the pointer and moves if it is dropped in the same field.
    Dragged,
}

impl TextField {
    pub fn new(text: impl Into<String>) -> Self {
        let mut field = Self::default();
        field.set_text(text);
        field
    }

    /// Makes an empty field whose text nobody can read or copy.
    pub fn secret() -> Self {
        Self {
            is_password: true,
            is_secret: true,
            ..Self::default()
        }
    }

    pub fn is_password(&self) -> bool {
        self.is_password
    }

    /// Returns whether dots stand for the letters now.
    pub fn is_secret(&self) -> bool {
        self.is_secret
    }

    /// Shows dots in place of the letters, or the letters again.
    pub fn set_secret(&mut self, is_secret: bool) {
        self.is_secret = is_secret;
    }

    /// Returns what the screen shows, with the place of each letter in both texts.
    fn shown(&self) -> (String, impl Fn(usize) -> usize + use<>) {
        let dots = self
            .is_secret
            .then(|| self.text.chars().map(|_| DOT).collect::<String>());
        let starts: Vec<usize> = self.text.char_indices().map(|(start, _)| start).collect();
        let (length, is_secret) = (self.text.len(), self.is_secret);
        let place = move |byte: usize| {
            if !is_secret {
                return byte;
            }
            starts.get(byte / DOT.len_utf8()).copied().unwrap_or(length)
        };
        (dots.unwrap_or_else(|| self.text.clone()), place)
    }

    pub fn text(&self) -> &str {
        &self.text
    }

    /// Replaces the text and selects all of it.
    pub fn set_text(&mut self, text: impl Into<String>) {
        self.text = text.into();
        self.select(0, self.text.len());
    }

    pub fn select(&mut self, start: usize, end: usize) {
        self.anchor = start;
        self.caret = end;
    }

    fn selection(&self) -> std::ops::Range<usize> {
        self.caret.min(self.anchor)..self.caret.max(self.anchor)
    }

    fn insert(&mut self, text: &str) {
        let selection = self.selection();
        // The field has one line, so other lines are joined.
        let line = text.replace(['\r', '\n', '\t'], " ");
        self.text.replace_range(selection.clone(), &line);
        self.move_to(selection.start + line.len(), false);
    }

    fn move_to(&mut self, caret: usize, keeps_selection: bool) {
        self.caret = caret;
        if !keeps_selection {
            self.anchor = caret;
        }
    }

    /// Moves the selected text to a byte of the text and keeps it selected.
    fn move_selection(&mut self, place: usize) {
        let selection = self.selection();
        if (selection.start..=selection.end).contains(&place) {
            return;
        }
        let moved = self.text[selection.clone()].to_owned();
        let start = if place > selection.end {
            place - moved.len()
        } else {
            place
        };
        self.text.replace_range(selection, "");
        self.text.insert_str(start, &moved);
        self.select(start, start + moved.len());
    }

    /// Returns the start of the letter or word before a byte.
    fn before(&self, byte: usize, by_word: bool) -> usize {
        let text = &self.text[..byte];
        if by_word {
            let word_end = text.trim_end_matches(|letter: char| !letter.is_alphanumeric());
            return word_end.trim_end_matches(char::is_alphanumeric).len();
        }
        text.char_indices().next_back().map_or(0, |(start, _)| start)
    }

    /// Returns the end of the letter or word after a byte.
    fn after(&self, byte: usize, by_word: bool) -> usize {
        let text = &self.text[byte..];
        if by_word {
            let word = text.trim_start_matches(|letter: char| !letter.is_alphanumeric());
            return self.text.len() - word.trim_start_matches(char::is_alphanumeric).len();
        }
        byte + text.chars().next().map_or(0, char::len_utf8)
    }

    fn delete(&mut self, other_end: usize) {
        if self.selection().is_empty() {
            self.anchor = other_end;
        }
        self.insert("");
    }

    /// Reacts to a key and returns what it did, or gives the key back.
    fn press(&mut self, ui: &mut Ui, press: &KeyPress) -> Option<FieldEvent> {
        let Modifiers { is_shift, is_ctrl, .. } = press.modifiers;
        match press.key {
            Keysym::Return | Keysym::KP_Enter => return Some(FieldEvent::Submitted),
            Keysym::Escape => return Some(FieldEvent::Dismissed),
            Keysym::Left => self.move_to(self.before(self.caret, is_ctrl), is_shift),
            Keysym::Right => self.move_to(self.after(self.caret, is_ctrl), is_shift),
            Keysym::Home => self.move_to(0, is_shift),
            Keysym::End => self.move_to(self.text.len(), is_shift),
            Keysym::BackSpace => {
                self.delete(self.before(self.caret, is_ctrl));
                return Some(FieldEvent::Changed);
            }
            Keysym::Delete => {
                self.delete(self.after(self.caret, is_ctrl));
                return Some(FieldEvent::Changed);
            }
            _ if press.is(Modifiers::CTRL, Keysym::a) => self.select(0, self.text.len()),
            _ if press.is(Modifiers::CTRL, Keysym::v) => ui.request(Request::Paste),
            _ if press.is(Modifiers::CTRL, Keysym::c) => self.copy(ui),
            _ if press.is(Modifiers::CTRL, Keysym::x) && !self.is_secret => {
                self.copy(ui);
                self.insert("");
                return Some(FieldEvent::Changed);
            }
            _ => {
                self.insert(press.typed()?);
                return Some(FieldEvent::Changed);
            }
        }
        None
    }

    fn copy(&self, ui: &mut Ui) {
        if let Some(text) = self.copyable_text() {
            ui.request(Request::Copy(text));
        }
    }

    /// Returns the selected text, which is never that of a password.
    fn copyable_text(&self) -> Option<String> {
        let text = &self.text[self.selection()];
        (!text.is_empty() && !self.is_secret).then(|| text.to_owned())
    }

    /// Draws the field and returns the last thing the user did with it.
    pub fn show(&mut self, ui: &mut Ui, style: &Style, id: Id, rect: Rect, hint: &str) -> Option<FieldEvent> {
        let outline = Outline {
            whole: rect,
            line: Rect::new(rect.x + PADDING, rect.y, rect.width - PADDING * 2.0, rect.height),
            has_box: true,
            caret_inset: CARET_INSET,
        };
        self.show_in(ui, style, id, outline, hint)
    }

    /// Draws the field with a symbol before its text and a short note after it.
    pub fn show_with_ends(
        &mut self,
        ui: &mut Ui,
        style: &Style,
        id: Id,
        rect: Rect,
        ends: FieldEnds,
    ) -> Option<FieldEvent> {
        const SYMBOL_WIDTH: f32 = 34.0;
        let (symbol, rest) = rect.split_left(SYMBOL_WIDTH);
        let note_style = style.small().align(Align::End);
        let note_width = ui.text.measure(ends.note, note_style).width.ceil() + PADDING * 2.0;
        let note = Rect::new(rect.right() - note_width, rect.y, note_width - PADDING, rect.height);
        let line = Rect::new(rest.x, rest.y, (note.x - rest.x).max(0.0), rest.height);
        let event = self.show_inside(ui, style, id, rect, line, ends.hint);
        style.symbol(ui, ends.symbol, symbol, style.palette.text);
        ui.text.draw(ui.canvas, ends.note, note, note_style);
        ui.describe_text(note, PartKind::Text, ends.note);
        event
    }

    /// Draws the field with its text on a line inside of it, which leaves room for other parts.
    pub fn show_inside(
        &mut self,
        ui: &mut Ui,
        style: &Style,
        id: Id,
        rect: Rect,
        line: Rect,
        hint: &str,
    ) -> Option<FieldEvent> {
        ui.canvas.fill_rounded(rect, RADIUS, style.palette.control);
        let outline = Outline {
            whole: rect,
            line,
            has_box: false,
            caret_inset: CARET_INSET,
        };
        let event = self.show_in(ui, style, id, outline, hint);
        if ui.has_focus(id) && ui.input.has_focus {
            ui.canvas
                .stroke_rounded(rect, RADIUS, FOCUS_WIDTH, style.palette.accent);
        }
        event
    }

    /// Draws only the text of the field, on a line inside of the area that reacts to the pointer.
    pub fn show_plain(&mut self, ui: &mut Ui, style: &Style, id: Id, whole: Rect, line: Rect) -> Option<FieldEvent> {
        let outline = Outline {
            whole,
            line,
            has_box: false,
            caret_inset: PLAIN_CARET_INSET,
        };
        self.show_in(ui, style, id, outline, "")
    }

    fn show_in(&mut self, ui: &mut Ui, style: &Style, id: Id, outline: Outline, hint: &str) -> Option<FieldEvent> {
        let Outline {
            whole: rect,
            line: inside,
            ..
        } = outline;
        let has_focus = ui.has_focus(id);
        let mut result = None;
        while has_focus && let Some(event) = take_field_event(ui) {
            let done = match event {
                TextEvent::Key(press) => self.press(ui, &press),
                TextEvent::Pasted(text) => {
                    self.insert(&text);
                    Some(FieldEvent::Changed)
                }
            };
            result = done.or(result);
        }
        let response = ui.control(id, rect);
        self.describe(ui, id, rect, hint);
        if response.is_hovered {
            ui.set_cursor(CursorIcon::Text);
        }
        let (shown, place) = self.shown();
        let mut stops = ui.text.caret_stops(&shown, style.text());
        for stop in &mut stops {
            stop.0 = place(stop.0);
        }
        let hidden = self.hidden;
        let nearest = |x: f32| {
            let position = x - inside.x + hidden;
            let distance = |stop: &&(usize, f32)| (stop.1 - position).abs();
            let stop = stops.iter().min_by(|a, b| distance(a).total_cmp(&distance(b)));
            stop.map_or(0, |(byte, _)| *byte)
        };
        match (response.pressed, ui.input.pointer) {
            (Some((_, clicks)), _) if clicks > 1 => {
                self.grip = Grip::None;
                self.select(0, self.text.len());
            }
            (Some((at, _)), _) => {
                let caret = nearest(at.x);
                let is_on_selection = self.copyable_text().is_some() && self.selection().contains(&caret);
                self.grip = if is_on_selection { Grip::Held } else { Grip::None };
                if !is_on_selection {
                    self.move_to(caret, false);
                }
            }
            (None, _) if self.grip == Grip::Held && response.is_dragged => {
                self.grip = Grip::Dragged;
                if let Some(text) = self.copyable_text() {
                    let dragged = dragged_text(ui, style, text);
                    ui.request(Request::Drag(dragged));
                }
            }
            (None, Some(pointer)) if self.grip == Grip::Held => {
                if response.is_released {
                    self.grip = Grip::None;
                    let caret = nearest(pointer.x);
                    self.move_to(caret, false);
                }
            }
            (None, Some(pointer)) if response.is_held && !response.is_double_clicked => {
                let caret = nearest(pointer.x);
                self.move_to(caret, true);
            }
            _ => {}
        }
        if let Some(at) = response.middle_at {
            let caret = nearest(at.x);
            self.move_to(caret, false);
            ui.focus(id);
            ui.request(Request::PasteMarked);
        }
        let drop = ui.drop_area(rect, &[DropKind::Text]);
        if let (Some(at), Some(Copied::Text(text))) = (drop.at, drop.dropped) {
            let caret = nearest(at.x);
            let is_own = self.grip == Grip::Dragged && self.copyable_text().as_ref() == Some(&text);
            if is_own && !ui.input.modifiers.is_ctrl {
                self.move_selection(caret);
            } else {
                self.move_to(caret, false);
                self.insert(&text);
            }
            self.grip = Grip::None;
            ui.focus(id);
            ui.refresh();
            return Some(FieldEvent::Changed);
        }
        if response.is_released
            && let Some(text) = self.copyable_text()
        {
            ui.request(Request::OfferMarked(text));
        }
        self.draw(
            ui,
            style,
            outline,
            (&shown, &stops),
            ui.has_focus(id) && ui.input.has_focus,
        );
        // An input method could store what it sees, so it gets no passwords.
        if !self.is_secret {
            let caret = stops.iter().rev().find(|(stop, _)| *stop <= self.caret);
            let left = inside.x - self.hidden + caret.map_or(0.0, |(_, x)| *x);
            let height = inside.height - outline.caret_inset * 2.0;
            let caret = Rect::new(left, inside.y + outline.caret_inset, CARET_WIDTH, height);
            ui.type_at(id, caret, style.text(), style.palette.control);
        }
        if self.text.is_empty() && ui.input.unfinished_text.is_empty() {
            let mut hint_style = style.text();
            hint_style.color = style.palette.dim_text;
            ui.text.draw(ui.canvas, hint, inside, hint_style);
        }
        result
    }

    fn describe(&self, ui: &mut Ui, id: Id, rect: Rect, hint: &str) {
        let (shown, _) = self.shown();
        let text = ReadableText {
            lines: vec![shown],
            caret: Caret::in_line(0, &self.text, self.caret),
            anchor: Caret::in_line(0, &self.text, self.anchor),
        };
        let kind = if self.is_secret {
            PartKind::SecretField(text)
        } else {
            PartKind::Field(text)
        };
        ui.describe(id, rect, kind, hint);
    }

    fn draw(
        &mut self,
        ui: &mut Ui,
        style: &Style,
        outline: Outline,
        (shown, stops): (&str, &[(usize, f32)]),
        is_active: bool,
    ) {
        let Outline {
            whole: rect,
            line: inside,
            ..
        } = outline;
        if outline.has_box {
            ui.canvas.fill_rounded(rect, RADIUS, style.palette.control);
        }
        let position = |byte: usize| {
            let stop = stops.iter().rev().find(|(stop, _)| *stop <= byte);
            stop.map_or(0.0, |(_, x)| *x)
        };
        let caret = position(self.caret);
        let text_width = stops.last().map_or(0.0, |(_, x)| *x);
        self.hidden = self
            .hidden
            .min(caret)
            .max(caret + CARET_WIDTH - inside.width)
            .min((text_width + CARET_WIDTH - inside.width).max(0.0));
        let hidden = self.hidden;
        let selection = self.selection();
        let is_caret_shown = is_active && is_blink_on(ui);
        ui.clipped(inside, |ui| {
            let line = Rect::new(inside.x - hidden, inside.y, text_width + 1.0, inside.height);
            let caret_top = inside.y + outline.caret_inset;
            let caret_height = inside.height - outline.caret_inset * 2.0;
            if is_active && !selection.is_empty() {
                let (start, end) = (position(selection.start), position(selection.end));
                let marked = Rect::new(line.x + start, caret_top, end - start, caret_height);
                let color = style.palette.accent.with_opacity(SELECTION_OPACITY);
                ui.canvas.fill(marked, color);
            }
            ui.text.draw(ui.canvas, shown, line, style.text());
            if is_caret_shown {
                let bar = Rect::new(line.x + caret, caret_top, CARET_WIDTH, caret_height);
                ui.canvas.fill(bar, style.palette.text);
            }
        });
        if is_active && outline.has_box {
            ui.canvas
                .stroke_rounded(rect, RADIUS, FOCUS_WIDTH, style.palette.accent);
        }
    }
}

/// Takes the next event for a field but leaves the Tab key and those with Alt to the window.
fn take_field_event(ui: &mut Ui) -> Option<TextEvent> {
    let is_for_window = |event: &rtk::window::Event| match event {
        rtk::window::Event::Key(press) => {
            press.modifiers.is_alt || [Keysym::Tab, Keysym::ISO_Left_Tab].contains(&press.key)
        }
        _ => false,
    };
    if ui.input.events.first().is_some_and(is_for_window) {
        return None;
    }
    ui.take_text_event()
}

/// Returns whether a blinking caret is shown now, and draws again when that changes.
pub fn is_blink_on(ui: &mut Ui) -> bool {
    ui.redraw_after(BLINK_TIME);
    let time = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap_or_default();
    (time.as_millis() / BLINK_TIME.as_millis()).is_multiple_of(2)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn typing_replaces_the_selection() {
        let mut field = TextField::new("old name");
        field.insert("new");
        assert_eq!((field.text(), field.caret), ("new", 3));
        field.insert("er\nname");
        assert_eq!(field.text(), "newer name");
    }

    #[test]
    fn dragged_text_moves_to_both_sides() {
        let mut field = TextField::new("one two");
        field.select(0, 4);
        field.move_selection(7);
        assert_eq!((field.text(), field.selection()), ("twoone ", 3..7));
        field.move_selection(0);
        assert_eq!((field.text(), field.selection()), ("one two", 0..4));
        field.move_selection(2);
        assert_eq!(field.text(), "one two");
    }

    #[test]
    fn words_and_letters_are_found_in_any_language() {
        let field = TextField::new("Grüße, wide 世界");
        let end = field.text().len();
        assert_eq!(field.before(end, false), end - "界".len());
        assert_eq!(&field.text()[field.before(end, true)..], "世界");
        assert_eq!(&field.text()[..field.after(0, true)], "Grüße");
        assert_eq!(field.before(0, true), 0);
        assert_eq!(field.after(end, false), end);
    }

    #[test]
    fn deleting_takes_the_selection_or_one_letter() {
        let mut field = TextField::new("añb");
        field.move_to(3, false);
        field.delete(field.before(3, false));
        assert_eq!((field.text(), field.caret), ("ab", 1));
        field.select(0, 2);
        field.delete(field.before(2, false));
        assert_eq!(field.text(), "");
    }

    #[test]
    fn a_secret_text_is_shown_as_dots() {
        let mut field = TextField::secret();
        field.set_text("aé1");
        let (shown, place) = field.shown();
        assert_eq!(shown, "•••");
        let places: Vec<usize> = (0..=3).map(|index| place(index * DOT.len_utf8())).collect();
        assert_eq!(places, [0, 1, 3, 4]);
    }
}
