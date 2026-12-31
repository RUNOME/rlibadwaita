//! A list of actions that lies over the window.

use std::borrow::Cow;

use rtk::{
    Align, Point, Rect, Size,
    reader::PartKind,
    window::{Id, Keysym, Modifiers, Ui},
};

use super::{
    ScrollArea, Style,
    menu_rows::{BUTTONS_WIDTH, LOOKS_HEIGHT, LookChoice, ZOOM_HEIGHT, ZoomEvent, show_looks, show_zoom},
    symbol_button,
};

const ROW_HEIGHT: f32 = 32.0;
const LINE_HEIGHT: f32 = 13.0;
const HEADING_HEIGHT: f32 = 28.0;
const PADDING: f32 = 6.0;
const TEXT_MARGIN: f32 = 12.0;
const SHORTCUT_GAP: f32 = 36.0;
const RADIUS: f32 = 15.0;
const ROW_RADIUS: f32 = 9.0;
/// How close a menu comes to the edge of the window.
const EDGE_GAP: f32 = 6.0;
const DISABLED_OPACITY: f32 = 0.5;
/// The space at the start of all rows if one of them has a mark.
const MARK_WIDTH: f32 = 26.0;
const MARK_SIZE: f32 = 14.0;
const ARROW_SIZE: f32 = 16.0;
const STEP_BUTTON: f32 = 28.0;
/// The tip that points to the button of a menu.
const TIP_HEIGHT: f32 = 7.0;
const TIP_WIDTH: f32 = 20.0;
const TIP_GAP: f32 = 5.0;

/// What stands before the text of an action.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Mark {
    #[default]
    None,
    /// One of several choices.
    Choice(bool),
    /// Something that is on or off.
    Check(bool),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum MenuItem<A> {
    Action {
        label: Cow<'static, str>,
        /// Keys that do the same, or nothing.
        shortcut: &'static str,
        action: A,
        is_enabled: bool,
        mark: Mark,
    },
    Line,
    /// Says what the next rows are about.
    Heading(&'static str),
    /// Something that can be less or more, where a missing action means that it is at its end.
    Steps {
        label: &'static str,
        less: Option<A>,
        more: Option<A>,
    },
    /// The size of what a window shows, with actions for less, the usual size and more.
    Zoom {
        percent: u32,
        actions: [A; 3],
    },
    /// The style of the desktop, the light and the dark one.
    Looks {
        chosen: LookChoice,
        actions: [A; 3],
    },
    /// Leads to more actions, which take the place of this menu.
    More {
        label: &'static str,
        items: Vec<MenuItem<A>>,
    },
}

impl<A> MenuItem<A> {
    pub fn new(label: impl Into<Cow<'static, str>>, shortcut: &'static str, action: A) -> Self {
        MenuItem::Action {
            label: label.into(),
            shortcut,
            action,
            is_enabled: true,
            mark: Mark::None,
        }
    }

    /// Shows the action but does not let the user choose it.
    pub fn enabled_if(mut self, is_possible: bool) -> Self {
        if let MenuItem::Action { is_enabled, .. } = &mut self {
            *is_enabled = is_possible;
        }
        self
    }

    /// Shows the action as one of several choices.
    pub fn choice(mut self, is_chosen: bool) -> Self {
        if let MenuItem::Action { mark, .. } = &mut self {
            *mark = Mark::Choice(is_chosen);
        }
        self
    }

    /// Shows the action as something that is on or off.
    pub fn check(mut self, is_on: bool) -> Self {
        if let MenuItem::Action { mark, .. } = &mut self {
            *mark = Mark::Check(is_on);
        }
        self
    }

    fn height(&self) -> f32 {
        match self {
            MenuItem::Action { .. } | MenuItem::More { .. } | MenuItem::Steps { .. } => ROW_HEIGHT,
            MenuItem::Zoom { .. } => ZOOM_HEIGHT,
            MenuItem::Looks { .. } => LOOKS_HEIGHT,
            MenuItem::Heading(_) => HEADING_HEIGHT,
            MenuItem::Line => LINE_HEIGHT,
        }
    }

    fn has_mark(&self) -> bool {
        matches!(self, MenuItem::Action { mark, .. } if *mark != Mark::None)
    }

    /// Returns whether the keyboard can stop here.
    fn is_choice(&self) -> bool {
        matches!(
            self,
            MenuItem::Action { is_enabled: true, .. }
                | MenuItem::More { .. }
                | MenuItem::Steps { .. }
                | MenuItem::Zoom { .. }
                | MenuItem::Looks { .. }
        )
    }
}

/// Where a menu opens.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Anchor {
    At(Point),
    /// Below a button, to which the menu points.
    Below(Rect),
}

