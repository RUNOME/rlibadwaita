//! The look and motion shared by RUNOME programs.

pub mod animation;
mod dunes;
pub mod palette;
#[cfg(feature = "widgets")]
pub mod search_provider;
#[cfg(feature = "widgets")]
pub mod single_window;
#[cfg(feature = "widgets")]
pub mod widgets;

pub use animation::{Animation, Easing};
pub use dunes::draw_dunes;
pub use palette::{Accent, ColorScheme, Palette};
