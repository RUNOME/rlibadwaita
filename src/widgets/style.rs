//! The look of controls, which follows the style the user chose for the whole desktop.

use std::{
    sync::{
        Arc,
        atomic::{AtomicU32, Ordering},
    },
    thread,
};

use futures::StreamExt;
use rtk::{
    Color, Point, Rect, Size, TextStyle, Weight,
    window::{Response, Ui, Waker},
};
use tracing::{debug, warn};
use zbus::{Connection, OwnedVariant};

use crate::{Accent, ColorScheme, Palette};

pub const TEXT_SIZE: f32 = 14.0;
pub const SMALL_TEXT_SIZE: f32 = 12.0;
pub const TITLE_SIZE: f32 = 20.0;
const SYMBOL_SIZE: f32 = 16.0;
const FOCUS_RING_WIDTH: f32 = 2.0;
/// From the control to the outer side of the ring.
const FOCUS_RING_GAP: f32 = 4.0;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Style {
    pub scheme: ColorScheme,
    pub palette: Palette,
}

impl Style {
    pub fn new(scheme: ColorScheme) -> Self {
        Self {
            scheme,
            palette: Palette::new(scheme, Accent::default()),
        }
    }

    pub fn text(&self) -> TextStyle {
        TextStyle::new(TEXT_SIZE, self.palette.text)
    }

    pub fn bold(&self) -> TextStyle {
        self.text().weight(Weight::Bold)
    }

    pub fn small(&self) -> TextStyle {
        TextStyle::new(SMALL_TEXT_SIZE, self.palette.dim_text)
    }

    pub fn title(&self) -> TextStyle {
        TextStyle::new(TITLE_SIZE, self.palette.text).weight(Weight::Heavy)
    }

    /// Draws a one color icon in the middle of a rectangle.
    pub fn symbol(&self, ui: &mut Ui, name: &str, rect: Rect, color: Color) {
        self.picture(
            ui,
            name,
            Rect::centered_at(rect.center(), Size::new(SYMBOL_SIZE, SYMBOL_SIZE)),
            Some(color),
        );
    }

    /// Draws an icon over a rectangle, in one color if one is given.
    pub fn picture(&self, ui: &mut Ui, name: &str, rect: Rect, color: Option<Color>) {
        let scale = ui.canvas.scale();
        let size_px = (rect.width * scale).round() as u32;
        let picture = match color {
            Some(color) => ui.icons.symbol(name, size_px, color),
            None => ui.icons.icon(name, size_px),
        };
        if let Some(picture) = picture {
            // A position between two pixels would blur the icon.
            let whole = |length: f32| (length * scale).round() / scale;
            let at = Point::new(whole(rect.x), whole(rect.y));
            ui.canvas
                .draw_picture(&picture, Rect::new(at.x, at.y, rect.width, rect.height));
        }
    }

    /// Marks the control that the keyboard uses.
    pub fn focus_ring(&self, ui: &mut Ui, response: Response, rect: Rect, radius: f32) {
        if response.is_focused && ui.is_focus_shown() {
            ui.canvas
                .stroke_rounded(rect, radius, FOCUS_RING_WIDTH, self.palette.accent);
        }
    }

    /// Marks a control that may have the color of the mark itself, with a gap around it.
    pub fn outer_focus_ring(&self, ui: &mut Ui, response: Response, rect: Rect, radius: f32) {
        self.focus_ring(ui, response, rect.inset(-FOCUS_RING_GAP), radius + FOCUS_RING_GAP);
    }

    /// Returns the background of a control for what the pointer does with it.
    pub fn control_color(&self, response: Response, at_rest: Color) -> Color {
        const HELD_OPACITY: f32 = 0.25;
        if response.is_held {
            self.palette.text.with_opacity(HELD_OPACITY)
        } else if response.is_hovered {
            self.palette.control_hover
        } else {
            at_rest
        }
    }
}

const APPEARANCE: &str = "org.freedesktop.appearance";
const COLOR_SCHEME: &str = "color-scheme";
const PREFER_LIGHT: u32 = 2;

#[zbus::proxy(
    interface = "org.freedesktop.portal.Settings",
    default_service = "org.freedesktop.portal.Desktop",
    default_path = "/org/freedesktop/portal/desktop"
)]
trait PortalSettings {
    fn read_one(&self, namespace: &str, key: &str) -> zbus::Result<OwnedVariant>;
    #[zbus(signal)]
    fn setting_changed(&self, namespace: &str, key: &str, value: OwnedVariant) -> zbus::Result<()>;
}

/// Follows the light or dark style of the desktop.
pub struct StyleWatch {
    /// The number the desktop uses for its style.
    preferred: Arc<AtomicU32>,
}

impl StyleWatch {
    pub fn start(waker: Waker) -> Self {
        let preferred = Arc::new(AtomicU32::new(0));
        let shared = preferred.clone();
        let work = move || {
            // Without an answer the program stays dark, which is the style of the desktop too.
            if let Err(error) = zbus::block_on(follow_scheme(&shared, &waker)) {
                debug!(%error, "The desktop does not tell its style");
            }
        };
        if let Err(error) = thread::Builder::new().name("style".to_owned()).spawn(work) {
            warn!(%error, "Could not follow the style of the desktop");
        }
        Self { preferred }
    }

    pub fn style(&self) -> Style {
        if self.preferred.load(Ordering::Relaxed) == PREFER_LIGHT {
            Style::new(ColorScheme::Light)
        } else {
            Style::new(ColorScheme::Dark)
        }
    }
}

async fn follow_scheme(preferred: &AtomicU32, waker: &Waker) -> zbus::Result<()> {
    let bus = Connection::session().await?;
    let settings = PortalSettingsProxy::new(&bus).await?;
    let mut changes = settings.receive_setting_changed().await?;
    let set = |value: OwnedVariant| {
        if let Ok(value) = u32::try_from(value) {
            preferred.store(value, Ordering::Relaxed);
            waker.wake();
        }
    };
    set(settings.read_one(APPEARANCE, COLOR_SCHEME).await?);
    while let Some(change) = changes.next().await {
        let change = change.args()?;
        if (change.namespace, change.key) == (APPEARANCE, COLOR_SCHEME) {
            set(change.value);
        }
    }
    Ok(())
}
