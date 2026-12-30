//! The look and motion shared by RUNOME programs.

pub mod animation;
pub mod palette;
#[cfg(feature = "widgets")]
pub mod widgets;

pub use animation::{Animation, Easing};
pub use palette::{Accent, ColorScheme, Palette};