/// Which menu of a window is open, if any.
#[derive(Debug)]
pub struct Menu<K> {
    open: Option<(K, Anchor)>,
    /// The row chosen with the arrow keys.
    selected: Option<usize>,
    /// The row whose own actions are shown.
    more: Option<usize>,
    scroll: ScrollArea,
}

impl<K> Default for Menu<K> {
    fn default() -> Self {
        Self {
            open: None,
            selected: None,
            more: None,
            scroll: ScrollArea::default(),
        }
    }
}

/// What the user did with a row.
enum Used<A> {
    Action(A),
    /// The same menu stays open, since the user may want another step.
    Step(A),
    More(usize),
    Back,
}

impl<K: Copy> Menu<K> {
    fn open_at(&mut self, kind: K, anchor: Anchor) {
        *self = Self {
            open: Some((kind, anchor)),
            ..Self::default()
        };
    }

    pub fn open(&mut self, kind: K, at: Point) {
        self.open_at(kind, Anchor::At(at));
    }

    /// Opens a menu that points to its button.
    pub fn open_below(&mut self, kind: K, button: Rect) {
        self.open_at(kind, Anchor::Below(button));
    }

    /// Opens a menu below a button, or closes it.
    pub fn toggle_below(&mut self, kind: K, button: Rect) {
        if self.open.take().is_none() {
            self.open_below(kind, button);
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
        let (_, anchor) = self.open?;
        let more = self.more.and_then(|index| match items.get(index) {
            Some(MenuItem::More { label, items }) => Some((*label, items.as_slice())),
            _ => None,
        });
        let (title, items) = more.map_or((None, items), |(label, items)| (Some(label), items));
        let title_height = if title.is_some() { ROW_HEIGHT } else { 0.0 };
        let content_height = items.iter().map(MenuItem::height).sum::<f32>() + title_height;
        let width = menu_width(ui, style, items, title);
        let rect = place(ui.area, anchor, Size::new(width, content_height + PADDING * 2.0));
        self.follow_keys(ui, items);
        ui.describe(Id::new("menu"), rect, PartKind::Menu, title.unwrap_or("Menu"));
        draw_box(ui, style, rect, anchor);
        let inside = rect.inset(PADDING);
        let selected = self.selected;
        let mut scroll = std::mem::take(&mut self.scroll);
        let used = scroll.show(ui, style, inside, content_height, |ui, content| {
            let mut rest = Rect::new(content.x, content.y, content.width, content_height);
            let mut used = None;
            if let Some(title) = title {
                let (row, below) = rest.split_top(ROW_HEIGHT);
                rest = below;
                if back_row(ui, style, title, row) {
                    used = Some(Used::Back);
                }
            }
            let mark_width = if items.iter().any(MenuItem::has_mark) {
                MARK_WIDTH
            } else {
                0.0
            };
            for (index, item) in items.iter().enumerate() {
                let (row, below) = rest.split_top(item.height());
                rest = below;
                let look = RowLook {
                    index,
                    is_selected: selected == Some(index),
                    mark_width,
                };
                used = show_row(ui, style, look, item, row).or(used);
            }
            used
        });
        self.scroll = scroll;
        // The space between the rows keeps the menu open.
        ui.sense(Id::new("menu"), rect);
        let mut chosen = None;
        match used {
            Some(Used::Action(action)) => {
                chosen = Some(action);
                self.close();
            }
            Some(Used::Step(action)) => chosen = Some(action),
            Some(Used::More(index)) => self.show_more(Some(index)),
            Some(Used::Back) => self.show_more(None),
            None if ui.shortcut(Modifiers::NONE, Keysym::Escape) || ui.take_press() => self.close(),
            None => return None,
        }
        ui.refresh();
        chosen
    }

    /// Shows the actions behind a row, or those of the menu itself.
    fn show_more(&mut self, more: Option<usize>) {
        self.selected = if more.is_some() { None } else { self.more };
        self.more = more;
        self.scroll = ScrollArea::default();
    }

    fn follow_keys<A>(&mut self, ui: &mut Ui, items: &[MenuItem<A>]) {
        let is_choice = |index: &usize| items[*index].is_choice();
        while ui.shortcut(Modifiers::NONE, Keysym::Down) {
            let start = self.selected.map_or(0, |index| index + 1);
            let first = || (0..items.len()).find(is_choice);
            self.selected = (start..items.len()).find(is_choice).or_else(first);
        }
        while ui.shortcut(Modifiers::NONE, Keysym::Up) {
            let end = self.selected.unwrap_or(items.len());
            let last = || (0..items.len()).rev().find(is_choice);
            self.selected = (0..end).rev().find(is_choice).or_else(last);
        }
        if ui.shortcut(Modifiers::NONE, Keysym::Left) && self.more.is_some() {
            self.show_more(None);
            ui.refresh();
        }
    }
}

/// Returns how wide a menu has to be for its texts.
fn menu_width<A>(ui: &mut Ui, style: &Style, items: &[MenuItem<A>], title: Option<&str>) -> f32 {
    let title_width = title.map_or(0.0, |title| {
        ui.text.measure(title, style.bold()).width + (ARROW_SIZE + TEXT_MARGIN * 2.0) * 2.0
    });
    let mut widest = title_width;
    for item in items {
        let width = match item {
            MenuItem::Action { label, shortcut, .. } => {
                let keys = if shortcut.is_empty() {
                    0.0
                } else {
                    SHORTCUT_GAP + ui.text.measure(shortcut, style.text()).width
                };
                ui.text.measure(label, style.text()).width + keys
            }
            MenuItem::More { label, .. } => ui.text.measure(label, style.text()).width + SHORTCUT_GAP + ARROW_SIZE,
            MenuItem::Steps { label, .. } => {
                ui.text.measure(label, style.text()).width + SHORTCUT_GAP + STEP_BUTTON * 2.0
            }
            MenuItem::Zoom { .. } | MenuItem::Looks { .. } => BUTTONS_WIDTH,
            MenuItem::Heading(text) => ui.text.measure(text, style.small()).width,
            MenuItem::Line => 0.0,
        };
        widest = widest.max(width.ceil());
    }
    let mark_width = if items.iter().any(MenuItem::has_mark) {
        MARK_WIDTH
    } else {
        0.0
    };
    widest + mark_width + (TEXT_MARGIN + PADDING) * 2.0
}

/// Finds a place for a menu where all of it is inside the window.
fn place(area: Rect, anchor: Anchor, size: Size) -> Rect {
    let height = size.height.min(area.height - EDGE_GAP * 2.0);
    let (x, y) = match anchor {
        Anchor::At(at) => (at.x, at.y),
        Anchor::Below(button) => (
            button.center().x - size.width / 2.0,
            button.bottom() + TIP_HEIGHT + TIP_GAP,
        ),
    };
    let x = x.min(area.right() - size.width - EDGE_GAP).max(area.x + EDGE_GAP);
    let y = y.min(area.bottom() - height - EDGE_GAP).max(area.y + EDGE_GAP);
    Rect::new(x.round(), y.round(), size.width, height)
}

/// Draws the tip over the top edge of a menu.
fn draw_tip(ui: &mut Ui, style: &Style, menu: Rect, x: f32) {
    let x = x
        .min(menu.right() - RADIUS - TIP_WIDTH / 2.0)
        .max(menu.x + RADIUS + TIP_WIDTH / 2.0);
    let base = menu.y + 1.0;
    let corners = [
        Point::new(x - TIP_WIDTH / 2.0, base),
        Point::new(x, menu.y - TIP_HEIGHT),
        Point::new(x + TIP_WIDTH / 2.0, base),
    ];
    ui.canvas.fill_shape(&corners, style.palette.popover);
    ui.canvas.stroke_lines(&corners, 1.0, style.palette.popover_border);
}

/// Draws an empty box that points to its button, over everything else, and returns the space in it.
pub fn popover(ui: &mut Ui, style: &Style, name: &str, button: Rect, size: Size) -> Rect {
    let anchor = Anchor::Below(button);
    let rect = place(ui.area, anchor, size);
    ui.describe(Id::new("popover"), rect, PartKind::Dialog, name);
    draw_box(ui, style, rect, anchor);
    rect.inset(PADDING)
}

fn draw_box(ui: &mut Ui, style: &Style, rect: Rect, anchor: Anchor) {
    style.shadow(ui, rect, RADIUS);
    ui.canvas.fill_rounded(rect, RADIUS, style.palette.popover);
    ui.canvas
        .stroke_rounded(rect, RADIUS, 1.0, style.palette.popover_border);
    if let Anchor::Below(button) = anchor
        && rect.y > button.bottom()
    {
        draw_tip(ui, style, rect, button.center().x);
    }
}

/// Draws the row that leads back and returns whether it was used.
fn back_row(ui: &mut Ui, style: &Style, title: &str, row: Rect) -> bool {
    let id = Id::new("menu-back");
    let response = ui.sense(id, row);
    ui.describe(id, row, PartKind::Button, "Back");
    if response.is_hovered {
        ui.canvas.fill_rounded(row, ROW_RADIUS, style.palette.control);
    }
    let (arrow, _) = row.split_left(TEXT_MARGIN * 2.0 + ARROW_SIZE);
    style.symbol(ui, "go-previous-symbolic", arrow, style.palette.text);
    ui.text.draw(ui.canvas, title, row, style.bold().align(Align::Center));
    response.is_clicked
}

#[derive(Clone, Copy)]
struct RowLook {
    index: usize,
    is_selected: bool,
    mark_width: f32,
}

fn draw_mark(ui: &mut Ui, style: &Style, mark: Mark, at: Point, opacity: f32) {
    const RING_WIDTH: f32 = 2.0;
    const DOT_RADIUS: f32 = 3.0;
    let place = Rect::centered_at(at, Size::new(MARK_SIZE, MARK_SIZE));
    let radius = MARK_SIZE / 2.0;
    let palette = &style.palette;
    match mark {
        Mark::None | Mark::Check(false) => {}
        Mark::Check(true) => style.symbol(ui, "object-select-symbolic", place, palette.text.faded(opacity)),
        Mark::Choice(false) => {
            ui.canvas
                .stroke_rounded(place.inset(1.0), radius - 1.0, RING_WIDTH, palette.control_hover)
        }
        Mark::Choice(true) => {
            ui.canvas.fill_circle(at, radius, palette.accent.faded(opacity));
            ui.canvas
                .fill_circle(at, DOT_RADIUS, palette.accent_text.faded(opacity));
        }
    }
}

/// Draws a row and returns what the user did with it.
fn show_row<A: Copy>(ui: &mut Ui, style: &Style, look: RowLook, item: &MenuItem<A>, row: Rect) -> Option<Used<A>> {
    let start = row.x + TEXT_MARGIN + look.mark_width;
    let inside = Rect::new(start, row.y, row.right() - TEXT_MARGIN - start, row.height);
    match item {
        MenuItem::Line => {
            let line = Rect::new(row.x, row.center().y, row.width, 1.0);
            ui.canvas.fill(line, style.palette.popover_border);
            None
        }
        MenuItem::Heading(text) => {
            ui.text.draw(ui.canvas, text, inside, style.small());
            ui.describe_text(row, PartKind::Heading, text);
            None
        }
        MenuItem::Steps { label, less, more } => show_steps(ui, style, look, label, [*less, *more], row, inside),
        MenuItem::Zoom { percent, actions } => {
            let event = show_zoom(ui, style, *percent, look.is_selected, row)?;
            let [less, reset, more] = *actions;
            Some(Used::Step(match event {
                ZoomEvent::Less => less,
                ZoomEvent::Reset => reset,
                ZoomEvent::More => more,
            }))
        }
        MenuItem::Looks { chosen, actions } => {
            let index = show_looks(ui, style, *chosen, look.is_selected, row)?;
            Some(Used::Step(actions[index]))
        }
        MenuItem::Action { .. } | MenuItem::More { .. } => show_action(ui, style, look, item, row, inside),
    }
}

fn show_steps<A: Copy>(
    ui: &mut Ui,
    style: &Style,
    look: RowLook,
    label: &str,
    steps: [Option<A>; 2],
    row: Rect,
    inside: Rect,
) -> Option<Used<A>> {
    ui.text.draw(ui.canvas, label, inside, style.text());
    let names = [
        ("Less", "list-remove-symbolic", Keysym::Left),
        ("More", "list-add-symbolic", Keysym::Right),
    ];
    let mut used = None;
    for (index, ((name, symbol, key), action)) in names.into_iter().zip(steps).enumerate() {
        let x = row.right() - STEP_BUTTON * (names.len() - index) as f32;
        let place = Rect::new(x, row.center().y - STEP_BUTTON / 2.0, STEP_BUTTON, STEP_BUTTON).inset(2.0);
        let Some(action) = action else {
            style.symbol(ui, symbol, place, style.palette.control_hover);
            continue;
        };
        ui.canvas.fill_rounded(place, place.height / 2.0, style.palette.control);
        ui.name_next(&format!("{name} {label}"));
        let is_clicked = symbol_button(ui, style, Id::new(("menu-step", index)), place, symbol, false).is_clicked;
        if is_clicked || (look.is_selected && ui.shortcut(Modifiers::NONE, key)) {
            used = Some(Used::Step(action));
        }
    }
    if look.is_selected {
        ui.canvas
            .stroke_rounded(row, ROW_RADIUS, 1.0, style.palette.control_hover);
    }
    used
}

fn show_action<A: Copy>(
    ui: &mut Ui,
    style: &Style,
    look: RowLook,
    item: &MenuItem<A>,
    row: Rect,
    inside: Rect,
) -> Option<Used<A>> {
    let (label, shortcut, is_enabled, mark, used) = match item {
        MenuItem::Action {
            label,
            shortcut,
            action,
            is_enabled,
            mark,
        } => (label.as_ref(), *shortcut, *is_enabled, *mark, Used::Action(*action)),
        MenuItem::More { label, .. } => (*label, "", true, Mark::None, Used::More(look.index)),
        MenuItem::Line
        | MenuItem::Heading(_)
        | MenuItem::Steps { .. }
        | MenuItem::Zoom { .. }
        | MenuItem::Looks { .. } => return None,
    };
    let id = Id::new(("menu-row", look.index));
    let response = ui.sense(id, row);
    let detail = match (is_enabled, mark) {
        (false, _) => "Not available",
        (true, Mark::Choice(true) | Mark::Check(true)) => "On",
        (true, _) => shortcut,
    };
    ui.describe_more(id, row, PartKind::MenuItem, label, detail);
    if look.is_selected {
        ui.read(id);
    }
    if is_enabled && (response.is_hovered || look.is_selected) {
        ui.canvas.fill_rounded(row, ROW_RADIUS, style.palette.control);
    }
    let opacity = if is_enabled { 1.0 } else { DISABLED_OPACITY };
    let mark_at = Point::new(row.x + TEXT_MARGIN + MARK_SIZE / 2.0, row.center().y);
    draw_mark(ui, style, mark, mark_at, opacity);
    let mut text = style.text();
    text.color = text.color.faded(opacity);
    ui.text.draw(ui.canvas, label, inside, text);
    let keys = rtk::TextStyle {
        color: style.palette.dim_text.faded(opacity),
        ..style.text().align(Align::End)
    };
    ui.text.draw(ui.canvas, shortcut, inside, keys);
    if matches!(item, MenuItem::More { .. }) {
        let arrow = Rect::new(inside.right() - ARROW_SIZE, row.y, ARROW_SIZE, row.height);
        style.symbol(ui, "go-next-symbolic", arrow, style.palette.dim_text);
    }
    let is_used = look.is_selected
        && [Keysym::Return, Keysym::KP_Enter, Keysym::space]
            .into_iter()
            .any(|key| ui.shortcut(Modifiers::NONE, key));
    (is_enabled && (response.is_clicked || is_used)).then_some(used)
}

#[cfg(test)]
mod tests {
    use super::*;

