//! An area that shows part of something taller.

use std::time::{Duration, Instant};

use rtk::{
    Rect,
    window::{Id, Ui},
};

use super::Style;

const BAR_WIDTH: f32 = 6.0;
const WIDE_BAR_WIDTH: f32 = 9.0;
const BAR_MARGIN: f32 = 3.0;
/// The part at the side where the pointer grabs the bar.
const GRAB_WIDTH: f32 = 14.0;
const MIN_BAR_LENGTH: f32 = 36.0;
/// What stays visible around the control that the keyboard went to.
const FOCUS_MARGIN: f32 = 24.0;
const BAR_OPACITY: f32 = 0.45;
/// How long the bar stays after the last scrolling.
const BAR_TIME: Duration = Duration::from_millis(1200);

#[derive(Debug, Default)]
pub struct ScrollArea {
    /// How much is hidden above.
    offset: f32,
    /// Where in the bar the pointer holds it.
    grabbed_at: Option<f32>,
    moved_at: Option<Instant>,
}

impl ScrollArea {
    pub fn offset(&self) -> f32 {
        self.offset
    }

    pub fn scroll_to(&mut self, offset: f32) {
        self.offset = offset;
    }

    /// Scrolls just far enough to show a part of the content.
    pub fn reveal(&mut self, top: f32, height: f32, area_height: f32) {
        self.offset = self.offset.min(top).max(top + height - area_height).max(0.0);
    }

    /// Draws the content, whose top left corner is where the given rectangle starts.
    pub fn show<T>(
        &mut self,
        ui: &mut Ui,
        style: &Style,
        area: Rect,
        content_height: f32,
        draw: impl FnOnce(&mut Ui, Rect) -> T,
    ) -> T {
        let hidden = (content_height - area.height).max(0.0);
        if let Some(step) = ui.take_scroll(area) {
            self.offset += step.y;
            self.moved_at = Some(ui.input.now);
        }
        let bar_length = (area.height * area.height / content_height.max(1.0))
            .clamp(MIN_BAR_LENGTH, area.height.max(MIN_BAR_LENGTH));
        let bar_travel = (area.height - bar_length).max(1.0);
        let grip = Rect::new(area.right() - GRAB_WIDTH, area.y, GRAB_WIDTH, area.height);
        let bar = (hidden > 0.0).then(|| ui.sense(Id::new(("scroll-bar", area.x.to_bits(), area.y.to_bits())), grip));
        if let Some(bar) = bar {
            let bar_top = area.y + self.offset / hidden * bar_travel;
            if let Some((at, _)) = bar.pressed {
                let is_on_bar = (bar_top..bar_top + bar_length).contains(&at.y);
                self.grabbed_at = Some(if is_on_bar { at.y - bar_top } else { bar_length / 2.0 });
            }
            match (self.grabbed_at, ui.input.pointer) {
                (Some(grabbed_at), Some(pointer)) if bar.is_held => {
                    self.offset = (pointer.y - grabbed_at - area.y) / bar_travel * hidden;
                }
                _ => self.grabbed_at = None,
            }
        }
        // Whole pixels keep the text sharp.
        let scale = ui.canvas.scale();
        self.offset = (self.offset.clamp(0.0, hidden) * scale).round() / scale;
        let content = Rect::new(area.x, area.y - self.offset, area.width, content_height);
        let result = ui.clipped(area, |ui| draw(ui, content));
        if let Some(place) = ui.take_focus_place(content) {
            let before = self.offset;
            let top = place.y - content.y - FOCUS_MARGIN;
            self.reveal(top, place.height + FOCUS_MARGIN * 2.0, area.height);
            if self.offset != before {
                self.moved_at = Some(ui.input.now);
                ui.refresh();
            }
        }

        let age = self.moved_at.map(|moved_at| ui.input.now - moved_at);
        let is_wide = bar.is_some_and(|bar| bar.is_hovered || bar.is_held);
        let is_recent = age.is_some_and(|age| age < BAR_TIME);
        if hidden > 0.0 && (is_wide || is_recent) {
            let width = if is_wide { WIDE_BAR_WIDTH } else { BAR_WIDTH };
            let top = area.y + self.offset / hidden * bar_travel;
            let rect = Rect::new(area.right() - width - BAR_MARGIN, top, width, bar_length);
            let color = style.palette.text.with_opacity(BAR_OPACITY);
            ui.canvas.fill_rounded(rect, width / 2.0, color);
        }
        if let Some(age) = age.filter(|_| is_recent) {
            ui.redraw_after(BAR_TIME - age);
        }
        result
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn revealing_moves_only_as_far_as_needed() {
        const AREA_HEIGHT: f32 = 100.0;
        let mut area = ScrollArea::default();
        area.reveal(50.0, 20.0, AREA_HEIGHT);
        assert_eq!(area.offset(), 0.0);
        area.reveal(150.0, 20.0, AREA_HEIGHT);
        assert_eq!(area.offset(), 70.0);
        area.reveal(160.0, 5.0, AREA_HEIGHT);
        assert_eq!(area.offset(), 70.0);
        area.reveal(10.0, 20.0, AREA_HEIGHT);
        assert_eq!(area.offset(), 10.0);
    }
}
