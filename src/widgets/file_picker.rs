//! Chooses a file to open, or a folder and a name to save under.

use std::{
    cmp::Reverse,
    env, fs, io,
    path::{Path, PathBuf},
};

use rtk::{
    Align, Color, Rect, Size,
    reader::PartKind,
    window::{Id, Keysym, Modifiers, Ui},
};

use super::{ButtonKind, FieldEvent, ScrollArea, Style, TextField, button::button, button::symbol_button};

const MAX_WIDTH: f32 = 680.0;
const MAX_HEIGHT: f32 = 520.0;
const EDGE_GAP: f32 = 16.0;
const PADDING: f32 = 12.0;
const RADIUS: f32 = 15.0;
const BAR_HEIGHT: f32 = 34.0;
const ROW_HEIGHT: f32 = 34.0;
const ROW_RADIUS: f32 = 8.0;
const ICON_SIZE: f32 = 16.0;
const BUTTON_WIDTH: f32 = 92.0;
const SHADE_OPACITY: f32 = 0.45;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PickerKind {
    Open,
    Save,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum PickerEvent {
    Chosen(PathBuf),
    Cancelled,
}

struct Entry {
    name: String,
    is_folder: bool,
}

pub struct FilePicker {
    kind: PickerKind,
    folder: PathBuf,
    entries: Vec<Entry>,
    /// Why the folder cannot be shown.
    problem: Option<String>,
    selected: Option<usize>,
    name: TextField,
    scroll: ScrollArea,
    is_new: bool,
}

/// Lists a folder without hidden files, with folders first.
fn entries_of(folder: &Path) -> io::Result<Vec<Entry>> {
    let mut entries = Vec::new();
    for entry in fs::read_dir(folder)? {
        let entry = entry?;
        let name = entry.file_name().to_string_lossy().into_owned();
        if !name.starts_with('.') {
            // A link to a folder is a folder too, and a broken link is a file.
            let is_folder = entry.path().is_dir();
            entries.push(Entry { name, is_folder });
        }
    }
    entries.sort_by_cached_key(|entry| (Reverse(entry.is_folder), entry.name.to_lowercase()));
    Ok(entries)
}

impl FilePicker {
    /// Starts in a folder, or in the user's own one if none is given.
    pub fn new(kind: PickerKind, folder: Option<PathBuf>, name: &str) -> Self {
        let start = folder
            .filter(|folder| folder.is_dir())
            .or_else(env::home_dir)
            .unwrap_or_else(|| PathBuf::from("/"));
        let mut field = TextField::new(name);
        // The ending stays when the user types another name.
        let stem = Path::new(name).file_stem().map_or(0, |stem| stem.len());
        field.select(0, stem);
        let mut picker = Self {
            kind,
            folder: PathBuf::new(),
            entries: Vec::new(),
            problem: None,
            selected: None,
            name: field,
            scroll: ScrollArea::default(),
            is_new: true,
        };
        picker.enter(start);
        picker
    }

    pub fn kind(&self) -> PickerKind {
        self.kind
    }

    fn enter(&mut self, folder: PathBuf) {
        match entries_of(&folder) {
            Ok(entries) => {
                self.entries = entries;
                self.problem = None;
            }
            Err(error) => {
                self.entries.clear();
                self.problem = Some(format!("This folder cannot be opened: {error}"));
            }
        }
        self.folder = folder;
        self.selected = None;
        self.scroll = ScrollArea::default();
    }

    /// Opens a folder or returns the chosen file.
    fn use_entry(&mut self, index: usize) -> Option<PathBuf> {
        let entry = &self.entries[index];
        let path = self.folder.join(&entry.name);
        if entry.is_folder {
            self.enter(path);
            return None;
        }
        Some(path)
    }

    fn confirm(&mut self) -> Option<PathBuf> {
        if self.kind == PickerKind::Open {
            return self.selected.and_then(|index| self.use_entry(index));
        }
        let name = self.name.text().trim();
        if name.is_empty() {
            return None;
        }
        // The user can type a whole path as well as a name.
        let path = self.folder.join(name);
        if path.is_dir() {
            self.enter(path);
            return None;
        }
        Some(path)
    }

    /// Draws the picker last, over everything else, and returns what the user decided.
    pub fn show(&mut self, ui: &mut Ui, style: &Style) -> Option<PickerEvent> {
        let field = Id::new("picker-name");
        if std::mem::take(&mut self.is_new) && self.kind == PickerKind::Save {
            ui.focus(field);
        }
        let area = ui.area;
        ui.canvas.fill(area, Color::BLACK.with_opacity(SHADE_OPACITY));
        let size = Size::new(
            MAX_WIDTH.min(area.width - EDGE_GAP * 2.0),
            MAX_HEIGHT.min(area.height - EDGE_GAP * 2.0),
        );
        let rect = Rect::centered_at(area.center(), size);
        ui.canvas.fill_rounded(rect, RADIUS, style.palette.popover);
        ui.canvas
            .stroke_rounded(rect, RADIUS, 1.0, style.palette.popover_border);
        let (top, rest) = rect.inset(PADDING).split_top(BAR_HEIGHT);
        let (middle, bottom) = rest.split_top(rest.height - BAR_HEIGHT);

        let title = match self.kind {
            PickerKind::Open => "Open a File",
            PickerKind::Save => "Save a File",
        };
        ui.describe(Id::new("picker"), rect, PartKind::Dialog, title);
        self.show_path(ui, style, top);
        let mut chosen = self.show_entries(ui, style, middle.inset(PADDING / 2.0));

        let ok_place = Rect::new(bottom.right() - BUTTON_WIDTH, bottom.y, BUTTON_WIDTH, bottom.height);
        let cancel_place = ok_place.translated(-BUTTON_WIDTH - PADDING, 0.0);
        let mut is_confirmed = false;
        let mut is_cancelled = false;
        if self.kind == PickerKind::Save {
            let place = Rect::new(bottom.x, bottom.y, cancel_place.x - bottom.x - PADDING, bottom.height);
            match self.name.show(ui, style, field, place, "Name") {
                Some(FieldEvent::Submitted) => is_confirmed = true,
                Some(FieldEvent::Dismissed) => is_cancelled = true,
                Some(FieldEvent::Changed) | None => {}
            }
        }
        let cancel = Id::new("picker-cancel");
        is_cancelled |= button(ui, style, cancel, cancel_place, "Cancel", ButtonKind::Normal).is_clicked;
        let label = match self.kind {
            PickerKind::Open => "Open",
            PickerKind::Save => "Save",
        };
        let ok = button(ui, style, Id::new("picker-ok"), ok_place, label, ButtonKind::Suggested);
        is_confirmed |= ok.is_clicked || ui.shortcut(Modifiers::NONE, Keysym::Return);
        is_cancelled |= ui.shortcut(Modifiers::NONE, Keysym::Escape);
        if is_confirmed {
            chosen = self.confirm().or(chosen);
            ui.refresh();
        }
        if is_cancelled {
            ui.refresh();
            return Some(PickerEvent::Cancelled);
        }
        chosen.map(PickerEvent::Chosen)
    }

    fn show_path(&mut self, ui: &mut Ui, style: &Style, bar: Rect) {
        let (up, rest) = bar.split_left(BAR_HEIGHT);
        let is_up = symbol_button(ui, style, Id::new("picker-up"), up, "go-up-symbolic", false).is_clicked
            || ui.shortcut(Modifiers::ALT, Keysym::Up);
        if is_up && let Some(parent) = self.folder.parent() {
            self.enter(parent.to_owned());
        }
        let (_, place) = rest.split_left(PADDING);
        let path = self.folder.display().to_string();
        ui.text.draw(ui.canvas, &path, place, style.bold());
        ui.describe_text(place, PartKind::Heading, &path);
    }

    fn show_entries(&mut self, ui: &mut Ui, style: &Style, area: Rect) -> Option<PathBuf> {
        let problem = self.problem.as_deref();
        if let Some(text) = problem.or(self.entries.is_empty().then_some("This folder is empty")) {
            ui.text.draw(ui.canvas, text, area, style.small().align(Align::Center));
            return None;
        }
        self.follow_keys(ui, area.height);
        let height = self.entries.len() as f32 * ROW_HEIGHT;
        let (mut pressed, mut used) = (None, None);
        let Self {
            scroll,
            entries,
            selected,
            ..
        } = self;
        scroll.show(ui, style, area, height, |ui, content| {
            for (index, entry) in entries.iter().enumerate() {
                let y = content.y + index as f32 * ROW_HEIGHT;
                let row = Rect::new(content.x, y, content.width, ROW_HEIGHT);
                if row.intersection(&area).height <= 0.0 {
                    continue;
                }
                let id = Id::new(("picker-row", index));
                let response = ui.sense(id, row);
                let is_selected = *selected == Some(index);
                ui.describe(id, row, PartKind::ListItem(is_selected), &entry.name);
                if is_selected {
                    ui.read(id);
                }
                let at_rest = if *selected == Some(index) {
                    style.palette.control_hover
                } else {
                    Color::TRANSPARENT
                };
                let color = style.control_color(response, at_rest);
                ui.canvas.fill_rounded(row, ROW_RADIUS, color);
                draw_entry(ui, style, entry, row);
                if response.pressed.is_some() {
                    pressed = Some(index);
                }
                if response.is_double_clicked {
                    used = Some(index);
                }
            }
        });
        if let Some(index) = pressed {
            self.selected = Some(index);
            let entry = &self.entries[index];
            if self.kind == PickerKind::Save && !entry.is_folder {
                self.name.set_text(entry.name.clone());
            }
            ui.refresh();
        }
        // Saving over a file takes the button, so a double click cannot do it by accident.
        let used = used.filter(|index| self.kind == PickerKind::Open || self.entries[*index].is_folder);
        used.and_then(|index| self.use_entry(index))
    }

    fn follow_keys(&mut self, ui: &mut Ui, area_height: f32) {
        let last = self.entries.len() - 1;
        for (key, is_down) in [(Keysym::Down, true), (Keysym::Up, false)] {
            while ui.shortcut(Modifiers::NONE, key) {
                let index = match (self.selected, is_down) {
                    (None, _) => 0,
                    (Some(index), true) => (index + 1).min(last),
                    (Some(index), false) => index.saturating_sub(1),
                };
                self.selected = Some(index);
                self.scroll.reveal(index as f32 * ROW_HEIGHT, ROW_HEIGHT, area_height);
            }
        }
    }
}

fn draw_entry(ui: &mut Ui, style: &Style, entry: &Entry, row: Rect) {
    let symbol = if entry.is_folder {
        "folder-symbolic"
    } else {
        "text-x-generic-symbolic"
    };
    let icon = Rect::new(row.x + PADDING, row.y, ICON_SIZE, row.height);
    style.symbol(ui, symbol, icon, style.palette.text);
    let start = icon.right() + PADDING;
    let place = Rect::new(start, row.y, row.right() - PADDING - start, row.height);
    ui.text.draw(ui.canvas, &entry.name, place, style.text());
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn folders_come_first_and_hidden_files_are_left_out() {
        let folder = env::temp_dir().join(format!("runome-picker-{}", std::process::id()));
        fs::create_dir_all(folder.join("sub")).expect("the folder is writable");
        for name in ["b.txt", "A.txt", ".hidden"] {
            fs::write(folder.join(name), "").expect("the folder is writable");
        }
        let entries = entries_of(&folder).expect("the folder is readable");
        let names: Vec<&str> = entries.iter().map(|entry| entry.name.as_str()).collect();
        assert_eq!(names, ["sub", "A.txt", "b.txt"]);

        let mut picker = FilePicker::new(PickerKind::Save, Some(folder.clone()), "new.txt");
        assert_eq!(picker.confirm(), Some(folder.join("new.txt")));
        picker.name.set_text("sub");
        assert_eq!(picker.confirm(), None);
        assert_eq!(picker.folder, folder.join("sub"));
        fs::remove_dir_all(folder).expect("the folder is ours");
    }

    #[test]
    fn a_folder_that_cannot_be_read_is_explained() {
        let mut picker = FilePicker::new(PickerKind::Open, None, "");
        picker.enter(PathBuf::from("/no/such/folder"));
        assert!(picker.problem.is_some() && picker.confirm().is_none());
    }
}
