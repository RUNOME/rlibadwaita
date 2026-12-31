//! A question that must be answered before the window goes on.

use rtk::{
    Align, Point, Rect, Size,
    reader::PartKind,
    window::{Id, Keysym, Modifiers, Ui},
};

use super::{ButtonKind, Style, button::button, check_mark};

const WIDTH: f32 = 372.0;
const PADDING: f32 = 24.0;
const TITLE_TOP: f32 = 30.0;
/// Between the title, the text and the buttons.
const TEXT_GAP: f32 = 8.0;
const BUTTONS_GAP: f32 = 22.0;
const MAX_TITLE_LINES: usize = 3;
const BUTTON_HEIGHT: f32 = 44.0;
const GAP: f32 = 12.0;
const RADIUS: f32 = 18.0;
const MAX_LINES: usize = 8;
const ITEM_HEIGHT: f32 = 54.0;
const ITEM_RADIUS: f32 = 10.0;
const MAX_ITEMS: usize = 5;

/// Darkens the window, draws an empty dialog in its middle and returns where it is.
pub(super) fn draw_dialog(ui: &mut Ui, style: &Style, wanted: Size) -> Rect {
    let area = ui.area;
    Style::shade(ui);
    let size = Size::new(
        wanted.width.min(area.width - GAP * 2.0),
        wanted.height.min(area.height - GAP * 2.0),
    );
    let rect = Rect::centered_at(area.center(), size);
    let rect = Rect::new(rect.x.round(), rect.y.round(), rect.width, rect.height);
    style.shadow(ui, rect, RADIUS);
    ui.canvas.fill_rounded(rect, RADIUS, style.palette.popover);
    ui.canvas
        .stroke_rounded(rect, RADIUS, 1.0, style.palette.popover_border);
    rect
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Answer<'a, A> {
    pub label: &'a str,
    pub kind: ButtonKind,
    pub action: A,
}

/// Something in a question that the answer counts for only if it is marked.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Item {
    pub title: String,
    pub detail: String,
    pub is_marked: bool,
}

/// Draws an item with its mark, which a click changes.
fn show_item(ui: &mut Ui, style: &Style, index: usize, item: &mut Item, row: Rect) {
    const MARK_WIDTH: f32 = 46.0;
    const LINE_HEIGHT: f32 = 20.0;
    let id = Id::new(("question-item", index));
    let response = ui.control(id, row);
    if response.is_clicked {
        item.is_marked = !item.is_marked;
        ui.refresh();
    }
    ui.describe(id, row, PartKind::Switch(item.is_marked), &item.title);
    if response.is_hovered {
        ui.canvas.fill_rounded(row, ITEM_RADIUS, style.palette.control);
    }
    style.focus_ring(ui, response, row, ITEM_RADIUS);
    let (mark, texts) = row.split_left(MARK_WIDTH);
    check_mark(ui, style, mark.center(), item.is_marked);
    let top = texts.center().y - LINE_HEIGHT;
    let title = Rect::new(texts.x, top, texts.width - ITEM_RADIUS, LINE_HEIGHT);
    ui.text.draw(ui.canvas, &item.title, title, style.text());
    let detail = title.translated(0.0, LINE_HEIGHT);
    ui.text.draw(ui.canvas, &item.detail, detail, style.small());
}

/// A title, an explanation and the answers, of which the first is also given by the Escape key.
pub struct Question<'a, A> {
    pub title: &'a str,
    pub body: &'a str,
    pub answers: &'a [Answer<'a, A>],
}

