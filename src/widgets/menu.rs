//! A list of actions that lies over the window.

use std::borrow::Cow;

use rtk::{
    Align, Color, Point, Rect, Size,
    reader::PartKind,
    window::{Id, Keysym, Modifiers, Ui},
};

use super::Style;

const ROW_HEIGHT: f32 = 32.0;
const LINE_HEIGHT: f32 = 13.0;
const PADDING: f32 = 6.0;
const TEXT_MARGIN: f32 = 12.0;
const SHORTCUT_GAP: f32 = 36.0;
const RADIUS: f32 = 12.0;
const ROW_RADIUS: f32 = 7.0;
/// How close a menu comes to the edge of the window.
const EDGE_GAP: f32 = 6.0;
const DISABLED_OPACITY: f32 = 0.4;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum MenuItem<A> {
    Action {
        label: Cow<'static, str>,
        /// Keys that do the same, or nothing.
        shortcut: &'static str,
        action: A,
        is_enabled: bool,
    },
    Line,
}

impl<A> MenuItem<A> {
    pub fn new(label: impl Into<Cow<'static, str>>, shortcut: &'static str, action: A) -> Self {
        MenuItem::Action {
            label: label.into(),
            shortcut,
            action,
            is_enabled: true,
        }
    }

    /// Shows the action but does not let the user choose it.
    pub fn enabled_if(self, is_possible: bool) -> Self {
        match self {
            MenuItem::Action {
                label,
                shortcut,
                action,
                ..
            } => MenuItem::Action {
                label,
                shortcut,
                action,
                is_enabled: is_possible,
            },
            MenuItem::Line => MenuItem::Line,
        }
    }

    fn height(&self) -> f32 {
        match self {
            MenuItem::Action { .. } => ROW_HEIGHT,
            MenuItem::Line => LINE_HEIGHT,
        }
    }
}

/// Which menu of a window is open, if any.
#[derive(Debug)]
pub struct Menu<K> {
    open: Option<(K, Point)>,
    /// The row chosen with the arrow keys.
    selected: Option<usize>,
}

impl<K> Default for Menu<K> {
    fn default() -> Self {
        Self {
            open: None,
            selected: None,
        }
    }
}

impl<K: Copy> Menu<K> {
    pub fn open(&mut self, kind: K, at: Point) {
        self.open = Some((kind, at));
        self.selected = None;
    }

    /// Opens a menu below a button, or closes it.
    pub fn toggle_below(&mut self, kind: K, button: Rect) {
        const GAP: f32 = 6.0;
        if self.open.take().is_none() {
            self.open(kind, Point::new(button.x, button.bottom() + GAP));
        }
    }

    pub fn close(&mut self) {
        self.open = None;
    }

    pub fn is_open(&self) -> bool {
        self.open.is_some()
    }

    pub fn kind(&self) -> Option<K> {
        self.open.map(|(kind, _)| kind)
    }

    /// Draws the open menu last, over everything else, and returns the chosen action.
    pub fn show<A: Copy>(&mut self, ui: &mut Ui, style: &Style, items: &[MenuItem<A>]) -> Option<A> {
        let (_, at) = self.open?;
        let rect = self.place(ui, style, items, at);
        self.follow_keys(ui, items);
        ui.describe(Id::new("menu"), rect, PartKind::Menu, "Menu");
        style.shadow(ui, rect, RADIUS);
        ui.canvas.fill_rounded(rect, RADIUS, style.palette.popover);
        ui.canvas
            .stroke_rounded(rect, RADIUS, 1.0, style.palette.popover_border);
        let mut chosen = None;
        let mut rest = rect.inset(PADDING);
        for (index, item) in items.iter().enumerate() {
            let (row, below) = rest.split_top(item.height());
            rest = below;
            if let Some(action) = self.row(ui, style, index, item, row) {
                chosen = Some(action);
            }
        }
        // The space between the rows keeps the menu open.
        ui.sense(Id::new("menu"), rect);
        let is_dismissed = ui.shortcut(Modifiers::NONE, Keysym::Escape) || ui.take_press();
        if chosen.is_some() || is_dismissed {
            self.close();
            ui.refresh();
        }
        chosen
    }

    fn place<A>(&self, ui: &mut Ui, style: &Style, items: &[MenuItem<A>], at: Point) -> Rect {
        let mut text_width: f32 = 0.0;
        for item in items {
            if let MenuItem::Action { label, shortcut, .. } = item {
                let mut width = ui.text.measure(label, style.text()).width;
                if !shortcut.is_empty() {
                    width += SHORTCUT_GAP + ui.text.measure(shortcut, style.small()).width;
                }
                text_width = text_width.max(width);
            }
        }
        let height = items.iter().map(MenuItem::height).sum::<f32>() + PADDING * 2.0;
        let size = Size::new(text_width + (TEXT_MARGIN + PADDING) * 2.0, height);
        let x = at.x.min(ui.area.right() - size.width - EDGE_GAP).max(EDGE_GAP);
        let y = at.y.min(ui.area.bottom() - size.height - EDGE_GAP).max(EDGE_GAP);
        Rect::new(x, y, size.width, size.height)
    }

    fn follow_keys<A>(&mut self, ui: &mut Ui, items: &[MenuItem<A>]) {
        let is_choice = |index: &usize| matches!(items[*index], MenuItem::Action { is_enabled: true, .. });
        while ui.shortcut(Modifiers::NONE, Keysym::Down) {
            let start = self.selected.map_or(0, |index| index + 1);
            self.selected = (start..items.len()).find(is_choice).or(self.selected);
        }
        while ui.shortcut(Modifiers::NONE, Keysym::Up) {
            let end = self.selected.unwrap_or(items.len());
            self.selected = (0..end).rev().find(is_choice).or(self.selected);
        }
    }

    fn row<A: Copy>(&self, ui: &mut Ui, style: &Style, index: usize, item: &MenuItem<A>, row: Rect) -> Option<A> {
        let MenuItem::Action {
            label,
            shortcut,
            action,
            is_enabled,
        } = item
        else {
            let line = Rect::new(row.x, row.center().y, row.width, 1.0);
            ui.canvas.fill(line, style.palette.popover_border);
            return None;
        };
        let id = Id::new(("menu-row", index));
        let response = ui.sense(id, row);
        let is_selected = self.selected == Some(index);
        let detail = if *is_enabled { shortcut } else { "Not available" };
        ui.describe_more(id, row, PartKind::MenuItem, label, detail);
        if is_selected {
            ui.read(id);
        }
        let faded = |color: Color| {
            if *is_enabled {
                color
            } else {
                color.with_opacity(DISABLED_OPACITY)
            }
        };
        if *is_enabled && (response.is_hovered || is_selected) {
            ui.canvas.fill_rounded(row, ROW_RADIUS, style.palette.control);
        }
        let inside = Rect::new(row.x + TEXT_MARGIN, row.y, row.width - TEXT_MARGIN * 2.0, row.height);
        let mut text = style.text();
        text.color = faded(text.color);
        ui.text.draw(ui.canvas, label, inside, text);
        ui.text
            .draw(ui.canvas, shortcut, inside, style.small().align(Align::End));
        let is_used = is_selected && ui.shortcut(Modifiers::NONE, Keysym::Return);
        (*is_enabled && (response.is_clicked || is_used)).then_some(*action)
    }
}
