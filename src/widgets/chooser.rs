//! A list over the window to pick one of many values.

use rtk::{
    Align, Color, Rect, Size,
    reader::PartKind,
    window::{Id, Keysym, Modifiers, Ui},
};

use super::{ButtonKind, FieldEvent, ScrollArea, Style, TextField, button, question::draw_dialog};

const WIDTH: f32 = 400.0;
const MAX_HEIGHT: f32 = 460.0;
const PADDING: f32 = 14.0;
const TITLE_HEIGHT: f32 = 34.0;
const ROW_HEIGHT: f32 = 36.0;
const ROW_RADIUS: f32 = 8.0;
const MARK_SIZE: f32 = 16.0;
/// Longer lists do not fit without scrolling and can be searched.
const MAX_PLAIN_ROWS: usize = 9;
const LIST_PADDING: f32 = 6.0;
const LIST_RADIUS: f32 = 12.0;
const LIST_EDGE_GAP: f32 = 6.0;
const MAX_LIST_WIDTH: f32 = 420.0;

/// What the user decided.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ChooserEvent {
    /// The position in the whole list.
    Chosen(usize),
    Cancelled,
}

#[derive(Debug)]
pub struct Chooser {
    title: &'static str,
    items: Vec<String>,
    chosen: Option<usize>,
    /// The row the keyboard is at, among those that are shown.
    cursor: usize,
    search: TextField,
    scroll: ScrollArea,
    is_new: bool,
    /// Whether somebody else looks for the items that fit to the search.
    is_finder: bool,
    /// The control the list opens at, or nothing for a list in the middle of the window.
    anchor: Option<Rect>,
}

/// Returns the positions of the items that contain a text.
fn matching(items: &[String], text: &str) -> Vec<usize> {
    let text = text.trim().to_lowercase();
    let is_wanted = |item: &String| item.to_lowercase().contains(&text);
    (0..items.len()).filter(|index| is_wanted(&items[*index])).collect()
}

impl Chooser {
    pub fn new(title: &'static str, items: Vec<String>, chosen: Option<usize>) -> Self {
        Self {
            title,
            items,
            chosen,
            cursor: chosen.unwrap_or_default(),
            search: TextField::default(),
            scroll: ScrollArea::default(),
            is_new: true,
            is_finder: false,
            anchor: None,
        }
    }

    /// Asks for something from a collection that is too large for a list, whose owner sets the items after each search.
    pub fn finder(title: &'static str) -> Self {
        Self {
            is_finder: true,
            ..Self::new(title, Vec::new(), None)
        }
    }

    /// Returns what the user looks for.
    pub fn searched(&self) -> &str {
        self.search.text()
    }

    /// Replaces the list with what was found.
    pub fn set_items(&mut self, items: Vec<String>) {
        self.items = items;
        self.cursor = 0;
    }

    /// Returns the positions of the items that fit to the search.
    fn shown(&self) -> Vec<usize> {
        if self.is_finder {
            (0..self.items.len()).collect()
        } else {
            matching(&self.items, self.search.text())
        }
    }

    /// Opens a short list at the control the user just used.
    pub fn at_control(mut self, ui: &Ui) -> Self {
        self.anchor = ui.used_place();
        self
    }

    /// Draws the list last, over everything else.
    pub fn show(&mut self, ui: &mut Ui, style: &Style) -> Option<ChooserEvent> {
        match self.anchor {
            Some(anchor) => self.show_list(ui, style, anchor),
            None => self.show_dialog(ui, style),
        }
    }

