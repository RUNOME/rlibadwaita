//! The look of controls, which follows the style the user chose for the whole desktop.

use std::{
    sync::{Arc, Mutex, PoisonError},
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

/// The size GNOME programs use, which are 11 points.
pub const TEXT_SIZE: f32 = 14.67;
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
        Self::with_accent(scheme, Accent::default())
    }

    pub fn with_accent(scheme: ColorScheme, accent: Accent) -> Self {
        Self {
            scheme,
            palette: Palette::new(scheme, accent),
        }
    }

    /// Returns the light or dark version with the same accent color.
    pub fn in_scheme(&self, scheme: ColorScheme) -> Self {
        Self::with_accent(scheme, Accent::Other(self.palette.accent))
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

    /// Darkens the window behind something that has to be answered first.
    pub fn shade(ui: &mut Ui) {
        const OPACITY: f32 = 0.5;
        ui.canvas.fill(ui.area, Color::BLACK.with_opacity(OPACITY));
    }

    /// Draws a soft shadow around something that lies over the window.
    pub fn shadow(&self, ui: &mut Ui, rect: Rect, radius: f32) {
        const RINGS: u16 = 8;
        const STRONGEST_OPACITY: f32 = 0.16;
        const DROP: f32 = 2.0;
        for ring in 0..RINGS {
            let distance = f32::from(ring);
            let share = 1.0 - distance / f32::from(RINGS);
            let color = Color::BLACK.with_opacity(STRONGEST_OPACITY * share * share);
            let place = rect.translated(0.0, DROP).inset(-distance - 1.0);
            ui.canvas.stroke_rounded(place, radius + distance + 1.0, 1.0, color);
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
const ACCENT_COLOR: &str = "accent-color";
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

/// Follows the light or dark style and the accent color of the desktop.
pub struct StyleWatch {
    style: Arc<Mutex<Style>>,
}

impl StyleWatch {
    pub fn start(waker: Waker) -> Self {
        // Without an answer the program stays dark, which is the style of the desktop too.
        let style = Arc::new(Mutex::new(Style::new(ColorScheme::Dark)));
        let shared = style.clone();
        let work = move || {
            if let Err(error) = zbus::block_on(follow_style(&shared, &waker)) {
                debug!(%error, "The desktop does not tell its style");
            }
        };
        if let Err(error) = thread::Builder::new().name("style".to_owned()).spawn(work) {
            warn!(%error, "Could not follow the style of the desktop");
        }
        Self { style }
    }

    pub fn style(&self) -> Style {
        *self.style.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

/// What the desktop tells about its style, as far as it is known.
#[derive(Default)]
struct Appearance {
    scheme: ColorScheme,
    accent: Accent,
}

impl Appearance {
    /// Takes over one setting of the desktop.
    fn take(&mut self, key: &str, value: OwnedVariant) {
        match key {
            COLOR_SCHEME => {
                if let Ok(scheme) = u32::try_from(value) {
                    let is_light = scheme == PREFER_LIGHT;
                    self.scheme = if is_light {
                        ColorScheme::Light
                    } else {
                        ColorScheme::Dark
                    };
                }
            }
            ACCENT_COLOR => {
                if let Ok(shares) = <(f64, f64, f64)>::try_from(value) {
                    self.accent = Accent::from_shares(shares).unwrap_or_default();
                }
            }
            _ => {}
        }
    }
}

async fn follow_style(style: &Mutex<Style>, waker: &Waker) -> zbus::Result<()> {
    let bus = Connection::session().await?;
    let settings = PortalSettingsProxy::new(&bus).await?;
    let mut changes = settings.receive_setting_changed().await?;
    let mut appearance = Appearance::default();
    let show = |appearance: &Appearance| {
        *style.lock().unwrap_or_else(PoisonError::into_inner) =
            Style::with_accent(appearance.scheme, appearance.accent);
        waker.wake();
    };
    for key in [COLOR_SCHEME, ACCENT_COLOR] {
        match settings.read_one(APPEARANCE, key).await {
            Ok(value) => appearance.take(key, value),
            Err(error) => debug!(%error, key, "The desktop does not have this setting"),
        }
    }
    show(&appearance);
    while let Some(change) = changes.next().await {
        let change = change.args()?;
        if change.namespace == APPEARANCE {
            appearance.take(change.key, change.value);
            show(&appearance);
        }
    }
    Ok(())
}
