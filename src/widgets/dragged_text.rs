//! Text that the user takes along with the pointer.

use rtk::{
    Rect, Size,
    window::{Copied, Dragged, Ui},
};

use super::Style;

const PADDING: f32 = 10.0;
const HEIGHT: f32 = 32.0;
const RADIUS: f32 = 8.0;
const MAX_WIDTH: f32 = 320.0;
/// More letters than this never fit into the picture.
const MAX_LETTERS: usize = 80;

/// Returns the text together with a picture of its start.
pub fn dragged_text(ui: &mut Ui, style: &Style, text: String) -> Dragged {
    let line: String = text.trim_start().chars().take(MAX_LETTERS).collect();
    let line = line.lines().next().unwrap_or_default();
    let width = ui.text.measure(line, style.text()).width.ceil() + PADDING * 2.0;
    let size = Size::new(width.min(MAX_WIDTH), HEIGHT);
    let mut picture = ui.canvas.sibling(size);
    let whole = Rect::from_size(size);
    picture.fill_rounded(whole, RADIUS, style.palette.popover);
    picture.stroke_rounded(whole, RADIUS, 1.0, style.palette.popover_border);
    let inside = Rect::new(PADDING, 0.0, size.width - PADDING * 2.0, HEIGHT);
    ui.text.draw(&mut picture, line, inside, style.text());
    Dragged {
        content: Copied::Text(text),
        picture,
    }
}