    /// Returns where the list fits, below the control or else above it.
    fn list_place(&self, ui: &mut Ui, style: &Style, anchor: Rect) -> Rect {
        const LIST_GAP: f32 = 2.0;
        let widths = self.items.iter().map(|item| ui.text.measure(item, style.text()).width);
        let text_width = widths.fold(0.0, f32::max);
        let width = (text_width + MARK_SIZE + PADDING * 3.0 + LIST_PADDING * 2.0).min(MAX_LIST_WIDTH);
        let wanted = self.items.len() as f32 * ROW_HEIGHT + LIST_PADDING * 2.0;
        let below = ui.area.bottom() - LIST_EDGE_GAP - anchor.bottom() - LIST_GAP;
        let above = anchor.y - LIST_GAP - ui.area.y - LIST_EDGE_GAP;
        let is_below = wanted <= below || below >= above;
        let height = wanted.min(if is_below { below } else { above }).max(ROW_HEIGHT);
        let y = if is_below {
            anchor.bottom() + LIST_GAP
        } else {
            anchor.y - LIST_GAP - height
        };
        let x = (anchor.right() - width).max(ui.area.x + LIST_EDGE_GAP);
        Rect::new(x, y, width, height)
    }

    fn show_list(&mut self, ui: &mut Ui, style: &Style, anchor: Rect) -> Option<ChooserEvent> {
        let rect = self.list_place(ui, style, anchor);
        ui.describe(Id::new("chooser"), rect, PartKind::Menu, self.title);
        style.shadow(ui, rect, LIST_RADIUS);
        ui.canvas.fill_rounded(rect, LIST_RADIUS, style.palette.popover);
        ui.canvas
            .stroke_rounded(rect, LIST_RADIUS, 1.0, style.palette.popover_border);
        self.follow_arrows(ui);
        let list = rect.inset(LIST_PADDING);
        if std::mem::take(&mut self.is_new) {
            self.reveal(list.height);
        }
        let shown: Vec<usize> = (0..self.items.len()).collect();
        let picked = self.show_rows(ui, style, list, &shown);
        // The space around the rows keeps the list open.
        ui.sense(Id::new("chooser"), rect);
        let is_accepted = [Keysym::Return, Keysym::KP_Enter, Keysym::space]
            .into_iter()
            .any(|key| ui.shortcut(Modifiers::NONE, key));
        if let Some(position) = picked.or_else(|| is_accepted.then_some(self.cursor)) {
            return Some(ChooserEvent::Chosen(position));
        }
        let is_cancelled = ui.shortcut(Modifiers::NONE, Keysym::Escape) || ui.take_press();
        is_cancelled.then_some(ChooserEvent::Cancelled)
    }

    fn show_dialog(&mut self, ui: &mut Ui, style: &Style) -> Option<ChooserEvent> {
        let can_search = self.is_finder || self.items.len() > MAX_PLAIN_ROWS;
        let bars = TITLE_HEIGHT * if can_search { 3.0 } else { 2.0 } + PADDING * 4.0;
        let wanted = self.items.len() as f32 * ROW_HEIGHT + bars;
        let height = if self.is_finder {
            MAX_HEIGHT
        } else {
            wanted.min(MAX_HEIGHT)
        };
        let rect = draw_dialog(ui, style, Size::new(WIDTH, height));
        ui.describe(Id::new("chooser"), rect, PartKind::Dialog, self.title);
        let (title, mut rest) = rect.inset(PADDING).split_top(TITLE_HEIGHT);
        ui.text
            .draw(ui.canvas, self.title, title, style.bold().align(Align::Center));

        self.follow_arrows(ui);
        let field = Id::new("chooser-search");
        let is_new = std::mem::take(&mut self.is_new);
        let mut is_accepted = false;
        let mut is_cancelled = false;
        if can_search {
            if is_new {
                ui.focus(field);
            }
            let (place, below) = rest.split_top(TITLE_HEIGHT);
            (_, rest) = below.split_top(PADDING);
            match self.search.show(ui, style, field, place, "Search") {
                Some(FieldEvent::Submitted) => is_accepted = true,
                Some(FieldEvent::Dismissed) => is_cancelled = true,
                Some(FieldEvent::Changed) => {
                    self.cursor = 0;
                    self.scroll = ScrollArea::default();
                }
                None => {}
            }
        }
        let (list, bottom) = rest.split_top(rest.height - TITLE_HEIGHT - PADDING);
        let (_, bottom) = bottom.split_top(PADDING);
        let shown = self.shown();
        self.cursor = self.cursor.min(shown.len().saturating_sub(1));
        if is_new {
            self.reveal(list.height);
        }
        let picked = self.show_rows(ui, style, list, &shown);

        let cancel = button(
            ui,
            style,
            Id::new("chooser-cancel"),
            bottom,
            "Cancel",
            ButtonKind::Normal,
        );
        is_accepted |= ui.shortcut(Modifiers::NONE, Keysym::Return);
        is_cancelled |= cancel.is_clicked || ui.shortcut(Modifiers::NONE, Keysym::Escape);
        if is_cancelled {
            return Some(ChooserEvent::Cancelled);
        }
        let accepted = shown.get(self.cursor).copied().filter(|_| is_accepted);
        picked.or(accepted).map(ChooserEvent::Chosen)
    }

