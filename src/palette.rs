//! Colors of the light and dark styles.

use rtk::Color;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum ColorScheme {
    Light,
    #[default]
    Dark,
}

impl ColorScheme {
    pub fn toggled(self) -> Self {
        match self {
            ColorScheme::Light => ColorScheme::Dark,
            ColorScheme::Dark => ColorScheme::Light,
        }
    }
}

/// The color that marks what is selected or switched on.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Accent {
    Blue,
    Teal,
    Green,
    Yellow,
    Orange,
    Red,
    Pink,
    Purple,
    Slate,
    Gray,
    #[default]
    Rust,
    /// A color from another desktop.
    Other(Color),
}

impl Accent {
    /// Returns the accent with this color as the desktop tells it, in shares from 0 to 1.
    pub fn from_shares((red, green, blue): (f64, f64, f64)) -> Option<Self> {
        let is_share = |share: f64| (0.0..=1.0).contains(&share);
        let channel = |share: f64| (share * f64::from(u8::MAX)).round() as u32;
        // Other values mean that the user has no preference.
        ([red, green, blue].into_iter().all(is_share)).then(|| {
            let rgb = channel(red) << 16 | channel(green) << 8 | channel(blue);
            Accent::Other(Color::from_rgb(rgb))
        })
    }

    pub fn color(self) -> Color {
        Color::from_rgb(match self {
            Accent::Other(color) => return color,
            Accent::Blue => 0x35_84_e4,
            Accent::Teal => 0x21_90_a4,
            Accent::Green => 0x3a_94_4a,
            Accent::Yellow => 0xc8_88_00,
            Accent::Orange => 0xed_5b_00,
            Accent::Red => 0xe6_2d_42,
            Accent::Pink => 0xd5_61_99,
            Accent::Purple => 0x91_41_ac,
            Accent::Slate => 0x6f_83_96,
            Accent::Gray => 0x74_74_78,
            Accent::Rust => 0xc4_54_1a,
        })
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Palette {
    /// Behind everything in a window.
    pub window: Color,
    /// Behind text and lists that belong to the user.
    pub view: Color,
    /// Behind the list on the side of a window.
    pub sidebar: Color,
    /// Rows of settings.
    pub card: Color,
    /// Text and symbols on surfaces.
    pub text: Color,
    /// Less important text.
    pub dim_text: Color,
    /// Menus and dialogs.
    pub popover: Color,
    pub popover_border: Color,
    /// Title bars.
    pub header_bar: Color,
    /// A button at rest.
    pub control: Color,
    pub control_hover: Color,
    /// Between the rows of a card.
    pub card_line: Color,
    /// Around cards, which it lifts from the page.
    pub card_edge: Color,
    pub accent: Color,
    pub accent_text: Color,
    /// Switched on and under the pointer.
    pub accent_hover: Color,
    /// Behind selected files, which stay readable on it.
    pub selected: Color,
    /// Buttons that delete something.
    pub destructive: Color,
    /// Text that says what went wrong.
    pub error_text: Color,
}

const DESTRUCTIVE: Color = Color::from_rgb(0xc4_2b_1c);
const HOVER_OPACITY: f32 = 0.17;
const CONTROL_OPACITY: f32 = 0.10;
const CARD_EDGE_OPACITY: f32 = 0.09;
const ACCENT_HOVER_SHARE: f32 = 0.12;
const SELECTED_OPACITY: f32 = 0.35;
const DIM_TEXT_OPACITY: f32 = 0.6;

impl Palette {
    pub fn new(scheme: ColorScheme, accent: Accent) -> Self {
        let (ink, popover, header_bar, border_opacity) = match scheme {
            ColorScheme::Light => (
                Color::from_rgb(0x22_22_26),
                Color::from_rgb(0xfa_fa_fb),
                Color::WHITE,
                0.12,
            ),
            ColorScheme::Dark => (
                Color::WHITE,
                Color::from_rgb(0x36_36_3a),
                Color::from_rgb(0x2e_2e_33),
                0.08,
            ),
        };
        const LIGHT_CARD_LINE_OPACITY: f32 = 0.07;
        const DARK_CARD_LINE_OPACITY: f32 = 0.36;
        let card_line_opacity = match scheme {
            ColorScheme::Light => LIGHT_CARD_LINE_OPACITY,
            ColorScheme::Dark => DARK_CARD_LINE_OPACITY,
        };
        let [window, view, sidebar, card, error_text] = match scheme {
            ColorScheme::Light => [0xfa_fa_fb, 0xff_ff_ff, 0xeb_eb_ed, 0xff_ff_ff, 0xc3_00_00],
            ColorScheme::Dark => [0x22_22_26, 0x1d_1d_20, 0x2e_2e_33, 0x34_34_38, 0xff_93_8c],
        }
        .map(Color::from_rgb);
        Self {
            window,
            view,
            sidebar,
            card,
            destructive: DESTRUCTIVE,
            error_text,
            text: ink,
            dim_text: ink.with_opacity(DIM_TEXT_OPACITY),
            popover,
            header_bar,
            popover_border: ink.with_opacity(border_opacity),
            control: ink.with_opacity(CONTROL_OPACITY),
            control_hover: ink.with_opacity(HOVER_OPACITY),
            card_line: Color::BLACK.with_opacity(card_line_opacity),
            card_edge: Color::BLACK.with_opacity(CARD_EDGE_OPACITY),
            accent: accent.color(),
            accent_text: Color::WHITE,
            accent_hover: accent.color().mix(Color::WHITE, ACCENT_HOVER_SHARE),
            selected: accent.color().with_opacity(SELECTED_OPACITY),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn schemes_use_opposite_text() {
        let light = Palette::new(ColorScheme::Light, Accent::default());
        let dark = Palette::new(ColorScheme::Dark, Accent::default());
        assert!(light.text.red < light.popover.red);
        assert!(dark.text.red > dark.popover.red);
    }

    #[test]
    fn toggling_twice_returns_to_the_start() {
        assert_eq!(ColorScheme::Dark.toggled().toggled(), ColorScheme::Dark);
    }
}
