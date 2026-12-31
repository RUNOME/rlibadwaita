//! Lists the shortcuts of a program.

use rtk::window::Ui;

use super::{Dialog, RowContent, SheetBar, SheetEvent, SheetRoom, Style};

/// A title with what the shortcuts below it do and their keys.
pub type ShortcutGroup<'a> = (&'a str, &'a [(&'a str, &'a str)]);

#[derive(Debug, Default)]
pub struct ShortcutSheet(Dialog);

impl ShortcutSheet {
    /// Draws the dialog last, over everything else, and returns whether it was closed.
    pub fn show(&mut self, ui: &mut Ui, style: &Style, groups: &[ShortcutGroup]) -> bool {
        let bar = SheetBar {
            title: "Keyboard Shortcuts",
            room: SheetRoom::NARROW,
            start: None,
            end: None,
        };
        let ((), event) = self.0.show_sheet(ui, style, bar, |page| {
            for (title, shortcuts) in groups {
                page.group(title, shortcuts.len());
                for (label, keys) in *shortcuts {
                    let content = RowContent {
                        title: label,
                        ..RowContent::default()
                    };
                    page.value(content, keys);
                }
            }
        });
        event == Some(SheetEvent::Closed)
    }
}
