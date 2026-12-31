//! Tabs for several documents in one window.

use rtk::{
    Align, Color, Rect,
    reader::PartKind,
    window::{Id, Ui},
};

use super::Style;

pub const TAB_BAR_HEIGHT: f32 = 40.0;
const PADDING: f32 = 5.0;
const CLOSE_WIDTH: f32 = 26.0;
const RADIUS: f32 = 8.0;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TabAction {
    Select(usize),
    Close(usize),
}

/// Draws the tabs at the top of an area and returns the rest of it with what the user did.
pub fn tab_bar(
    ui: &mut Ui,
    style: &Style,
    area: Rect,
    titles: &[String],
    selected: usize,
) -> (Rect, Option<TabAction>) {
    let (bar, rest) = area.split_top(TAB_BAR_HEIGHT);
    let width = (bar.width - PADDING) / titles.len().max(1) as f32;
    let mut action = None;
    for (index, title) in titles.iter().enumerate() {
        let x = bar.x + PADDING + index as f32 * width;
        let tab = Rect::new(x, bar.y + PADDING, width - PADDING, TAB_BAR_HEIGHT - PADDING * 2.0);
        let close = Rect::new(tab.right() - CLOSE_WIDTH, tab.y, CLOSE_WIDTH, tab.height);
        let is_near = ui.pointer_in(tab).is_some();
        let on_close = ui.sense(Id::new(("tab-close", index)), close);
        let on_tab = ui.sense(Id::new(("tab", index)), tab);
        ui.describe(Id::new(("tab", index)), tab, PartKind::Tab(index == selected), title);
        let close_name = format!("Close {title}");
        ui.describe(Id::new(("tab-close", index)), close, PartKind::Button, &close_name);
        let at_rest = if index == selected {
            style.palette.control
        } else {
            Color::TRANSPARENT
        };
        let color = style.control_color(on_tab, at_rest);
        ui.canvas.fill_rounded(tab, RADIUS, color);
        let text_area = Rect::new(
            tab.x + CLOSE_WIDTH,
            tab.y,
            (tab.width - CLOSE_WIDTH * 2.0).max(0.0),
            tab.height,
        );
        ui.text
            .draw(ui.canvas, title, text_area, style.bold().align(Align::Center));
        if is_near || index == selected {
            if on_close.is_hovered {
                let circle = close.inset(PADDING / 2.0);
                ui.canvas.fill_rounded(circle, RADIUS, style.palette.control_hover);
            }
            style.symbol(ui, "window-close-symbolic", close, style.palette.text);
        }
        if on_tab.pressed.is_some() {
            action = Some(TabAction::Select(index));
        }
        if on_close.is_clicked {
            action = Some(TabAction::Close(index));
        }
    }
    if action.is_some() {
        ui.refresh();
    }
    (rest, action)
}
