//! A question that must be answered before the window goes on.

use rtk::{
    Align, Color, Point, Rect, Size,
    reader::PartKind,
    window::{Id, Keysym, Modifiers, Ui},
};

use super::{ButtonKind, Style, button::button};

const WIDTH: f32 = 380.0;
const PADDING: f32 = 24.0;
const TITLE_HEIGHT: f32 = 32.0;
const BUTTON_HEIGHT: f32 = 36.0;
const GAP: f32 = 12.0;
const RADIUS: f32 = 15.0;
const MAX_LINES: usize = 8;
const SHADE_OPACITY: f32 = 0.45;

/// Darkens the window, draws an empty dialog in its middle and returns where it is.
pub(super) fn draw_dialog(ui: &mut Ui, style: &Style, wanted: Size) -> Rect {
    let area = ui.area;
    ui.canvas.fill(area, Color::BLACK.with_opacity(SHADE_OPACITY));
    let size = Size::new(
        wanted.width.min(area.width - GAP * 2.0),
        wanted.height.min(area.height - GAP * 2.0),
    );
    let rect = Rect::centered_at(area.center(), size);
    ui.canvas.fill_rounded(rect, RADIUS, style.palette.popover);
    ui.canvas
        .stroke_rounded(rect, RADIUS, 1.0, style.palette.popover_border);
    rect
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Answer<A> {
    pub label: &'static str,
    pub kind: ButtonKind,
    pub action: A,
}

/// A title, an explanation and the answers, of which the first is also given by the Escape key.
pub struct Question<'a, A> {
    pub title: &'a str,
    pub body: &'a str,
    pub answers: &'a [Answer<A>],
}

impl<A: Copy> Question<'_, A> {
    /// Returns the answer the Enter key gives, which never deletes anything.
    fn usual_answer(&self) -> Option<A> {
        let is_usual = |answer: &&Answer<A>| answer.kind == ButtonKind::Suggested || self.answers.len() == 1;
        self.answers.iter().find(is_usual).map(|answer| answer.action)
    }

    /// Draws the question last, over everything else, and returns the answer.
    pub fn show(&self, ui: &mut Ui, style: &Style) -> Option<A> {
        let width = WIDTH.min(ui.area.width - GAP * 2.0);
        let text_width = width - PADDING * 2.0;
        let body_style = style.text().align(Align::Center);
        let body_height = ui.text.paragraph_height(self.body, body_style, text_width, MAX_LINES);
        let height = PADDING * 2.0 + TITLE_HEIGHT + body_height + GAP * 2.0 + BUTTON_HEIGHT;
        let rect = draw_dialog(ui, style, Size::new(width, height));
        ui.describe_more(Id::new("question"), rect, PartKind::Dialog, self.title, self.body);
        let (title, rest) = rect.inset(PADDING).split_top(TITLE_HEIGHT);
        ui.text
            .draw(ui.canvas, self.title, title, style.title().align(Align::Center));
        ui.text
            .draw_paragraph(ui.canvas, self.body, rest, body_style, MAX_LINES);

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