impl<A: Copy> Question<'_, A> {
    /// Returns the answer the Enter key gives, which never deletes anything.
    fn usual_answer(&self) -> Option<A> {
        let is_usual = |answer: &&Answer<A>| answer.kind == ButtonKind::Suggested || self.answers.len() == 1;
        self.answers.iter().find(is_usual).map(|answer| answer.action)
    }

    /// Draws the question last, over everything else, and returns the answer.
    pub fn show(&self, ui: &mut Ui, style: &Style) -> Option<A> {
        self.show_with(ui, style, &mut [])
    }

    /// Draws the question with a list below its text, of which only the first items fit.
    pub fn show_with(&self, ui: &mut Ui, style: &Style, items: &mut [Item]) -> Option<A> {
        let width = WIDTH.min(ui.area.width - GAP * 2.0);
        let text_width = width - PADDING * 2.0;
        let body_style = style.text().align(Align::Center);
        let body_height = ui.text.paragraph_height(self.body, body_style, text_width, MAX_LINES);
        let title_style = style.title().align(Align::Center);
        let title_height = ui
            .text
            .paragraph_height(self.title, title_style, text_width, MAX_TITLE_LINES);
        let texts = TITLE_TOP + title_height + TEXT_GAP + body_height;
        let shown_items = items.len().min(MAX_ITEMS);
        let items_height = shown_items as f32 * ITEM_HEIGHT;
        let items_gap = if shown_items == 0 { 0.0 } else { BUTTONS_GAP };
        let height = texts + items_gap + items_height + BUTTONS_GAP + BUTTON_HEIGHT + PADDING;
        let rect = draw_dialog(ui, style, Size::new(width, height));
        ui.describe_more(Id::new("question"), rect, PartKind::Dialog, self.title, self.body);
        let left = rect.x + PADDING;
        let title = Rect::new(left, rect.y + TITLE_TOP, text_width, title_height);
        ui.text
            .draw_paragraph(ui.canvas, self.title, title, title_style, MAX_TITLE_LINES);
        let body = Rect::new(left, title.bottom() + TEXT_GAP, text_width, body_height);
        ui.text
            .draw_paragraph(ui.canvas, self.body, body, body_style, MAX_LINES);
        let list = Rect::new(left, body.bottom() + items_gap, text_width, items_height);
        ui.canvas.fill_rounded(list, ITEM_RADIUS, style.palette.control);
        let mut rest = list;
        for (index, item) in items.iter_mut().take(MAX_ITEMS).enumerate() {
            let (row, below) = rest.split_top(ITEM_HEIGHT);
            rest = below;
            show_item(ui, style, index, item, row);
        }

        let count = self.answers.len() as f32;
        let button_width = (text_width - GAP * (count - 1.0)) / count;
        let at = Point::new(rect.x + PADDING, rect.bottom() - PADDING - BUTTON_HEIGHT);
        let mut given = None;
        for (index, answer) in self.answers.iter().enumerate() {
            let x = at.x + index as f32 * (button_width + GAP);
            let place = Rect::new(x, at.y, button_width, BUTTON_HEIGHT);
            let id = Id::new(("answer", index));
            if button(ui, style, id, place, answer.label, answer.kind).is_clicked {
                given = Some(answer.action);
            }
        }
        if ui.shortcut(Modifiers::NONE, Keysym::Escape) {
            given = self.answers.first().map(|answer| answer.action);
        }
        if ui.shortcut(Modifiers::NONE, Keysym::Return) {
            given = self.usual_answer();
        }
        if given.is_some() {
            ui.refresh();
        }
        given
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn usual(kinds: &[ButtonKind]) -> Option<usize> {
        let answers: Vec<Answer<usize>> = kinds
            .iter()
            .enumerate()
            .map(|(action, kind)| Answer {
                label: "",
                kind: *kind,
                action,
            })
            .collect();
        let question = Question {
            title: "",
            body: "",
            answers: &answers,
        };
        question.usual_answer()
    }

    #[test]
    fn enter_never_deletes_anything() {
        assert_eq!(usual(&[ButtonKind::Normal, ButtonKind::Destructive]), None);
        assert_eq!(
            usual(&[ButtonKind::Normal, ButtonKind::Destructive, ButtonKind::Suggested]),
            Some(2)
        );
        assert_eq!(usual(&[ButtonKind::Normal]), Some(0));
    }
}