    const WINDOW: Rect = Rect::new(0.0, 0.0, 400.0, 300.0);

    #[test]
    fn a_menu_stays_inside_the_window() {
        let size = Size::new(100.0, 80.0);
        let corner = place(WINDOW, Anchor::At(Point::new(390.0, 290.0)), size);
        assert!(corner.right() <= WINDOW.right() - EDGE_GAP && corner.bottom() <= WINDOW.bottom() - EDGE_GAP);
        let long = place(WINDOW, Anchor::At(Point::new(0.0, 0.0)), Size::new(100.0, 900.0));
        assert_eq!((long.y, long.height), (EDGE_GAP, WINDOW.height - EDGE_GAP * 2.0));
    }

    #[test]
    fn a_menu_of_a_button_is_in_the_middle_below_it() {
        let button = Rect::new(150.0, 6.0, 34.0, 34.0);
        let menu = place(WINDOW, Anchor::Below(button), Size::new(100.0, 80.0));
        assert_eq!(menu.center().x, button.center().x);
        assert_eq!(menu.y, button.bottom() + TIP_HEIGHT + TIP_GAP);
    }

    #[test]
    fn only_rows_that_do_something_are_chosen_with_the_keyboard() {
        let items = [
            MenuItem::Heading("Sort"),
            MenuItem::Line,
            MenuItem::new("Off", "", 1).enabled_if(false),
            MenuItem::new("On", "", 2).choice(true),
            MenuItem::More {
                label: "More",
                items: Vec::new(),
            },
        ];
        let choices: Vec<bool> = items.iter().map(MenuItem::is_choice).collect();
        assert_eq!(choices, [false, false, false, true, true]);
    }
}