    fn reveal(&mut self, height: f32) {
        self.scroll.reveal(self.cursor as f32 * ROW_HEIGHT, ROW_HEIGHT, height);
    }

    /// Moves through the list before the search field can take the keys.
    fn follow_arrows(&mut self, ui: &mut Ui) {
        let count = self.shown().len();
        let mut has_moved = false;
        while ui.shortcut(Modifiers::NONE, Keysym::Down) {
            self.cursor = (self.cursor + 1).min(count.saturating_sub(1));
            has_moved = true;
        }
        while ui.shortcut(Modifiers::NONE, Keysym::Up) {
            self.cursor = self.cursor.saturating_sub(1);
            has_moved = true;
        }
        if has_moved {
            const SHOWN_ROWS: f32 = 6.0;
            self.reveal(SHOWN_ROWS * ROW_HEIGHT);
            ui.refresh();
        }
    }

    fn show_rows(&mut self, ui: &mut Ui, style: &Style, area: Rect, shown: &[usize]) -> Option<usize> {
        let mut picked = None;
        let height = shown.len() as f32 * ROW_HEIGHT;
        let Self {
            scroll,
            items,
            chosen,
            cursor,
            ..
        } = self;
        scroll.show(ui, style, area, height, |ui, content| {
            for (position, index) in shown.iter().enumerate() {
                let y = content.y + position as f32 * ROW_HEIGHT;
                let row = Rect::new(content.x, y, content.width, ROW_HEIGHT);
                if row.intersection(&area).height <= 0.0 {
                    continue;
                }
                let id = Id::new(("chooser-row", *index));
                let response = ui.sense(id, row);
                ui.describe(id, row, PartKind::Choice(*chosen == Some(*index)), &items[*index]);
                if position == *cursor {
                    ui.read(id);
                }
                let at_rest = if position == *cursor {
                    style.palette.control
                } else {
                    Color::TRANSPARENT
                };
                let color = style.control_color(response, at_rest);
                ui.canvas.fill_rounded(row, ROW_RADIUS, color);
                let inside = Rect::new(row.x + PADDING, row.y, row.width - PADDING * 2.0, row.height);
                let (text, mark) = inside.split_left(inside.width - MARK_SIZE);
                ui.text.draw(ui.canvas, &items[*index], text, style.text());
                if *chosen == Some(*index) {
                    style.symbol(ui, "object-select-symbolic", mark, style.palette.text);
                }
                if response.is_clicked {
                    picked = Some(*index);
                }
            }
        });
        picked
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_search_keeps_the_positions_of_the_whole_list() {
        let items = ["German", "French", "German (Austria)"].map(str::to_owned);
        assert_eq!(matching(&items, " german"), [0, 2]);
        assert_eq!(matching(&items, ""), [0, 1, 2]);
        assert!(matching(&items, "x").is_empty());
    }
}
